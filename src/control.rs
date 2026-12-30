use crate::{Agent, App, Change, State, Values, fx, params, store};
use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;
use serde_json::{Value, json};
use std::time::Instant;

#[derive(Clone, Serialize)]
pub struct Proposal {
    pub id: String,
    pub agent: String,
    pub changes: Vec<Change>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub review: Option<crate::advisor::Review>,
    #[serde(skip)]
    pub created: Instant,
    #[serde(skip)]
    pub(crate) before: Values,
    #[serde(skip)]
    pub(crate) permit: store::Permit,
    #[serde(skip)]
    epoch: u64,
}

impl Proposal {
    pub fn seconds_left(&self) -> u64 {
        120u64.saturating_sub(self.created.elapsed().as_secs())
    }
    pub fn current(&self, state: &State) -> bool {
        state.connected
            && self.epoch == state.epoch
            && self.seconds_left() > 0
            && self
                .review
                .as_ref()
                .is_none_or(|review| review.current(state))
            && self
                .before
                .iter()
                .all(|(k, v)| state.values.get(k) == Some(v))
    }
}

fn positive(v: &Values, path: &str) -> bool {
    v.get(path).and_then(Value::as_f64).unwrap_or_default() > 0.
}

// Output nodes 1-6 are buses, 7-10 are internal effects. A send from a
// return connects two nodes. Treat muted routes as live, since muting can
// change separately and pre-fader taps do not follow the main fader.
fn check_routes(s: &State, v: &Values) -> Result<()> {
    let mut edges = [[false; 10]; 10];
    let mut links = vec![];
    if let Some(profile) = &s.profile {
        for (src, bus) in &profile.loops {
            let from = bus
                .strip_prefix("/bus/")
                .context("Expected bus prefix")?
                .parse::<usize>()?;
            ensure!((1..=4).contains(&from), "Expected a physical aux");
            let ch = src
                .strip_prefix("/ch/")
                .context("Expected channel prefix")?
                .parse::<usize>()?;
            ensure!((1..=16).contains(&ch), "Expected a channel return");
            ensure!(
                v.get(&format!("/routing/aux/{from:02}/src"))
                    .and_then(Value::as_u64)
                    == Some((25 + from) as u64),
                "External output patch changed. Verify cables and reconfigure the profile."
            );
            // Resolve physical return sockets, including inputs patched to a second strip.
            for i in 1..=16 {
                let key = format!("/ch/{i:02}");
                let source = v
                    .get(&format!("{key}/config/insrc"))
                    .and_then(Value::as_u64)
                    .context("Input patch incomplete")?;
                if source + 1 == ch as u64 {
                    links.push((from - 1, key));
                }
            }
        }
    }
    for i in 1..=4 {
        links.push((5 + i, format!("/rtn/{i}")));
    }
    for (from, strip) in links {
        for j in 1..=10 {
            let send = format!("{strip}/mix/{j:02}");
            let tap = v
                .get(&format!("{send}/tap"))
                .and_then(Value::as_i64)
                .with_context(|| format!("Waiting for return tap {send}"))?;
            let key = if tap == 5 { "grpon" } else { "level" };
            let enabled = v
                .get(&format!("{send}/{key}"))
                .and_then(Value::as_f64)
                .with_context(|| format!("Waiting for {send}/{key}"))?
                > 0.;
            edges[from][j - 1] |= enabled;
        }
    }
    for k in 0..10 {
        for i in 0..10 {
            for j in 0..10 {
                edges[i][j] |= edges[i][k] && edges[k][j];
            }
        }
    }
    ensure!(
        !(0..10).any(|i| edges[i][i]),
        "Feedback path blocked. Lower the conflicting return send first."
    );
    Ok(())
}

pub fn validate(s: &State, changes: &[Change]) -> Result<(bool, Values)> {
    ensure!(s.connected, "Mixer is offline or synchronizing");
    ensure!(
        !changes.is_empty() && changes.len() <= 5000,
        "Empty or oversized change set"
    );
    let mut guarded = false;
    let mut route = None;
    for c in changes {
        params::validate(c, &s.values)?;
        let p = &c.path;
        ensure!(
            s.values.contains_key(p),
            "Parameter unavailable on this mixer: {p}"
        );
        guarded |= params::sensitive(p);
        if p.starts_with("/-snap/") {
            ensure!(
                s.values[p]
                    .as_str()
                    .is_some_and(|name| !name.trim().is_empty()),
                "Only existing named snapshots can be renamed"
            );
        }
        if p.ends_with("/phantom") && c.value == 1 {
            ensure!(
                s.values.get("/lr/mix/on") == Some(&json!(0))
                    && (1..=4)
                        .all(|n| s.values.get(&format!("/bus/{n}/mix/on")) == Some(&json!(0)))
                    && s.values.get("/config/solo/mute") == Some(&json!(1))
                    && changes.len() == 1,
                "Mute main, auxiliary and monitor outputs before enabling phantom power separately"
            );
        }
        if p == "/-stat/tape/state" && c.value != 0 {
            ensure!(
                positive(&s.values, "/-stat/usbmounted"),
                "No USB media mounted"
            );
        }
        let external = s.profile.as_ref().is_some_and(|p| !p.loops.is_empty());
        if external
            && (p.starts_with("/routing/aux/")
                || p.ends_with("/config/insrc")
                || p.contains("link/"))
        {
            bail!("Physical patch and stereo links are locked by the external return profile");
        }
        if (p.ends_with("/mix/on") && c.value == 1) || (p == "/config/solo/mute" && c.value == 0) {
            check_routes(s, route.as_ref().unwrap_or(&s.values))?;
        }
        if p.ends_with("/level")
            || p.ends_with("/grpon")
            || p.ends_with("/tap")
            || p.ends_with("/config/insrc")
        {
            let v = route.get_or_insert_with(|| s.values.clone());
            for peer in crate::driver::linked_paths(p, v) {
                v.insert(peer, c.value.clone());
            }
            v.insert(p.clone(), c.value.clone());
            // Always permit cutting a path, even if an external editor has introduced a loop.
            if c.value.as_f64() != Some(0.0) || p.ends_with("/tap") || p.ends_with("/config/insrc")
            {
                check_routes(s, v)?;
            }
        }
    }
    Ok((guarded, fx::snapshot(changes, &[], &s.values)?))
}

// Values sent through browsers may lose their last JSON decimal. The console
// represents normalized levels as OSC float32.
fn same_value(a: &Value, b: &Value) -> bool {
    a == b || matches!((a.as_f64(),b.as_f64()), (Some(a),Some(b)) if (a as f32)==(b as f32))
}

fn recovery(state: &State, backup: &Value) -> Result<(Values, Vec<String>)> {
    ensure!(
        state.connected && !state.model.is_empty(),
        "Wait for mixer synchronization"
    );
    ensure!(
        backup["model"] == state.model && backup["demo"] == state.demo,
        "Backup must match this mixer model and simulator mode"
    );
    let values: Values =
        serde_json::from_value(backup["values"].clone()).context("Invalid backup values")?;
    let mut scene = Values::new();
    let mut excluded = Vec::new();
    for (path, value) in values {
        if params::scene_safe(&path) && state.values.contains_key(&path) {
            params::validate(
                &Change {
                    path: path.clone(),
                    value: value.clone(),
                },
                &state.values,
            )?;
            scene.insert(path, value);
        } else {
            excluded.push(path);
        }
    }
    ensure!(
        !scene.is_empty(),
        "Backup contains no compatible scene settings"
    );
    Ok((scene, excluded))
}

impl App {
    pub async fn command(&self, agent: Option<Agent>, body: Value) -> Result<Value> {
        self.run_command(agent, None, body).await
    }

    pub async fn browser_command(
        &self,
        browser: &crate::sessions::BrowserSession,
        body: Value,
    ) -> Result<Value> {
        self.run_command(None, Some(browser), body).await
    }

    async fn run_command(
        &self,
        agent: Option<Agent>,
        browser: Option<&crate::sessions::BrowserSession>,
        body: Value,
    ) -> Result<Value> {
        let action = body["action"].as_str().context("Missing action")?;
        if let Some(user) = browser {
            ensure!(
                user.allows(action),
                "This session cannot perform that action"
            );
        }
        let browser_permit =
            browser
                .filter(|user| user.id != "demo")
                .map(|user| store::Permit::Browser {
                    db: self.db.clone(),
                    access: user.clone(),
                });
        if let Some(permit) = &browser_permit {
            permit.check()?;
        }
        let confirm = agent.is_none() && body["confirm"] == true;
        let name = body["name"].as_str().unwrap_or("");
        // Stop the driver's permission first. A long scene recall may still
        // hold the command lock or be waiting for mixer readback.
        if matches!(action, "disarm" | "arm" | "revoke") {
            ensure!(agent.is_none(), "Console only");
            match action {
                "disarm" => self.db.arm(false)?,
                "arm" => {
                    ensure!(self.state.read().await.connected, "Mixer offline");
                    let proposals_only = match body.get("proposals_only") {
                        None => false,
                        Some(Value::Bool(mode)) => *mode,
                        _ => bail!("Unknown agent permission mode"),
                    };
                    self.db.set_arm(true, proposals_only)?;
                }
                _ => self.db.revoke_if(name, body["identity"].as_str())?,
            }
            let mut state = self.state.write().await;
            self.db.refresh(&mut state)?;
            return Ok(json!({"applied":0}));
        }

        let _lock = self.serial.lock().await;
        let mut who = agent.as_ref().map_or_else(
            || browser.map_or_else(|| "Console".to_owned(), |user| user.name.clone()),
            |a| a.name.clone(),
        );
        let mut state = self.state.write().await;
        self.db.refresh(&mut state)?;
        if let Some(p) = &browser_permit {
            p.check()?;
        }
        let mut permit = browser_permit;
        let mut review = None;
        let mut proposed_at = Instant::now();
        let mut advisory = false;
        if let Some(a) = &agent {
            let access = state
                .access
                .iter()
                .find(|entry| entry.identity == a.identity)
                .context("Agent revoked")?;
            advisory = access.proposal_only;
            ensure!(
                matches!(action, "scene" | "validate")
                    || if advisory {
                        action == "propose"
                    } else {
                        matches!(action, "save" | "recall" | "set")
                    },
                "Permission denied. Advisors can only submit a measured listening check"
            );
            if !matches!(action, "scene" | "validate") {
                let allowed = self.db.permit(&a.name)?;
                ensure!(
                    matches!(&allowed, store::Permit::Agent{agent,..} if agent == a),
                    "Agent session changed. Request the edit again."
                );
                permit = Some(allowed);
            }
        }
        let mut changes = Vec::new();
        let mut receipt = None;
        match action {
            "propose" => {
                let (check, created) = crate::advisor::select(
                    &mut state,
                    agent.as_ref().context("Advisor only")?,
                    body["selection"].clone(),
                )?;
                changes.push(check.check.change.clone());
                review = Some(check);
                proposed_at = created;
            }
            "scene" => return Ok(json!(self.db.scene(name)?)),
            "backup" | "review_backup" | "recover" => {
                ensure!(
                    browser.is_some_and(|user| user.role == "admin"),
                    "Host admin only"
                );
                if action == "backup" {
                    ensure!(
                        state.connected && !state.values.is_empty(),
                        "Cannot back up offline state"
                    );
                    return Ok(
                        json!({"model":state.model, "demo":state.demo, "values":state.values}),
                    );
                }
                let (values, excluded) = recovery(&state, &body["backup"])?;
                if action == "review_backup" {
                    return Ok(json!({"values":values,"excluded":excluded}));
                }
                // Recovery can only create a new local scene. A separate
                // confirmed recall is necessary before any live change.
                self.db.save(name, &values, false)?;
            }
            "save" | "import" => {
                let mut values: Values = if action == "save" {
                    ensure!(state.connected, "Mixer offline");
                    state.values.clone()
                } else {
                    serde_json::from_value(body["values"].clone())?
                };
                values.retain(|p, _| params::scene_safe(p));
                for (p, v) in &values {
                    params::validate(
                        &Change {
                            path: p.clone(),
                            value: v.clone(),
                        },
                        &values,
                    )?;
                }
                if let Some(allowed) = &permit {
                    allowed.check()?;
                }
                self.db.save(name, &values, confirm)?;
            }
            "delete" => {
                ensure!(confirm, "Confirm scene deletion");
                self.db.delete(name)?;
            }
            "recall" => {
                let selection: Option<std::collections::BTreeSet<String>> = body
                    .get("paths")
                    .map(|v| serde_json::from_value(v.clone()))
                    .transpose()?;
                let scene = self.db.scene(name)?;
                if browser.is_some()
                    && let Some(target) = body.get("target")
                {
                    let target: Values = serde_json::from_value(target.clone())?;
                    ensure!(
                        body["epoch"].as_u64() == Some(state.epoch)
                            && body["generation"].as_u64() == Some(state.telemetry.generation())
                            && scene.len() == target.len()
                            && target.iter().all(|(k, v)| scene
                                .get(k)
                                .is_some_and(|actual| same_value(v, actual))),
                        "Scene or mixer changed. Reload the scene and review again"
                    );
                }
                for (path, value) in scene {
                    if selection
                        .as_ref()
                        .is_some_and(|paths| !paths.contains(&path))
                    {
                        continue;
                    }
                    if state.values.get(&path) != Some(&value) {
                        ensure!(params::scene_safe(&path), "Unsafe scene field");
                        changes.push(Change { path, value });
                    }
                }
                if changes.is_empty() {
                    return Ok(json!({"applied":0}));
                }
                changes
                    .sort_by_key(|c| !c.path.ends_with("/level") || c.value.as_f64() != Some(0.));
            }
            "validate" | "set" => changes = serde_json::from_value(body["changes"].clone())?,
            "approve" | "reject" => {
                let i = state
                    .pending
                    .iter()
                    .position(|p| body["id"] == p.id)
                    .context("Proposal expired")?;
                ensure!(action == "reject" || confirm, "Confirm approval");
                let mut proposal = state.pending.remove(i);
                let count = proposal.changes.len();
                who = proposal.agent.clone();
                if action == "approve" {
                    if !state.armed || !proposal.current(&state) {
                        self.db
                            .mcp_audit(&format!("{who} · stale request blocked"))?;
                        bail!("Mixer changed. Request a new proposal.");
                    }
                    if let Some(review) = proposal.review {
                        ensure!(
                            review.supported(&state),
                            "Evidence changed. Request a fresh report"
                        );
                        let store::Permit::Agent {
                            approved,
                            proposal_only: true,
                            ..
                        } = &mut proposal.permit
                        else {
                            bail!("Invalid advisor grant")
                        };
                        *approved = Some(std::sync::Arc::new(review));
                    }
                    proposal.permit.check()?;
                    permit = Some(proposal.permit);
                    changes = proposal.changes;
                } else {
                    self.db
                        .mcp_audit(&format!("{who} · rejected {count} changes"))?;
                }
            }
            _ => bail!("Unknown action"),
        }
        if matches!(action, "set" | "validate") {
            ensure!(!changes.is_empty(), "No changes supplied");
        }
        let n = changes.len();
        if n > 0 {
            if let Some(user) = browser {
                ensure!(
                    changes
                        .iter()
                        .all(|change| user.allows_change(change, &state.values)),
                    "Changes outside the assigned monitor sends are not allowed"
                );
            }
            let (guarded, fx) = validate(&state, &changes).inspect_err(|_| {
                if action == "approve" {
                    let _ = self
                        .db
                        .mcp_audit(&format!("{who} · approval blocked during validation"));
                }
            })?;
            let guarded = guarded || action == "recall" || advisory;
            if matches!(action, "set" | "approve")
                && browser.is_some_and(|user| matches!(user.role.as_str(), "admin" | "operator"))
            {
                if body.get("expected").is_some() || body.get("epoch").is_some() {
                    let expected: Values = serde_json::from_value(body["expected"].clone())?;
                    ensure!(
                        body["epoch"].as_u64() == Some(state.epoch)
                            && !expected.is_empty()
                            && expected.iter().all(|(k, want)| state
                                .values
                                .get(k)
                                .is_some_and(|v| same_value(v, want))),
                        "Mix changed. Review the current values before retrying"
                    );
                }
                let mut before = Values::new();
                for edit in &changes {
                    for key in std::iter::once(edit.path.clone())
                        .chain(crate::driver::linked_paths(&edit.path, &state.values))
                    {
                        before.insert(key.clone(), state.values[&key].clone());
                    }
                }
                receipt = Some((state.epoch, before));
            }
            if action == "set" && agent.is_none() {
                ensure!(
                    fx.iter()
                        .all(|(path, value)| !path.ends_with("/type") || value == &body["fxType"]),
                    "FX algorithm changed. Read the new effect first."
                );
            }
            if action == "validate" {
                return Ok(json!({"valid":true,"requires_approval":guarded}));
            }
            if guarded && !confirm {
                let Some(a) = agent.as_ref() else {
                    bail!("Confirm this operation before applying")
                };
                ensure!(state.pending.len() < 16, "Review pending proposals first");
                let id = store::secret();
                let mut before: Values = changes
                    .iter()
                    .map(|c| (c.path.clone(), state.values[&c.path].clone()))
                    .collect();
                before.extend(fx);
                for c in &changes {
                    for key in crate::driver::linked_paths(&c.path, &state.values) {
                        before.insert(key.clone(), state.values[&key].clone());
                    }
                }
                if let Some(r) = &review {
                    before.extend(crate::advisor::context(&state.values, r.check.channel));
                }
                let epoch = state.epoch;
                state.pending.push(Proposal {
                    id: id.clone(),
                    agent: a.name.clone(),
                    permit: permit.context("Missing agent write permission")?,
                    changes,
                    created: proposed_at,
                    review,
                    before,
                    epoch,
                });
                self.db
                    .mcp_audit(&format!("{who} · requested {n} guarded changes"))?;
                return Ok(
                    json!({"pending":id,"expires_in_seconds":120u64.saturating_sub(proposed_at.elapsed().as_secs())}),
                );
            }
            let first = changes[0].path.clone();
            if action == "approve" {
                self.db
                    .mcp_audit(&format!("{who} · approved {n} changes"))?;
            }
            drop(state);
            let supervised = matches!(permit, Some(store::Permit::Agent { .. }));
            let result = self.driver.apply_checked(changes, permit, fx).await;
            let message = match &result {
                Ok(()) => format!("{who} · set {first} ({n})"),
                Err(e) if e.is::<crate::driver::Stopped>() => format!("{who} · {e}"),
                Err(_) => format!("{who} · could not verify {first} ({n})"),
            };
            if supervised {
                self.db.mcp_audit(&message)?;
            } else {
                self.db.audit(&message)?;
            }
            result?;
            state = self.state.write().await;
        } else if action != "reject" && agent.is_none() {
            self.db.audit(&format!("{who} {action} {name}"))?;
        }
        self.db.refresh(&mut state)?;
        if let Some((epoch, before)) = receipt {
            ensure!(
                state.connected && state.epoch == epoch,
                "Connection changed. Review mixer state"
            );
            let applied: Values = before
                .keys()
                .filter_map(|k| state.values.get(k).map(|v| (k.clone(), v.clone())))
                .collect();
            return Ok(
                json!({"applied":n,"epoch":epoch,"before_values":before,"applied_values":applied}),
            );
        }
        Ok(json!({"applied":n}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Profile, test_app};
    fn send(n: u8, bus: u8, level: f64) -> Change {
        Change {
            path: format!("/ch/{n:02}/mix/{bus:02}/level"),
            value: json!(level),
        }
    }

    #[tokio::test]
    async fn fx_parameters_follow_the_observed_algorithm() -> Result<()> {
        let app = test_app().await;
        let level = "/fx/1/par/01";
        let algorithm = "/fx/1/type";
        let mut edit = json!({"action":"set","changes":[{"path":level,"value":1}]});
        assert!(app.command(None, edit.clone()).await.is_err());
        edit["fxType"] = json!(1);
        assert!(app.command(None, edit.clone()).await.is_err());
        edit["fxType"] = json!(2);
        for endpoint in [0, 1] {
            edit["changes"][0]["value"] = json!(endpoint);
            app.command(None, edit.clone()).await?;
            assert!(app.state.read().await.values[level].is_f64());
        }
        let switch = json!({"path":algorithm,"value":10});
        let mut mixed = edit.clone();
        mixed["confirm"] = json!(true);
        mixed["changes"]
            .as_array_mut()
            .unwrap()
            .push(switch.clone());
        assert!(app.command(None, mixed).await.is_err());

        // Approval cannot move to another algorithm with the same level.
        app.db.issue("agent", "studio", "secret", 300)?;
        app.db.arm(true)?;
        edit["changes"]
            .as_array_mut()
            .unwrap()
            .push(json!({"path":"/headamp/01/gain","value":0.2}));
        let id = app.command(app.db.identify("secret"), edit).await?["pending"].clone();
        app.command(
            None,
            json!({"action":"set","changes":[switch],"confirm":true}),
        )
        .await?;
        app.command(
            None,
            json!({"action":"set","fxType":10,"changes":[{"path":level,"value":1}]}),
        )
        .await?;
        assert!(
            app.command(None, json!({"action":"approve","id":id,"confirm":true}))
                .await
                .is_err()
        );
        let s = app.state.read().await;
        assert_eq!(s.values["/fx/1/par/03"], json!(0));
        assert!(!s.values.contains_key("/fx/1/par/16"));
        Ok(())
    }

    #[tokio::test]
    async fn graph_rejects_feedback_including_intermediate_steps() {
        let app = test_app().await;
        let mut s = app.state.write().await;
        s.profile = Some(Profile {
            loops: vec![
                ("/ch/01".into(), "/bus/1".into()),
                ("/ch/02".into(), "/bus/2".into()),
            ],
            ..Default::default()
        });
        for (k, v) in &mut s.values {
            if k.ends_with("/level") || k.ends_with("/grpon") || k.contains("link/") {
                *v = json!(0);
            }
        }
        assert!(validate(&s, &[send(1, 1, 0.2)]).is_err());
        assert!(validate(&s, &[send(1, 2, 0.2)]).is_ok());
        assert!(validate(&s, &[send(1, 2, 0.2), send(2, 1, 0.6), send(1, 2, 0.)]).is_err());
        assert!(validate(&s, &[send(1, 2, 0.2), send(1, 2, 0.), send(2, 1, 0.5)]).is_ok());
        let fx = Change {
            path: "/rtn/1/mix/01/level".into(),
            value: json!(0.7),
        };
        assert!(validate(&s, &[send(1, 7, 0.4), fx]).is_err());
        s.values.insert("/ch/01/mix/01/level".into(), json!(0.3));
        assert!(validate(&s, &[send(1, 1, 0.)]).is_ok());
        s.values.remove("/ch/01/mix/01/level");
        assert!(validate(&s, &[send(2, 1, 0.2)]).is_err());
        assert!(validate(&s, &[send(2, 1, 0.)]).is_ok());
    }
    #[tokio::test]
    async fn session_guard_and_stale_approval() {
        let app = test_app().await;
        app.db.issue("agent", "test", "secret", 3600).unwrap();
        let change = json!({"action":"set","changes":[{"path":"/headamp/01/gain","value":0.35}],"confirm":true});
        assert!(
            app.command(app.db.identify("secret"), change.clone())
                .await
                .is_err()
        );
        app.db.arm(true).unwrap();
        let who = app.db.identify("secret");
        let id = app.command(who.clone(), change.clone()).await.unwrap()["pending"].clone();
        assert!(id.is_string());
        app.state
            .write()
            .await
            .values
            .insert("/headamp/01/gain".into(), json!(0.25));
        assert!(
            app.command(None, json!({"action":"approve","id":id,"confirm":true}))
                .await
                .is_err()
        );
        let id = app.command(who.clone(), change.clone()).await.unwrap()["pending"].clone();
        app.command(None, json!({"action":"approve","id":id,"confirm":true}))
            .await
            .unwrap();
        app.db.revoke("test").unwrap();
        assert!(app.command(who, change).await.is_err());
    }
    #[tokio::test]
    async fn scene_is_scoped_and_recall_is_guarded() {
        let app = test_app().await;
        app.command(None, json!({"action":"save","name":"test"}))
            .await
            .unwrap();
        assert!(
            !app.db
                .scene("test")
                .unwrap()
                .contains_key("/headamp/01/phantom")
        );
        let path = "/ch/01/mix/fader";
        let before = app.state.read().await.values[path].clone();
        app.command(
            None,
            json!({"action":"set","changes":[{"path":path,"value":0.2}]}),
        )
        .await
        .unwrap();
        assert!(
            app.command(None, json!({"action":"recall","name":"test"}))
                .await
                .is_err()
        );
        app.command(
            None,
            json!({"action":"recall","name":"test","confirm":true}),
        )
        .await
        .unwrap();
        assert_eq!(app.state.read().await.values[path], before);
    }

    #[tokio::test]
    async fn recovery_is_admin_only_and_cannot_recall_or_overwrite() -> Result<()> {
        let app = crate::test_app().await;
        let user = crate::sessions::BrowserSession::demo();
        let mut operator = user.clone();
        operator.role = "operator".into();
        let export = json!({"action":"backup"});
        assert!(
            app.browser_command(&operator, export.clone())
                .await
                .is_err()
        );
        let backup = app.browser_command(&user, export).await?;
        assert!(backup.get("agents").is_none() && backup.get("mixer_ip").is_none());
        let key = "/ch/01/mix/fader";
        let old = backup["values"][key].clone();
        let mut data = json!({"action":"recover","name":"Recovery","backup":backup});
        data["backup"]["values"] = json!({(key):0.18,"/headamp/01/phantom":1,"/-snap/load":4});
        assert!(app.browser_command(&operator, data.clone()).await.is_err());
        data["backup"]["model"] = json!("other");
        assert!(app.browser_command(&user, data.clone()).await.is_err());
        data["backup"]["model"] = backup["model"].clone();
        data["backup"]["demo"] = json!(false);
        assert!(app.browser_command(&user, data.clone()).await.is_err());
        data["backup"]["demo"] = json!(true);
        app.browser_command(&user, data.clone()).await?;
        assert_eq!(app.state.read().await.values[key], old);
        assert_eq!(json!(app.db.scene("Recovery")?), json!({(key):0.18}));
        data["confirm"] = json!(true);
        assert!(app.browser_command(&user, data).await.is_err());
        let s = app.state.read().await;
        let recall = json!({"action":"recall","name":"Recovery","target":{(key):0.4},"generation":s.telemetry.generation(),"epoch":s.epoch,"confirm":true});
        drop(s);
        assert!(app.browser_command(&user, recall).await.is_err());
        assert_eq!(app.state.read().await.values[key], old);
        Ok(())
    }
}
