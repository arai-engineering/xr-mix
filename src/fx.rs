//! An FX path keeps its address across algorithm changes, but can change
//! meaning, range and even OSC argument type.
use crate::{Change, Values};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::sync::LazyLock;

// Indexed by algorithm, then one-based parameter minus one. Zero denotes a
// normalized float. Positive entries count the valid zero-based OSC choices.
static TYPES: LazyLock<Vec<Vec<u8>>> =
    LazyLock::new(|| serde_json::from_str(include_str!("fx-types.json")).expect("FX catalog"));

pub fn options(path: &str, values: &Values) -> Result<u8> {
    let (slot, parameter) = path.split_once("/par/").context("Expected FX parameter")?;
    let algorithm = values
        .get(&format!("{slot}/type"))
        .and_then(Value::as_u64)
        .context("Missing FX algorithm")?;
    let index = parameter
        .parse::<usize>()?
        .checked_sub(1)
        .context("FX parameter starts at 1")?;
    let row = TYPES
        .get(usize::try_from(algorithm)?)
        .context("Unknown FX algorithm")?;
    // The references disagree on the Fair M/S and Dual Enhancer layouts.
    // Extra reported parameters can mean even the lower indices have shifted.
    if matches!(algorithm, 42 | 48) {
        let prefix = format!("{slot}/par/");
        let extra = format!("{prefix}{:02}", row.len() + 1);
        ensure!(
            !values
                .range(extra..)
                .next()
                .is_some_and(|(p, _)| p.starts_with(&prefix)),
            "Unrecognized FX parameter layout for {slot}"
        );
    }
    let &count = row
        .get(index)
        .with_context(|| format!("Unknown FX parameter {path} for algorithm {algorithm}"))?;
    let current = values
        .get(path)
        .with_context(|| format!("Waiting for {path}"))?;
    let supported = if count == 0 {
        current.is_f64() && current.as_f64().is_some_and(|x| (0.0..=1.0).contains(&x))
    } else {
        current.as_u64().is_some_and(|x| x < u64::from(count))
    };
    ensure!(supported, "Unexpected OSC type or value for {path}");
    Ok(count)
}

// Keep the observed wire types and slot algorithms with queued changes.
// Also include these dependencies when deciding whether an approval is stale.
pub fn snapshot(changes: &[Change], verify: &[Change], values: &Values) -> Result<Values> {
    let mut fx = Values::new();
    for change in changes.iter().chain(verify) {
        if let Some((slot, _)) = change.path.split_once("/par/") {
            let key = format!("{slot}/type");
            fx.insert(
                key.clone(),
                values.get(&key).context("Missing FX algorithm")?.clone(),
            );
            fx.insert(
                change.path.clone(),
                values
                    .get(&change.path)
                    .context("Missing FX parameter")?
                    .clone(),
            );
        }
    }
    ensure!(
        !changes
            .iter()
            .any(|c| c.path.ends_with("/type") && fx.contains_key(&c.path)),
        "Read the new effect before editing its parameters"
    );
    Ok(fx)
}

pub fn check_algorithm(path: &str, snapshot: &Values, values: &Values) -> Result<()> {
    if let Some((slot, _)) = path.split_once("/par/") {
        let key = format!("{slot}/type");
        ensure!(
            values
                .get(&key)
                .is_some_and(|v| snapshot.get(&key) == Some(v)),
            "FX algorithm changed. Read the new effect first."
        );
    }
    Ok(())
}

pub fn reset_demo(values: &mut Values, slot: &str, algorithm: usize) {
    let prefix = format!("{slot}/par/");
    values.retain(|p, _| !p.starts_with(&prefix));
    values.insert(format!("{slot}/type"), json!(algorithm));
    for (i, &count) in TYPES[algorithm].iter().enumerate() {
        let initial = if count == 0 { json!(0.5) } else { json!(0) };
        values.insert(format!("{prefix}{:02}", i + 1), initial);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params;
    use rosc::OscType;

    #[test]
    fn catalog_drives_the_simulator_and_osc_argument_types() -> Result<()> {
        assert_eq!(TYPES.len(), 61);
        let mut values = Values::new();
        for (id, row) in TYPES.iter().enumerate() {
            assert!((1..=64).contains(&row.len()));
            reset_demo(&mut values, "/fx/1", id);
            assert_eq!(values.len(), 1 + row.len());
            for (index, &count) in row.iter().enumerate() {
                let path = format!("/fx/1/par/{:02}", index + 1);
                let encode = |value| {
                    params::encode(
                        &Change {
                            path: path.clone(),
                            value,
                        },
                        &values,
                    )
                };
                assert_eq!(options(&path, &values)?, count);
                if count == 0 {
                    assert_eq!(encode(json!(0))?, OscType::Float(0.0));
                    assert_eq!(encode(json!(1))?, OscType::Float(1.0));
                    assert!(encode(json!(1.01)).is_err());
                } else {
                    assert!(count >= 2);
                    assert_eq!(
                        encode(json!(count - 1))?,
                        OscType::Int(i32::from(count) - 1)
                    );
                    for bad in [json!(-1), json!(count), json!(1.0), json!(0.5)] {
                        assert!(encode(bad).is_err());
                    }
                }
            }
        }
        Ok(())
    }

    #[test]
    fn unexpected_longer_layout_blocks_the_whole_slot() {
        for (algorithm, extra) in [(42, 14), (48, 18)] {
            let mut values = Values::new();
            reset_demo(&mut values, "/fx/2", algorithm);
            assert!(options("/fx/2/par/01", &values).is_ok());
            values.insert(format!("/fx/2/par/{extra}"), json!(0.5));
            assert!(options("/fx/2/par/01", &values).is_err());
        }
    }

    #[test]
    fn unknown_and_mismatched_readbacks_remain_visible_but_cannot_be_edited() {
        let path = "/fx/2/par/03";
        let mut values = Values::new();
        let change = Change {
            path: path.into(),
            value: json!(1),
        };
        values.insert("/fx/2/type".into(), json!(10)); // Stereo Delay, three choices.
        assert!(params::validate(&change, &values).is_err());
        for arg in [
            OscType::Float(0.0),
            OscType::Int(-1),
            OscType::Int(3),
            OscType::String("on".into()),
        ] {
            values.insert(path.into(), params::decode(path, &arg).unwrap());
            assert!(params::validate(&change, &values).is_err());
        }
        values.insert(path.into(), json!(0));
        assert!(params::validate(&change, &values).is_ok());
        values.insert("/fx/2/type".into(), json!(2)); // Rich Plate, continuous.
        assert!(params::validate(&change, &values).is_err());
        values.insert(path.into(), json!(0.0));
        assert!(params::validate(&change, &values).is_ok());
        for raw in [OscType::Int(61), OscType::Float(2.0)] {
            let path = "/fx/2/type";
            values.insert(path.into(), params::decode(path, &raw).unwrap());
            assert!(params::validate(&change, &values).is_err());
        }
        values.remove("/fx/2/type");
        assert!(params::validate(&change, &values).is_err());
    }
}
