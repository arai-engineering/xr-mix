//! Single allowlist for synchronization, input validation and wire types.
//! X AIR uses zero-padded input/send IDs but unpadded bus, FX and DCA IDs.
use crate::{Change, Values, fx};
use anyhow::{Result, bail, ensure};
use rosc::OscType;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Access {
    Mix,
    Live,
    Guarded,
    ReadOnly,
}

#[derive(Clone, Copy)]
enum Kind {
    Unit,
    Enum(i32),
    Label,
    SnapshotLabel,
    Text,
    Counter,
    Fx,
    FxType,
}
use Access::*;
use Kind::*;
const SWITCH: Kind = Enum(1);

/// OSC input sources are zero-based. Only the sixteen physical sockets
/// have input gains, regardless of which channel uses the socket.
pub(crate) fn input_socket(values: &Values, strip: &str) -> Option<usize> {
    let source = values.get(&format!("{strip}/config/insrc"))?.as_u64()?;
    (source < 16).then(|| source as usize + 1)
}

/// XR16 and XR16W skip the eight XR18-only mic preamps. Slots 09–16
/// can echo writes even though they do not control the line inputs.
pub(crate) fn headamp(input: usize) -> usize {
    debug_assert!((1..=16).contains(&input));
    if input <= 8 { input } else { input + 8 }
}

#[derive(Clone, Copy)]
struct Spec {
    kind: Kind,
    access: Access,
}

#[derive(Default)]
struct Catalog(BTreeMap<String, Spec>);

impl Catalog {
    fn add(&mut self, path: impl Into<String>, kind: Kind, access: Access) {
        let prev = self.0.insert(path.into(), Spec { kind, access });
        assert!(prev.is_none(), "duplicate XR parameter");
    }

    fn fields(&mut self, base: &str, names: &str, kind: Kind, access: Access) {
        for name in names.split_whitespace() {
            self.add(format!("{base}/{name}"), kind, access);
        }
    }

    fn strip(&mut self, base: &str) {
        self.fields(base, "config/name", Label, Mix);
        self.fields(base, "config/color", Enum(15), Mix);
        if base.starts_with("/dca/") {
            self.fields(base, "on", SWITCH, Mix);
            self.fields(base, "fader", Unit, Mix);
            return;
        }
        self.fields(base, "mix/on", SWITCH, Mix);
        self.fields(base, "mix/fader", Unit, Mix);
        if base != "/lr" {
            self.fields(base, "grp/dca grp/mute", Enum(15), Mix);
        }
        if base.starts_with("/fxsend/") {
            return;
        }
        self.fields(base, "mix/pan", Unit, Mix);
        if base != "/lr" {
            self.fields(base, "mix/lr", SWITCH, Guarded);
        }
        let output = base.starts_with("/bus/") || base == "/lr";
        self.fields(base, "eq/on", SWITCH, Mix);
        for b in 1..=if output { 6 } else { 4 } {
            let band = format!("{base}/eq/{b}");
            self.fields(&band, "type", Enum(5), Mix);
            self.fields(&band, "f g q", Unit, Mix);
        }
        if output {
            self.fields(base, "eq/mode", Enum(2), Mix);
            self.fields(&format!("{base}/geq"),
                "20 25 31.5 40 50 63 80 100 125 160 200 250 315 400 500 630 800 1k 1k25 1k6 2k 2k5 3k15 4k 5k 6k3 8k 10k 12k5 16k 20k",
                Unit, Mix);
        } else {
            self.fields(base, "preamp/rtntrim", Unit, Guarded);
            self.fields(base, "preamp/rtnsw", SWITCH, Guarded);
            self.fields(
                base,
                "config/rtnsrc",
                Enum(if base.starts_with("/rtn/") { 8 } else { 17 }),
                Guarded,
            );
            for n in 1..=10 {
                let send = format!("{base}/mix/{n:02}");
                self.fields(&send, "level", Unit, Mix);
                self.fields(&send, "tap", Enum(if n <= 6 { 5 } else { 4 }), Guarded);
                if n <= 6 {
                    self.fields(&send, "grpon", SWITCH, Guarded);
                    if n % 2 == 1 {
                        self.fields(&send, "pan", Unit, Mix);
                    }
                }
            }
        }
        if base.starts_with("/rtn/") {
            return;
        }
        self.fields(base, "insert/on", SWITCH, Guarded);
        self.fields(
            base,
            "insert/sel",
            Enum(if base == "/lr" { 4 } else { 8 }),
            Guarded,
        );
        self.fields(base, "dyn/auto dyn/det dyn/env dyn/mode", SWITCH, Mix);
        self.fields(base, "dyn/ratio", Enum(11), Mix);
        self.fields(base, "dyn/knee dyn/mgain dyn/mix", Unit, Mix);
        self.processor(&format!("{base}/dyn"));
        if !output {
            self.fields(base, "config/insrc", Enum(15), Guarded);
            self.fields(base, "preamp/invert preamp/hpon", SWITCH, Mix);
            self.fields(base, "preamp/hpf", Unit, Mix);
            self.fields(base, "gate/mode", Enum(4), Mix);
            self.fields(base, "gate/range", Unit, Mix);
            self.processor(&format!("{base}/gate"));
            self.fields(base, "automix/group", Enum(2), Guarded);
            self.fields(base, "automix/weight", Unit, Mix);
        }
    }

    fn processor(&mut self, base: &str) {
        self.fields(base, "on filter/on", SWITCH, Mix);
        self.fields(base, "attack hold release thr filter/f", Unit, Mix);
        self.fields(base, "filter/type", Enum(8), Mix);
        if !base.starts_with("/lr/") {
            self.fields(base, "keysrc", Enum(22), Mix);
        }
    }
}

static PARAMS: LazyLock<BTreeMap<String, Spec>> = LazyLock::new(|| {
    let mut p = Catalog::default();
    for i in 1..=16 {
        p.strip(&format!("/ch/{i:02}"));
        p.add(format!("/headamp/{:02}/gain", headamp(i)), Unit, Guarded);
        if i <= 8 {
            p.add(format!("/headamp/{i:02}/phantom"), SWITCH, Guarded);
        }
    }
    for i in 1..=6 {
        p.strip(&format!("/bus/{i}"));
    }
    for (group, count) in [("ch", 16), ("bus", 6)] {
        for i in (1..=count).step_by(2) {
            p.add(
                format!("/config/{group}link/{i}-{}", i + 1),
                SWITCH,
                Guarded,
            );
        }
    }
    p.fields("/config/linkcfg", "fdrmute preamp dyn eq", SWITCH, Guarded);
    p.fields("/config/amixenable", "X Y", SWITCH, Guarded);
    p.fields("/config/amixlock", "X Y", SWITCH, Guarded);
    p.strip("/lr");
    p.strip("/rtn/aux");
    for i in 1..=4 {
        for group in ["dca", "rtn", "fxsend"] {
            p.strip(&format!("/{group}/{i}"));
        }
        p.add(format!("/config/mute/{i}"), SWITCH, Mix);
        p.add(format!("/fx/{i}/insert"), SWITCH, Guarded);
        p.add(format!("/fx/{i}/type"), FxType, Guarded);
        for k in 1..=64 {
            p.add(format!("/fx/{i}/par/{k:02}"), Fx, Live);
        }
        p.add(format!("/routing/aux/{i:02}/src"), Enum(37), Guarded);
        p.add(format!("/routing/aux/{i:02}/pos"), Enum(10), Guarded);
    }
    for i in 1..=2 {
        p.add(format!("/routing/main/{i:02}/src"), Enum(1), Guarded);
    }
    for i in 1..=18 {
        let access = if i <= 2 { Guarded } else { ReadOnly };
        p.add(format!("/routing/usb/{i:02}/src"), Enum(37), access);
        p.add(format!("/routing/usb/{i:02}/pos"), Enum(10), access);
    }
    for i in 1..=32 {
        p.add(format!("/-stat/solosw/{i:02}"), SWITCH, Live);
    }
    p.fields("/config/solo", "chmode busmode", SWITCH, Guarded);
    p.fields("/config/solo", "mute dim mono dimfpl", SWITCH, Guarded);
    p.fields("/config/solo", "level sourcetrim dimatt", Unit, Guarded);
    p.fields("/config/solo", "source", Enum(14), Guarded);
    p.add("/-stat/solo", SWITCH, ReadOnly);
    p.add("/-stat/rta/source", Enum(32), Live);
    p.add("/-stat/rta/pos", SWITCH, Live);
    p.add("/-prefs/rta/det", SWITCH, Live);
    p.add("/-prefs/rta/decay", Unit, Live);
    p.add("/-stat/usbmounted", SWITCH, ReadOnly);
    p.add("/-stat/tape/state", Enum(6), Guarded);
    p.fields("/-stat/tape", "etime rtime", Counter, ReadOnly);
    p.add("/-stat/tape/file", Text, ReadOnly);
    p.add("/-snap/index", Counter, ReadOnly);
    p.add("/-snap/name", Text, ReadOnly);
    for i in 1..=64 {
        p.add(format!("/-snap/{i:02}/name"), SnapshotLabel, Guarded);
        p.add(format!("/-snap/{i:02}/scope"), Text, ReadOnly);
    }
    p.0
});

pub fn paths() -> Vec<String> {
    PARAMS.keys().cloned().collect()
}

pub fn writable(path: &str) -> bool {
    PARAMS.get(path).is_some_and(|p| p.access != ReadOnly)
}

pub fn sensitive(path: &str) -> bool {
    PARAMS
        .get(path)
        .is_none_or(|p| matches!(p.access, Guarded | ReadOnly))
}

pub fn scene_safe(path: &str) -> bool {
    PARAMS.get(path).is_some_and(|p| p.access == Mix)
}

pub fn validate(change: &Change, values: &Values) -> Result<()> {
    encode(change, values).map(drop)
}

pub(crate) fn encode(change: &Change, values: &Values) -> Result<OscType> {
    let Change { path, value } = change;
    ensure!(writable(path), "unknown or read-only parameter {path}");
    let kind = match PARAMS[path].kind {
        FxType => Enum(60),
        Fx => match fx::options(path, values)? {
            0 => Unit,
            count => Enum(i32::from(count) - 1),
        },
        kind => kind,
    };
    match kind {
        Unit => {
            if let Some(v) = value.as_f64().filter(|v| (0.0..=1.0).contains(v)) {
                return Ok(OscType::Float(v as f32));
            }
            bail!("{path} expects a number from 0 to 1")
        }
        Enum(max) => {
            if let Some(v) = value.as_i64().filter(|v| (0..=i64::from(max)).contains(v)) {
                return Ok(OscType::Int(v as i32));
            }
            bail!("{path} expects an integer from 0 to {max}")
        }
        kind @ (Label | SnapshotLabel) => {
            let max = if matches!(kind, SnapshotLabel) {
                ensure!(
                    value.as_str().is_some_and(|s| !s.trim().is_empty()),
                    "Snapshot name is required"
                );
                31
            } else {
                12
            };
            if let Some(name) = value
                .as_str()
                .filter(|s| s.len() <= max && !s.contains(char::is_control))
            {
                return Ok(OscType::String(name.into()));
            }
            bail!("{path} expects a label of up to {max} bytes without control characters")
        }
        _ => bail!("read-only parameter {path}"),
    }
}

// Report only well-typed parameters in the catalog. In particular /xremote
// must never forward the console's unrelated Wi-Fi or network preferences.
pub(crate) fn decode(path: &str, raw: &OscType) -> Option<Value> {
    match (PARAMS.get(path)?.kind, raw) {
        (Unit, OscType::Float(v)) if (0.0..=1.0).contains(v) => Some(json!(v)),
        // Preserve the console's actual types for backups. Only writes are
        // gated by the active algorithm and its parameter bounds.
        (Fx | FxType, OscType::Float(v)) if v.is_finite() => Some(json!(v)),
        (Enum(max), OscType::Int(i)) if (0..=max).contains(i) => Some(json!(i)),
        (Counter | Fx | FxType, OscType::Int(i)) => Some(json!(i)),
        (Label | SnapshotLabel | Text | Fx | FxType, OscType::String(s)) => Some(json!(s)),
        _ => None,
    }
}

pub(crate) fn defaults() -> BTreeMap<String, Value> {
    PARAMS
        .iter()
        .filter_map(|(key, spec)| {
            let value = match spec.kind {
                Fx => return None, // Shaped by the active algorithm in the simulator.
                Unit => json!(0.5),
                Text | Label | SnapshotLabel => json!(""),
                Enum(_) | Counter | FxType => json!(0),
            };
            Some((key.clone(), value))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(path: &str, value: Value) -> Change {
        Change {
            path: path.into(),
            value,
        }
    }

    fn encode(c: &Change) -> Result<OscType> {
        super::encode(c, &Values::new())
    }

    fn validate(c: &Change) -> Result<()> {
        super::validate(c, &Values::new())
    }

    #[test]
    fn xr16_gains_are_guarded_and_skip_unused_mic_slots() {
        for input in 1..=16 {
            let slot = if input <= 8 { input } else { input + 8 };
            let path = format!("/headamp/{slot:02}/gain");
            assert!(sensitive(&path) && !scene_safe(&path));
            assert_eq!(
                encode(&set(&path, json!(0.140625))).unwrap(),
                OscType::Float(0.140625)
            );
            assert_eq!(writable(&format!("/headamp/{slot:02}/phantom")), input <= 8);
        }
        for slot in 9..=16 {
            let path = format!("/headamp/{slot:02}/gain");
            assert!(validate(&set(&path, json!(0.5))).is_err());
            assert_eq!(decode(&path, &OscType::Float(0.5)), None);
        }
    }

    #[test]
    fn catalog_has_exact_types_and_scene_scope() {
        for (path, value) in defaults() {
            if scene_safe(&path) {
                assert!(writable(&path) && !sensitive(&path), "{path}");
            }
            if writable(&path) && !path.starts_with("/-snap/") {
                let wire = encode(&set(&path, value.clone())).unwrap();
                assert_eq!(decode(&path, &wire), Some(value), "{path}");
            } else {
                assert!(validate(&set(&path, value)).is_err(), "{path}");
            }
        }
        for path in [
            "/ch/16/mix/10/level",
            "/rtn/aux/eq/4/q",
            "/rtn/3/mix/05/pan",
            "/bus/6/eq/6/type",
            "/fxsend/3/mix/on",
            "/lr/geq/31.5",
            "/dca/4/fader",
            "/config/mute/1",
        ] {
            assert!(scene_safe(path), "{path}");
        }
        for path in [
            "/headamp/08/phantom",
            "/config/chlink/15-16",
            "/config/buslink/3-4",
            "/routing/aux/04/src",
            "/fx/4/type",
            "/-stat/tape/state",
            "/ch/14/insert/sel",
            "/config/solo/mute",
        ] {
            assert!(
                writable(path) && sensitive(path) && !scene_safe(path),
                "{path}"
            );
        }
        assert!(matches!(
            encode(&set("/lr/mix/fader", json!(0))),
            Ok(OscType::Float(_))
        ));
        assert!(matches!(
            encode(&set("/lr/mix/on", json!(0))),
            Ok(OscType::Int(_))
        ));
    }

    #[test]
    fn hardware_snapshots_allow_only_guarded_nonempty_slot_names() {
        for i in 1..=64 {
            let path = format!("/-snap/{i:02}/name");
            let name = "a".repeat(31);
            assert!(sensitive(&path) && !scene_safe(&path));
            let arg = encode(&set(&path, json!(name))).unwrap();
            assert_eq!(decode(&path, &arg), Some(json!(name)));
            // Unused slots report empty names, but writing one would erase a label.
            assert_eq!(
                decode(&path, &OscType::String(String::new())),
                Some(json!(""))
            );
            for value in [
                json!(""),
                json!("  "),
                json!("line\nbreak"),
                json!("é".repeat(16)),
                json!(2),
            ] {
                assert!(validate(&set(&path, value)).is_err());
            }
        }
        for path in [
            "/-snap/00/name",
            "/-snap/65/name",
            "/-snap/1/name",
            "/-snap/01/scope",
            "/-snap/name",
            "/-snap/index",
            "/-snap/save",
            "/-snap/delete",
            "/-snap/load",
        ] {
            assert!(!writable(path));
        }
    }

    #[test]
    fn rejects_dangerous_addresses_and_out_of_range_values() {
        for path in [
            "/headamp/09/phantom",
            "/ch/1/mix/on",
            "/ch/17/mix/on",
            "/ch/01/mix/02/pan",
            "/ch/01/mix/01/on",
            "/config/chlink/2-3",
            "/bus/01/mix/fader",
            "/routing/aux/05/src",
            "/-prefs/is/key",
            "/-action/initall",
            "/-snap/01/scope",
            "/-snap/load",
            "/-stat/tape/etime",
            "/ch/*/mix/on",
            "/lr/mix/on\0",
            "/xremote",
            "/meters",
        ] {
            assert!(validate(&set(path, json!(1))).is_err(), "{path}");
        }
        for change in [
            set("/ch/01/config/name", json!("abcdefghijklm")),
            set("/ch/01/config/name", json!("n\0ame")),
            set("/ch/01/mix/on", json!(true)),
            set("/bus/1/mix/pan", json!(-0.2)),
            set("/ch/02/eq/1/f", json!(1.01)),
            set("/ch/02/eq/1/type", json!(6)),
            set("/ch/02/dyn/ratio", json!(12)),
            set("/ch/02/grp/mute", json!(16)),
            set("/lr/insert/sel", json!(5)),
            set("/ch/01/mix/07/tap", json!(5)),
            set("/config/mute/2", json!(1.5)),
            set("/fx/4/par/13", json!("0.2")),
        ] {
            assert!(validate(&change).is_err(), "{}", change.path);
        }
        assert!(decode("/-prefs/is/key", &OscType::String(String::new())).is_none());
        assert!(decode("/fx/1/par/16", &OscType::Float(f32::NAN)).is_none());
        assert!(decode("/lr/mix/on", &OscType::Float(1.0)).is_none());
    }
}
