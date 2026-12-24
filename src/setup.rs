//! One-shot installation is deliberately separate from normal service startup.
//! A patch can never enable outputs, external sends or phantom power.
use crate::{App, Change, Profile, Values, fx, params};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::json;
use std::{
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Deserialize)]
struct Patch {
    model: String,
    firmware: String,
    #[serde(flatten)]
    profile: Profile,
    changes: Vec<Change>,
    #[serde(default)]
    verify: Vec<Change>,
}

fn guards() -> Vec<Change> {
    let mut guards = vec![
        Change {
            path: "/lr/mix/on".into(),
            value: json!(0),
        },
        Change {
            path: "/config/solo/mute".into(),
            value: json!(1),
        },
    ];
    for n in 1..=6 {
        guards.push(Change {
            path: format!("/bus/{n}/mix/on"),
            value: json!(0),
        });
    }
    guards
}

fn cut_sends() -> Vec<Change> {
    let mut sends = vec![];
    let inputs = (1..=16)
        .map(|i| format!("/ch/{i:02}"))
        .chain((1..=4).map(|i| format!("/rtn/{i}")))
        .chain(["/rtn/aux".into()]);
    for ch in inputs {
        for j in 1..=10 {
            sends.push(Change {
                path: format!("{ch}/mix/{j:02}/level"),
                value: json!(0.0),
            });
            if j <= 6 {
                sends.push(Change {
                    path: format!("{ch}/mix/{j:02}/grpon"),
                    value: json!(0),
                });
            }
        }
    }
    sends
}

pub async fn backup(app: &App, dir: &Path) -> Result<()> {
    let path = dir.join(format!(
        "backup-{}.json",
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis()
    ));
    let s = app.state.read().await;
    ensure!(
        s.connected && !s.values.is_empty(),
        "Cannot save offline state"
    );
    let file = fs::File::create_new(&path)?;
    serde_json::to_writer_pretty(&file, &*s)?;
    file.sync_all()?;
    println!("Saved {} parameters to {}", s.values.len(), path.display());
    Ok(())
}

fn equivalent(c: &Change, values: &Values) -> bool {
    let Some(actual) = values.get(&c.path) else {
        return false;
    };
    if actual == &c.value {
        return true;
    }
    if let (Some(a), Some(b)) = (actual.as_f64(), c.value.as_f64()) {
        let tolerance = if b == 0. {
            0.
        } else if c.path.ends_with("/fader") {
            0.00101
        } else {
            0.005
        };
        return (a - b).abs() <= tolerance;
    }
    false
}

fn plan(patch: &Patch, values: &Values) -> Result<(Vec<Change>, Values)> {
    let guards = guards();
    let cuts = cut_sends();
    for c in guards
        .iter()
        .chain(&cuts)
        .chain(&patch.changes)
        .chain(&patch.verify)
    {
        params::validate(c, values)?;
        ensure!(
            values.contains_key(&c.path),
            "Missing mixer parameter {}",
            c.path
        );
    }
    for c in &patch.changes {
        if let Some(lock) = guards.iter().chain(&cuts).find(|lock| lock.path == c.path) {
            ensure!(
                lock.value.as_f64() == c.value.as_f64(),
                "Would release safety lock on {}",
                c.path
            );
        }
        ensure!(
            !c.path.starts_with("/-stat/") && (!c.path.ends_with("/phantom") || c.value == 0),
            "Unsafe patch command {}",
            c.path
        );
    }
    let mut result = guards;
    result.extend(cuts.iter().filter(|c| !equivalent(c, values)).cloned());
    result.extend(patch.changes.clone());
    Ok((result, fx::snapshot(&patch.changes, &patch.verify, values)?))
}

pub async fn install(
    app: App,
    dir: &Path,
    path: &Path,
    apply: bool,
    address: std::net::SocketAddr,
) -> Result<()> {
    let patch: Patch = serde_json::from_slice(&fs::read(path)?)?;
    let s = app.state.read().await;
    ensure!(
        s.model == patch.model && s.firmware == patch.firmware,
        "Unexpected model or firmware"
    );
    ensure!(
        s.values.get("/-stat/tape/state") == Some(&json!(0)),
        "Stop USB transport before setup"
    );
    let (changes, fx) = plan(&patch, &s.values)?;
    println!(
        "{} verified addresses, {} ordered writes, {} return constraints",
        s.values.len(),
        changes.len(),
        patch.profile.loops.len()
    );
    drop(s);
    if !apply {
        println!("Preview only. No settings changed.");
        return Ok(());
    }
    backup(&app, dir).await?;
    let count = guards().len();
    app.driver
        .apply(changes[..count].to_vec())
        .await
        .context("Output mute unverified. Inspect mixer before continuing")?;
    println!("Main, monitors and all buses muted.");
    for chunk in changes[count..].chunks(32) {
        app.driver
            .apply_checked(chunk.to_vec(), None, fx.clone())
            .await
            .context("Partial setup. Inspect the mixer. Do not unmute.")?;
    }
    // Read every parameter again on a fresh socket to catch secondary changes
    // caused by stereo pairing, FX algorithms and hardware normalization.
    drop(app);
    let app = App::new(
        crate::store::Store::new(rusqlite::Connection::open_in_memory()?)?,
        Some(address),
        None,
    )?;
    app.ready().await?;
    let s = app.state.read().await;
    ensure!(s.connected, "Connection lost during setup");
    let mut expected = Values::new();
    for c in guards()
        .iter()
        .chain(&cut_sends())
        .chain(&patch.changes)
        .chain(&patch.verify)
    {
        expected.insert(c.path.clone(), c.value.clone());
    }
    let mut differences = 0;
    for (path, value) in expected {
        let c = Change { path, value };
        if !equivalent(&c, &s.values)
            || params::validate(&c, &s.values).is_err()
            || fx::check_algorithm(&c.path, &fx, &s.values).is_err()
        {
            eprintln!(
                "{} expected {} received {:?}",
                c.path,
                c.value,
                s.values.get(&c.path)
            );
            differences += 1;
        }
    }
    ensure!(
        differences == 0,
        "{differences} differences after setup. Keep outputs muted"
    );
    println!("Patch applied. Outputs muted, external sends down.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fx_setup_checks_bounds_and_rejects_switches_before_chunking() {
        let mut values = params::defaults();
        fx::reset_demo(&mut values, "/fx/1", 10);
        let mut patch = Patch {
            model: "XR16W".into(),
            firmware: "test".into(),
            profile: Profile::default(),
            changes: vec![Change {
                path: "/fx/1/par/03".into(),
                value: json!(2),
            }],
            verify: vec![],
        };
        let (_, fx) = plan(&patch, &values).unwrap();
        assert_eq!(fx["/fx/1/type"], 10);
        patch.changes[0].value = json!(3);
        assert!(plan(&patch, &values).is_err());
        patch.changes[0].value = json!(1);
        patch.changes.push(Change {
            path: "/fx/1/type".into(),
            value: json!(2),
        });
        assert!(plan(&patch, &values).is_err());
        patch.verify.push(patch.changes.remove(0));
        assert!(plan(&patch, &values).is_err());
    }

    #[test]
    fn installation_silences_returns_and_rejects_output_and_power_changes() {
        let mut values = params::defaults();
        values.insert("/ch/01/mix/02/level".into(), json!(0.65));
        let mut patch = Patch {
            model: "XR16W".into(),
            firmware: "test".into(),
            profile: Profile::default(),
            changes: vec![],
            verify: vec![],
        };
        let (planned, _) = plan(&patch, &values).unwrap();
        assert_eq!(planned.first().unwrap().path, "/lr/mix/on");
        assert!(
            planned
                .iter()
                .any(|c| c.path == "/ch/01/mix/02/level" && c.value == 0.0)
        );
        for (p, v) in [
            ("/lr/mix/on", 1),
            ("/bus/1/mix/on", 1),
            ("/config/solo/mute", 0),
            ("/ch/01/mix/01/level", 1),
            ("/headamp/01/phantom", 1),
        ] {
            patch.changes = vec![Change {
                path: p.into(),
                value: json!(v),
            }];
            assert!(plan(&patch, &values).is_err());
        }
    }
}
