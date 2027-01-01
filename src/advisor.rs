//! The model can select a measured listening check. It cannot supply an OSC
//! address or value, invent evidence, or give itself permission to apply it.
use crate::{Agent, App, Change, State, Values, params, store, telemetry};
use anyhow::{Context, Result, ensure};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Instant;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Window {
    /// Rolling window in seconds. Choose 15 (default), 30 or 60.
    seconds: Option<u32>,
}

impl Window {
    pub fn seconds(&self) -> Result<u32, String> {
        match self.seconds.unwrap_or(15) {
            n @ (15 | 30 | 60) => Ok(n),
            _ => Err("Choose 15, 30 or 60 seconds".into()),
        }
    }
}

#[derive(Deserialize, JsonSchema, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    /// From the latest get_mix_report with this token.
    report_id: String,
    /// One-based option number in review_options.
    option: usize,
}

#[derive(Clone, Serialize)]
pub struct Check {
    pub channel: u8,
    pub evidence: String,
    pub suggestion: String,
    pub limitation: String,
    pub change: Change,
    #[serde(skip)]
    peak_bin: Option<u64>,
}

#[derive(Clone)]
pub struct Report {
    id: String,
    session: i64,
    created: Instant,
    epoch: u64,
    generation: u64,
    seconds: u32,
    options: Vec<Check>,
}

#[derive(Clone, Serialize)]
pub struct Review {
    pub check: Check,
    #[serde(skip)]
    generation: u64,
    pub seconds: u32,
    #[serde(skip)]
    created: Instant,
    #[serde(skip)]
    epoch: u64,
}

impl Review {
    // Re-read the patch, listening path, link and active processor before
    // sending an approved change. A missed /xremote event is possible.
    pub(crate) fn readbacks(&self, v: &Values) -> Result<Values> {
        let ch = self.check.channel;
        let base = format!("/ch/{ch:02}");
        let odd = (ch - 1) / 2 * 2 + 1;
        let mut keys = vec![
            format!("/config/chlink/{odd}-{}", odd + 1),
            "/lr/mix/on".into(),
            "/lr/mix/fader".into(),
        ];
        keys.extend(
            [
                "config/insrc",
                "preamp/rtnsw",
                "mix/on",
                "mix/lr",
                "mix/fader",
                "grp/mute",
                "grp/dca",
            ]
            .map(|x| format!("{base}/{x}")),
        );
        let int = |suffix: &str| {
            v.get(&format!("{base}/{suffix}"))
                .and_then(Value::as_u64)
                .context("Signal patch unavailable")
        };
        let (mute, dca) = (int("grp/mute")?, int("grp/dca")?);
        for n in 1..=4 {
            let bit = 1 << (n - 1);
            if mute & bit != 0 {
                keys.push(format!("/config/mute/{n}"));
            }
            if dca & bit != 0 {
                keys.extend([format!("/dca/{n}/on"), format!("/dca/{n}/fader")]);
            }
        }
        let input = params::input_socket(v, &base).context("Signal patch unavailable")?;
        keys.push(format!("/headamp/{:02}/gain", params::headamp(input)));
        if self.check.peak_bin.is_some() {
            let band = self
                .check
                .change
                .path
                .strip_suffix("/g")
                .context("Invalid EQ band")?;
            keys.extend(telemetry::RTA_PATHS.map(String::from));
            keys.push(format!("{base}/eq/on"));
            keys.extend(["type", "f", "g", "q"].map(|p| format!("{band}/{p}")));
        } else {
            keys.extend(
                ["on", "mode", "keysrc", "mix", "thr", "ratio", "mgain"]
                    .map(|p| format!("{base}/dyn/{p}")),
            );
        }
        keys.into_iter()
            .map(|path| {
                let value = v
                    .get(&path)
                    .with_context(|| format!("Waiting for {path}"))?;
                Ok((path, value.clone()))
            })
            .collect()
    }

    pub fn supported(&self, state: &State) -> bool {
        self.current(state)
            && options(state, &telemetry::report(state, self.seconds))
                .iter()
                .any(|c| c.change == self.check.change && c.peak_bin == self.check.peak_bin)
    }

    pub fn current(&self, state: &State) -> bool {
        state.connected
            && state.epoch == self.epoch
            && self.created.elapsed().as_secs() < 120
            && state.telemetry.generation() == self.generation
            && state
                .telemetry
                .current(self.seconds, self.check.peak_bin.is_some())
    }
}

// An open path to LR is a prerequisite, never proof of audible output.
// Treat missing assignments and faders as unknown and withhold the check.
fn open_path(v: &Values, base: &str) -> bool {
    let passing = |k: &str| v.get(k).and_then(Value::as_f64).is_some_and(|x| x > 0.);
    let mask = |group: &str| {
        v.get(&format!("{base}/grp/{group}"))
            .and_then(Value::as_u64)
    };
    let (Some(dca), Some(mute)) = (mask("dca"), mask("mute")) else {
        return false;
    };
    passing("/lr/mix/on")
        && passing("/lr/mix/fader")
        && passing(&format!("{base}/mix/lr"))
        && passing(&format!("{base}/mix/fader"))
        && (1..=4).all(|n| {
            let bit = 1 << (n - 1);
            (dca & bit == 0
                || (passing(&format!("/dca/{n}/on")) && passing(&format!("/dca/{n}/fader"))))
                && (mute & bit == 0 || v.get(&format!("/config/mute/{n}")) == Some(&json!(0)))
        })
}

// Use an already active processor on an unlinked input. Linked
// channels need evidence on both sides and are deliberately advisory only.
fn options(s: &State, data: &Value) -> Vec<Check> {
    let v = &s.values;
    let mut checks = vec![];
    if !s.connected || data["banks"]["levels"]["status"] != "ready" {
        return checks;
    }
    if data["findings"]
        .as_array()
        .is_none_or(|rows| rows.iter().any(|row| row["severity"] == "warning"))
    {
        return checks;
    }
    for ch in 1u8..=16 {
        let row = &data["inputs"][usize::from(ch - 1)];
        let odd = (ch - 1) / 2 * 2 + 1;
        let base = format!("/ch/{ch:02}");
        let param = |p: &str| v.get(&format!("{base}/{p}"));
        let enabled = |p: &str| param(p).is_some_and(|x| x == 1);
        let raw = |p: &str| param(p).and_then(Value::as_f64);
        if v.get(&format!("/config/chlink/{odd}-{}", odd + 1)) != Some(&json!(0))
            || !enabled("mix/on")
            || !open_path(v, &base)
            || row["input_source"].as_u64().is_none()
            || row["channel"] != ch
            || row["typical_dbfs"].as_f64().is_none_or(|x| x <= -60.)
            || row["peak_dbfs"]
                .as_f64()
                .is_none_or(|x| !(-36.0..-3.0).contains(&x))
        {
            continue;
        }
        let seconds = &data["seconds"];
        // Sustained heavy reduction warrants checking the threshold. This
        // does not establish that the mix needs less compression.
        if data["banks"]["dynamics"]["status"] == "ready"
            && enabled("dyn/on")
            && raw("dyn/mode") == Some(0.)
            && raw("dyn/keysrc") == Some(0.)
            && raw("dyn/mix").is_some_and(|x| x > 0.)
            && let Some(gr) = row["median_reduction_db"].as_f64().filter(|x| *x >= 8.)
            && let Some(t) = raw("dyn/thr").filter(|x| *x <= 1. - 1. / 60.)
        {
            checks.push(Check {
                channel:ch,
                evidence:format!("{seconds} s · Input {ch} median compressor reduction was {gr:.1} dB."),
                suggestion:format!("Compare threshold {:.1} → {:.1} dB.", t*60.-60., t*60.-59.),
                limitation:"May increase peaks. Intentional compression can sound better. Listen at low level.".into(),
                change: Change{path:format!("{base}/dyn/thr"),value:json!(t+1./60.)},
                peak_bin:None
            });
        }
        let spectrum = &data["spectrum"];
        if data["banks"]["spectrum"]["status"] != "ready"
            || spectrum["source"] != ch - 1
            || spectrum["post_eq"] != false
            || !enabled("eq/on")
        {
            continue;
        }
        // Never set a new frequency or enable a processor from RTA bins.
        // Only offer attenuation on an existing bell close to the observed bin.
        for b in 1..=4 {
            let band = format!("eq/{b}");
            let Some(freq) = raw(&format!("{band}/f")) else {
                continue;
            };
            let hz = 20. * 1000f64.powf(freq);
            let Some(g) = raw(&format!("{band}/g")) else {
                continue;
            };
            if raw(&format!("{band}/type")) != Some(2.) || g < 1. / 30. {
                continue;
            }
            let Some(peak) = spectrum["peaks"].as_array().and_then(|peaks| {
                peaks.iter().find(|peak| {
                    peak["hz"]
                        .as_f64()
                        .is_some_and(|f| (hz / f).log2().abs() <= 0.17)
                        && peak["persistence_pct"].as_f64().is_some_and(|p| p >= 80.)
                })
            }) else {
                continue;
            };
            checks.push(Check {
                channel:ch,
                evidence:format!("{seconds} s · Input {ch} pre-EQ peak near {} Hz in {}% of readings.", peak["hz"], peak["persistence_pct"]),
                suggestion:format!("Compare band {b} at {hz:.0} Hz, {:.1} → {:.1} dB.",g*30.-15.,g*30.-16.),
                limitation:"Shared analyzer source inferred. A sustained note can produce the same peak. Listen before keeping the cut.".into(),
                change: Change{path:format!("{base}/{band}/g"),value:json!(g-1./30.)},
                peak_bin:peak["bin"].as_u64()
            });
            break;
        }
    }
    checks
}

pub fn report(s: &State, seconds: u32) -> (Value, Vec<Check>) {
    let mut data = telemetry::report(s, seconds);
    let list = options(s, &data);
    data["review_options"] = json!(list);
    (data, list)
}

impl App {
    pub async fn mix_report(&self, who: &Agent, seconds: u32) -> Result<Value> {
        let snapshot = self.state.read().await.clone();
        let (mut data, list) = report(&snapshot, seconds);
        {
            let mut s = self.state.write().await;
            self.db.refresh(&mut s)?;
            s.reports.remove(&who.identity);
            if !list.is_empty()
                && s.armed
                && s.access
                    .iter()
                    .any(|a| a.proposal_only && a.identity == who.identity)
                && s.connected
                && s.epoch == snapshot.epoch
                && s.telemetry.generation() == snapshot.telemetry.generation()
            {
                let id = store::secret();
                data["report_id"] = json!(id);
                s.reports.retain(|_, r| r.created.elapsed().as_secs() < 120);
                if s.reports.len() >= 32 {
                    s.reports.pop_first();
                }
                let report = Report {
                    id,
                    session: who.session,
                    created: Instant::now(),
                    epoch: s.epoch,
                    generation: s.telemetry.generation(),
                    seconds,
                    options: list,
                };
                s.reports.insert(who.identity.clone(), report);
            }
        }
        Ok(data)
    }
}

pub fn select(s: &mut State, who: &Agent, body: Value) -> Result<(Review, Instant)> {
    let selected: Selection = serde_json::from_value(body)?;
    let report = s
        .reports
        .get(&who.identity)
        .filter(|r| {
            r.id == selected.report_id
                && r.session == who.session
                && s.connected
                && s.epoch == r.epoch
                && r.created.elapsed().as_secs() < 120
        })
        .context("Request a fresh mix report while armed")?;
    let check = report
        .options
        .get(
            selected
                .option
                .checked_sub(1)
                .context("Options start at 1")?,
        )
        .context("Unknown report option")?
        .clone();
    let review = Review {
        check,
        generation: report.generation,
        seconds: report.seconds,
        created: report.created,
        epoch: report.epoch,
    };
    ensure!(
        review.supported(s),
        "Measurements changed or expired. Request a fresh report"
    );
    let created = report.created;
    s.reports.remove(&who.identity);
    Ok((review, created))
}

pub fn context(values: &Values, ch: u8) -> Values {
    let prefix = format!("/ch/{ch:02}/");
    values
        .iter()
        .filter(|(k, _)| {
            k.starts_with(&prefix)
                || k.starts_with("/headamp/")
                || k.starts_with("/config/chlink/")
                || k.contains("/rta/")
        })
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{sessions::BrowserSession, test_app};

    fn measurements(s: &mut State) {
        let mut dynamics = [0.; 39];
        dynamics[16] = -12.;
        s.telemetry.fill_window([-15.; 40], dynamics, [-90.; 100]);
    }

    #[tokio::test]
    async fn proposal_only_cannot_write_or_replay_and_operator_sees_evidence() -> Result<()> {
        let app = test_app().await;
        app.db.issue("advisor", "listener", "token", 300)?;
        app.db.issue("agent", "engineer", "regular", 300)?;
        app.db.arm(true)?;
        let direct = app.db.permit("engineer")?;
        app.db.set_arm(true, true)?;
        assert!(direct.check().is_err());
        assert!(app.db.permit("engineer").is_err());
        let agent = app.db.identify("token").unwrap();
        let change = json!({"path":"/ch/01/dyn/thr","value":0.2});
        for body in [
            json!({"action":"set","changes":[change],"confirm":true}),
            json!({"action":"save","name":"Unsafe"}),
            json!({"action":"recall","name":"Test"}),
            json!({"action":"approve","confirm":true}),
        ] {
            assert!(app.command(Some(agent.clone()), body).await.is_err());
        }
        let permit = app.db.permit(&agent.name)?;
        assert!(
            permit
                .check_target(&serde_json::from_value(change)?, &*app.state.read().await)
                .is_err()
        );
        assert!(app.mix_report(&agent, 15).await?["report_id"].is_null());
        for stale in [true, false] {
            measurements(&mut *app.state.write().await);
            let report = app.mix_report(&agent, 15).await?;
            let item = &report["review_options"][0];
            assert_eq!(item["channel"], 1, "{report}");
            let request = json!({"action":"propose","selection":{"report_id":report["report_id"],"option":1}});
            let pending = app.command(Some(agent.clone()), request.clone()).await?;
            assert!(app.command(Some(agent.clone()), request).await.is_err());
            let path = "/ch/01/dyn/thr";
            assert_eq!(app.state.read().await.values[path], 0.5);
            let approve = json!({"action":"approve","confirm":true,"id":pending["pending"]});
            if stale {
                app.command(
                    None,
                    json!({"action":"set","changes":[{"path":"/ch/01/eq/on","value":0}]}),
                )
                .await?;
                assert!(app.command(None, approve).await.is_err());
                assert_eq!(app.state.read().await.values[path], 0.5);
            } else {
                let receipt = app
                    .browser_command(&BrowserSession::demo(), approve)
                    .await?;
                assert_eq!(receipt["applied"], 1);
                assert_eq!(receipt["before_values"][path], 0.5);
                assert_eq!(receipt["applied_values"][path], item["change"]["value"]);
                assert_eq!(app.state.read().await.values[path], item["change"]["value"]);
            }
        }
        app.db.issue("viewer", "listener", "observer", 300)?;
        assert!(app.db.identify("token").is_none());
        assert!(permit.check().is_err());
        Ok(())
    }

    #[tokio::test]
    async fn eq_requires_matching_pre_eq_peak_and_suppresses_hot_or_linked_sources() {
        let app = test_app().await;
        let mut s = app.state.write().await;
        s.values.insert("/-stat/rta/source".into(), json!(0));
        s.values.insert("/-stat/rta/pos".into(), json!(0));
        let mut bins = [-90.; 100];
        bins[17] = -24.;
        s.telemetry.fill_window([-12.; 40], [0.; 39], bins);
        let checks = report(&s, 15).1;
        assert_eq!(checks.len(), 1);
        assert_eq!(checks[0].change.path, "/ch/01/eq/1/g");
        s.values.insert("/-stat/rta/pos".into(), json!(1));
        assert!(report(&s, 15).1.is_empty());
        s.values.insert("/-stat/rta/pos".into(), json!(0));
        s.values.insert("/config/chlink/1-2".into(), json!(1));
        assert!(report(&s, 15).1.is_empty());
        s.values.insert("/config/chlink/1-2".into(), json!(0));
        s.telemetry.fill_window([-1.; 40], [0.; 39], bins);
        assert!(report(&s, 15).1.is_empty());
    }

    #[tokio::test]
    async fn no_option_for_a_brief_spike_dry_mix_or_unknown_monitor_path() {
        let app = test_app().await;
        let mut s = app.state.write().await;
        measurements(&mut s);
        let mut data = telemetry::report(&s, 15);
        assert_eq!(options(&s, &data).len(), 1);
        data["inputs"][0]["median_reduction_db"] = json!(0.);
        assert!(options(&s, &data).is_empty());
        for (path, value) in [
            ("/ch/01/dyn/mix", 0),
            ("/ch/01/mix/lr", 0),
            ("/ch/01/mix/fader", 0),
            ("/config/mute/1", 1),
            ("/dca/1/on", 0),
            ("/dca/1/fader", 0),
            ("/lr/mix/on", 0),
        ] {
            let old = s.values.insert(path.into(), json!(value)).unwrap();
            assert!(report(&s, 15).1.is_empty(), "{path}");
            s.values.insert(path.into(), old);
        }
        let mut review = Review {
            seconds: 15,
            generation: s.telemetry.generation(),
            check: report(&s, 15).1.remove(0),
            created: Instant::now(),
            epoch: s.epoch,
        };
        assert!(review.supported(&s));
        review.created -= std::time::Duration::from_secs(121);
        assert!(!review.supported(&s));
        review.created = Instant::now();
        s.telemetry.observe("1", &[-0.1; 40]);
        assert!(review.current(&s));
        assert!(!review.supported(&s));
        s.values.remove("/ch/01/grp/dca");
        assert!(!open_path(&s.values, "/ch/01"));
    }

    #[tokio::test]
    async fn receipt_includes_linked_peer_and_refuses_stale_edits() -> Result<()> {
        let app = test_app().await;
        let user = BrowserSession::demo();
        let path = "/ch/05/eq/1/g";
        let peer = "/ch/06/eq/1/g";
        let old = app.state.read().await.values[path].clone();
        let body = json!({"action":"set","changes":[{"path":path,"value":0.2}],"expected":{(path):old},"epoch":0});
        let result = app.browser_command(&user, body.clone()).await?;
        assert_eq!(result["before_values"][peer], old);
        assert_eq!(result["applied_values"][peer], 0.2);
        assert!(app.browser_command(&user, body).await.is_err());
        Ok(())
    }
}
