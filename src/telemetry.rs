//! Read-only, bounded meter history. Record OSC arrivals, never browser refreshes.
//! Windows use host monotonic time: 100 ms bins weight occupied intervals equally
//! despite bursts. Keep the highest level per bin, and the final dynamics, RTA
//! and detail readings. Do not interpolate a gap or substitute silence.
use crate::State;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::sync::Arc;
use tokio::time::Instant;

const BIN_MS: u64 = 100;
const GAP_MS: u64 = 1_000;
const RETAIN: u64 = 120_000 / BIN_MS;
const SETTLE_MS: u64 = 500;
const RTA_VALID_MS: u64 = 2_500;
pub(crate) const RTA_PATHS: [&str; 3] = ["/-stat/rta/source", "/-stat/rta/pos", "/-prefs/rta/det"];

#[derive(Clone, Debug)]
struct Frame<const N: usize> {
    bin: u64,
    count: u32,
    values: [f32; N],
}

// Copy on write keeps a consistent snapshot if an API request clones State.
// No analysis work, lock or I/O on the mixer's packet processing path.
#[derive(Clone, Debug, Default)]
struct Bank<const N: usize> {
    frames: Arc<VecDeque<Frame<N>>>,
    last_ms: Option<u64>,
    resume_ms: u64,
}

impl<const N: usize> Bank<N> {
    fn reset(&mut self, resume_ms: u64) {
        *self = Self {
            resume_ms,
            ..Self::default()
        };
    }

    fn observe(&mut self, ms: u64, values: &[f32], peak: bool) -> bool {
        if ms < self.resume_ms {
            return false;
        }
        let Ok(values) = <[f32; N]>::try_from(values) else {
            return false;
        };
        let bin = ms / BIN_MS;
        let frames = Arc::make_mut(&mut self.frames);
        let reset = self
            .last_ms
            .is_some_and(|last| ms.saturating_sub(last) >= GAP_MS);
        if reset {
            frames.clear();
        }
        self.last_ms = Some(ms);
        if let Some(last) = frames.back_mut().filter(|last| last.bin == bin) {
            last.count = last.count.saturating_add(1);
            if peak {
                for (v, sample) in last.values.iter_mut().zip(values) {
                    *v = v.max(sample);
                }
            } else {
                last.values = values;
            }
        } else {
            while frames
                .front()
                .is_some_and(|old| bin.saturating_sub(old.bin) >= RETAIN)
            {
                frames.pop_front();
            }
            frames.push_back(Frame {
                bin,
                count: 1,
                values,
            });
        }
        reset
    }

    fn window(&self, ms: u64, bins: u64, known: bool) -> Window<'_, N> {
        let age = self.last_ms.map(|last| ms.saturating_sub(last));
        let current = ms / BIN_MS;
        let mut frames = Vec::new();
        let mut previous = Vec::new();
        if known && age.is_some_and(|v| v < GAP_MS) {
            for frame in self.frames.iter() {
                let elapsed = current.saturating_sub(frame.bin);
                if elapsed < bins {
                    frames.push(frame);
                } else if elapsed < bins * 2 {
                    previous.push(frame);
                }
            }
        }
        // Require samples near both edges in addition to >= 90% occupancy.
        // Gaps of a second or more have already started a new series.
        let ready = |rows: &[&Frame<N>], end: u64| {
            rows.len() as u64 * 10 >= bins * 9
                && rows
                    .first()
                    .is_some_and(|f| end.saturating_sub(f.bin) >= bins - 2)
                && rows.last().is_some_and(|f| end.saturating_sub(f.bin) < 2)
        };
        let status = if !known {
            "unknown"
        } else if ms < self.resume_ms {
            "collecting"
        } else if age.is_none() {
            "missing"
        } else if age.is_some_and(|v| v >= GAP_MS) {
            "stale"
        } else if ready(&frames, current) {
            "ready"
        } else {
            "collecting"
        };
        let previous_valid = status == "ready" && ready(&previous, current.saturating_sub(bins));
        let meta = json!({
            "status":status, "coverage_pct":pct(frames.len(),bins as usize),
            "frames":frames.iter().map(|f| u64::from(f.count)).sum::<u64>(), "age_ms":age,
        });
        Window {
            frames,
            previous,
            previous_valid,
            ready: status == "ready",
            meta,
        }
    }
}

struct Window<'a, const N: usize> {
    frames: Vec<&'a Frame<N>>,
    previous: Vec<&'a Frame<N>>,
    previous_valid: bool,
    ready: bool,
    meta: Value,
}

#[derive(Clone, Debug)]
pub struct History {
    origin: Instant,
    generation: u64,
    analyzer_ms: [Option<u64>; 3],
    analyzer_switch_ms: u64,
    levels: Bank<40>,
    dynamics: Bank<39>,
    spectrum: Bank<100>,
    detail: Bank<8>,
}

impl Default for History {
    fn default() -> Self {
        Self {
            origin: Instant::now(),
            generation: 0,
            analyzer_ms: [None; 3],
            analyzer_switch_ms: 0,
            levels: Bank::default(),
            dynamics: Bank::default(),
            spectrum: Bank::default(),
            detail: Bank::default(),
        }
    }
}

impl History {
    #[cfg(test)]
    pub fn fill_window(&mut self, levels: [f32; 40], dynamics: [f32; 39], spectrum: [f32; 100]) {
        *self = Self {
            origin: Instant::now() - std::time::Duration::from_secs(16),
            generation: self.generation.wrapping_add(1),
            ..Self::default()
        };
        for ms in (0..=16_000).step_by(100) {
            self.analyzer_ms = [Some(ms); 3];
            self.record(ms, "1", &levels);
            self.record(ms, "6", &dynamics);
            self.record(ms, "4", &spectrum);
        }
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn current(&self, seconds: u32, spectrum: bool) -> bool {
        if !matches!(seconds, 15 | 30 | 60) {
            return false;
        }
        let ms = self.ms();
        let bins = duration(seconds);
        self.levels.window(ms, bins, true).ready
            && if spectrum {
                self.analyzer_confirmed(ms) && self.spectrum.window(ms, bins, true).ready
            } else {
                self.dynamics.window(ms, bins, true).ready
            }
    }

    fn ms(&self) -> u64 {
        self.origin.elapsed().as_millis() as u64
    }

    fn analyzer_confirmed(&self, ms: u64) -> bool {
        self.analyzer_ms
            .iter()
            .all(|v| v.is_some_and(|t| ms.saturating_sub(t) < RTA_VALID_MS))
    }

    // Missing /xremote notifications are possible. Require periodic readback,
    // and never join spectra across a lapse in source attribution.
    pub(crate) fn confirm_analyzer(&mut self, path: &str) {
        if let Some(i) = RTA_PATHS.iter().position(|key| *key == path) {
            let ms = self.ms();
            if self.analyzer_ms[i].is_some_and(|last| ms.saturating_sub(last) >= RTA_VALID_MS) {
                self.lose_analyzer();
            }
            self.analyzer_ms[i] = Some(ms);
        }
    }

    pub(crate) fn lose_analyzer(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.analyzer_ms = [None; 3];
        self.analyzer_switch_ms = self.ms() + SETTLE_MS;
        self.spectrum.reset(self.analyzer_switch_ms);
        self.detail.reset(self.analyzer_switch_ms);
    }

    pub(crate) fn observe(&mut self, id: &str, values: &[f32]) {
        self.record(self.ms(), id, values);
    }

    fn record(&mut self, ms: u64, id: &str, values: &[f32]) {
        let reset = match id {
            "1" => self.levels.observe(ms, values, true),
            "6" => self.dynamics.observe(ms, values, false),
            "4" if self.analyzer_confirmed(ms) => self.spectrum.observe(ms, values, false),
            "0" if self.analyzer_confirmed(ms) => self.detail.observe(ms, values, false),
            _ => false,
        };
        if reset {
            self.generation = self.generation.wrapping_add(1);
        }
    }

    pub(crate) fn detail_requested(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.detail.reset(self.ms() + SETTLE_MS);
    }

    pub(crate) fn invalid(&mut self, id: &str) {
        let resume = self.ms() + SETTLE_MS;
        match id {
            "1" => self.levels.reset(resume),
            "6" => self.dynamics.reset(resume),
            "4" => self.spectrum.reset(resume),
            "0" => self.detail.reset(resume),
            _ => return,
        }
        self.generation = self.generation.wrapping_add(1);
    }

    pub(crate) fn awaiting_analyzer(&self, id: &str) -> bool {
        let ms = self.ms();
        match id {
            "0" => ms < self.detail.resume_ms || !self.analyzer_confirmed(ms),
            "4" => ms < self.analyzer_switch_ms || !self.analyzer_confirmed(ms),
            _ => false,
        }
    }
}

pub(crate) fn selected(state: &State) -> Option<u8> {
    state
        .values
        .get("/-stat/rta/source")?
        .as_u64()
        .filter(|&v| v < 16)
        .map(|v| v as u8 + 1)
}

/// Reset evidence, never apply or revert a mixer setting. An /xremote event
/// describing a changed signal path can also change the meaning of downstream
/// bus/return meters. Avoid joining observations across such edits.
pub(crate) fn changed(state: &mut State, path: &str) {
    let rta = path.starts_with("/-stat/rta/") || path.starts_with("/-prefs/rta/");
    if !rta
        && ((path.starts_with("/-snap/") && path != "/-snap/index")
            || matches!(path, "/-stat/tape/etime" | "/-stat/tape/rtime")
            || path.ends_with("/color"))
    {
        return;
    }
    let history = &mut state.telemetry;
    history.generation = history.generation.wrapping_add(1);
    let resume = history.ms() + SETTLE_MS;
    if !rta {
        history.levels.reset(resume);
        history.dynamics.reset(resume);
    }
    if rta {
        history.analyzer_switch_ms = resume;
        state.meters.remove("4");
    }
    if !rta || path == "/-stat/rta/source" {
        history.detail.reset(resume);
        state.meters.remove("0");
    }
    history.spectrum.reset(resume);
}

fn pct(n: usize, total: usize) -> f32 {
    (1000. * n as f32 / total as f32).round() / 10.
}

// Nearest rank over occupied 100 ms bins, including quiet intervals.
fn percentile(values: impl Iterator<Item = f32>, p: usize) -> Option<f32> {
    let mut sorted: Vec<_> = values.collect();
    if sorted.is_empty() {
        return None;
    }
    let rank = (sorted.len() * p).div_ceil(100) - 1;
    Some(*sorted.select_nth_unstable_by(rank, f32::total_cmp).1)
}

fn peak(frames: &[&Frame<40>], i: usize) -> Option<f32> {
    frames.iter().map(|f| f.values[i]).reduce(f32::max)
}

fn finding(
    code: &str,
    channel: Option<usize>,
    severity: &str,
    evidence: String,
    advice: &str,
    limitation: &str,
) -> Value {
    let confidence = if code == "persistent_peak" {
        "inferred"
    } else {
        "measured"
    };
    json!({ "code":code, "channel":channel, "severity":severity, "evidence":evidence, "confidence":confidence,
        "advice":advice, "limitation":limitation })
}

fn headroom(levels: &Window<40>, findings: &mut Vec<Value>) {
    if !levels.ready {
        return;
    }
    for i in 0..40 {
        if let Some(db) = peak(&levels.frames, i).filter(|v| *v >= -3.) {
            let name = match i {
                0..16 => format!("Input {}", i + 1),
                16..26 => format!("Return meter {}", i - 15),
                26..32 => format!("Bus {}", i - 25),
                32..36 => format!("FX send {}", i - 31),
                36 => "Main L".into(),
                37 => "Main R".into(),
                38 => "Monitor L".into(),
                _ => "Monitor R".into(),
            };
            findings.push(finding("low_headroom", (i<16).then_some(i+1), "warning",
                format!("{name} reached {db:.1} dBFS (within 3 dB of full scale)."),
                "Check upstream levels during the loudest passage before changing gain.",
                "Sampled meters can miss transients. This does not prove analog or digital clipping."));
        }
    }
}

fn input(
    s: &State,
    i: usize,
    levels: &Window<40>,
    dynamics: &Window<39>,
    seconds: u32,
    current: u64,
    findings: &mut Vec<Value>,
) -> Value {
    let channel = i + 1;
    let base = format!("/ch/{channel:02}");
    let name = s
        .values
        .get(&format!("{base}/config/name"))
        .and_then(Value::as_str)
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| format!("Input {channel}"));
    let mut series: Vec<Option<f32>> = vec![None; seconds as usize];
    for frame in &levels.frames {
        let index = seconds as usize - 1 - ((current - frame.bin) / 10) as usize;
        series[index] = Some(frame.values[i].max(series[index].unwrap_or(f32::NEG_INFINITY)));
    }
    let level = levels.ready.then(|| peak(&levels.frames, i)).flatten();
    let previous = levels
        .previous_valid
        .then(|| peak(&levels.previous, i))
        .flatten();
    let typical = levels
        .ready
        .then(|| percentile(levels.frames.iter().map(|f| f.values[i]), 50))
        .flatten();
    let valid_reduction = |j| dynamics.ready && dynamics.frames.iter().all(|f| f.values[j] <= 0.);
    let reduction = if valid_reduction(i + 16) {
        percentile(dynamics.frames.iter().map(|f| -f.values[i + 16]), 95)
    } else {
        None
    };
    let median_reduction =
        reduction.and_then(|_| percentile(dynamics.frames.iter().map(|f| -f.values[i + 16]), 50));
    let gate = valid_reduction(i).then(|| {
        pct(
            dynamics
                .frames
                .iter()
                .filter(|f| f.values[i] <= -1.)
                .count(),
            dynamics.frames.len(),
        )
    });

    if let Some(db) = level {
        if db > -90. && db < -36. {
            findings.push(finding(
                "low_signal",
                Some(channel),
                "info",
                format!("Input {channel} peaked at {db:.1} dBFS, below −36 dBFS."),
                "Confirm this input is in use and repeat with a representative loud passage.",
                "Quiet playing or an unused channel can give the same reading.",
            ));
        }
        if let Some(old) = previous.filter(|old| (old - db).abs() >= 10. && old.max(db) > -90.) {
            findings.push(finding("peak_change", Some(channel), "info",
                format!("Input {channel} peak changed from {old:.1} to {db:.1} dBFS across adjacent windows."),
                "Compare the same passage before investigating the level change.",
                "The performance itself can differ between windows."));
        }
        if i.is_multiple_of(2)
            && s.values
                .get(&format!("/config/chlink/{channel}-{}", channel + 1))
                == Some(&json!(1))
            && let Some(right) = peak(&levels.frames, i + 1)
            && db.max(right) > -90.
            && (db - right).abs() >= 6.
        {
            findings.push(finding("stereo_gap", Some(channel), "info",
                format!("Linked inputs {channel}–{} peaked at {db:.1} and {right:.1} dBFS (≥6 dB apart).",channel+1),
                "Check both sides with identical material before adjusting the pair.",
                "Peaks may occur at different times. Intentional stereo differences are common."));
        }
        let enabled = |field: &str| {
            s.values
                .get(&format!("{base}/{field}"))
                .and_then(Value::as_i64)
        };
        if db > -36.
            && enabled("dyn/on") == Some(1)
            && enabled("dyn/mode") == Some(0)
            && let Some(gr) = reduction.filter(|v| *v >= 8.)
        {
            findings.push(finding("compression",Some(channel),"info",
                format!("Input {channel} compressor reduction reached {gr:.1} dB at the 95th percentile."),
                "Listen for loss of articulation and check the detector and threshold.",
                "Heavy compression can be intentional. Meter samples cannot establish correct timing."));
        }
        if db > -36.
            && enabled("gate/on") == Some(1)
            && enabled("gate/mode") == Some(0)
            && let Some(percent) = gate.filter(|v| *v >= 90.)
        {
            findings.push(finding("gate_activity",Some(channel),"info",
                format!("Input {channel} gate reduced by at least 1 dB in {percent:.1}% of sampled intervals."),
                "Listen for lost attacks or tails before adjusting the gate.",
                "Pauses and an external key may explain frequent attenuation."));
        }
    }
    let input_source =
        if s.connected && s.values.get(&format!("{base}/preamp/rtnsw")) == Some(&json!(0)) {
            s.values
                .get(&format!("{base}/config/insrc"))
                .and_then(Value::as_u64)
                .filter(|n| *n < 16)
        } else {
            None
        };
    json!({"channel":channel,"name":name,"input_source":input_source,"peak_dbfs":level,"typical_dbfs":typical,
        "previous_peak_dbfs":previous, "series_dbfs":series,"reduction_db":reduction,"median_reduction_db":median_reduction,"gate_pct":gate})
}

/// RTA bins have no source tags. Only accept spectral evidence if the shared
/// source, position and detector have all been observed in this session.
pub(crate) fn analyzer_known(s: &State) -> bool {
    RTA_PATHS.iter().all(|path| s.values.contains_key(*path))
}

fn spectrum(s: &State, window: &Window<100>, known: bool, findings: &mut Vec<Value>) -> Value {
    if !known {
        return json!({"source":null,"post_eq":null,"detector":null,"bins_db":[],"peaks":[]});
    }
    let source = s.values.get("/-stat/rta/source").and_then(Value::as_u64);
    let post = s
        .values
        .get("/-stat/rta/pos")
        .and_then(Value::as_u64)
        .map(|p| p == 1);
    let detector = s
        .values
        .get("/-prefs/rta/det")
        .and_then(Value::as_u64)
        .map(|v| if v == 1 { "RMS" } else { "Peak" });
    let mut peaks = Vec::new();
    let mut bins = Vec::new();
    if window.ready {
        for bin in 0..100 {
            let readings = window.frames.iter().map(|f| f.values[bin]);
            bins.push(percentile(readings, 50));
            if !(3..97).contains(&bin) {
                continue;
            }
            // A local maximum above −60 dBFS, at least 6 dB above BOTH
            // flanks three bins away, in >= 80% of all occupied intervals.
            let prominent: Vec<_> = window
                .frames
                .iter()
                .filter_map(|f| {
                    let x = &f.values;
                    let gain = x[bin] - x[bin - 3].max(x[bin + 3]);
                    (x[bin] > -60. && x[bin] > x[bin - 1] && x[bin] >= x[bin + 1] && gain >= 6.)
                        .then_some(gain)
                })
                .collect();
            if prominent.len() * 5 >= window.frames.len() * 4 {
                let persistence = pct(prominent.len(), window.frames.len());
                let hz = (20. * 1000_f32.powf((bin as f32 + 0.5) / 100.)).round();
                peaks.push(json!({"bin":bin,"hz":hz,"persistence_pct":persistence,
                    "prominence_db":percentile(prominent.into_iter(),50)}));
            }
        }
        if let Some(first) = peaks.first() {
            findings.push(finding("persistent_peak",selected(s).map(usize::from),"info",
                format!("Band {} (roughly {} Hz) stood out in {}% of sampled intervals.",
                    first["bin"].as_u64().unwrap_or_default()+1,first["hz"],first["persistence_pct"]),
                "Repeat with different notes or phrases. Check whether the peak moves before considering EQ.",
                "Sustained notes and analyzer decay can resemble resonances. This is not a feedback diagnosis."));
        }
    }
    json!({"source":source,"post_eq":post,"detector":detector,"bins_db":bins,"peaks":peaks})
}

fn routes(s: &State, findings: &mut Vec<Value>) {
    for (path, value, evidence) in [
        ("/lr/mix/on", 0, "Main LR is muted."),
        ("/config/solo/mute", 1, "Headphone monitoring is muted."),
        (
            "/-stat/solo",
            1,
            "Solo is active. Headphones may differ from LR.",
        ),
    ] {
        if s.values.get(path).and_then(Value::as_i64) == Some(value) {
            findings.push(finding(
                "monitoring",
                None,
                "info",
                evidence.into(),
                "Verify the intended monitor path before evaluating levels.",
                "A mute or solo can be intentional. This describes the current setting only.",
            ));
        }
    }
    if let Some(profile) = &s.profile {
        for n in 1..=4 {
            if profile
                .loops
                .iter()
                .any(|(_, bus)| *bus == format!("/bus/{n}"))
                && let Some(src) = s
                    .values
                    .get(&format!("/routing/aux/{n:02}/src"))
                    .and_then(Value::as_u64)
                && src != 25 + n
            {
                findings.push(finding(
                    "patch_mismatch",
                    None,
                    "warning",
                    format!("Guarded AUX {n} reports source {src} instead of bus {n}."),
                    "Check the external return wiring and physical patch before using this output.",
                    "The mixer cannot identify the connected cables.",
                ));
            }
        }
    }
}

fn duration(seconds: u32) -> u64 {
    u64::from(seconds) * 1000 / BIN_MS
}

pub fn report(s: &State, seconds: u32) -> Value {
    report_at(s, seconds, s.telemetry.ms())
}

fn report_at(s: &State, seconds: u32, ms: u64) -> Value {
    let seconds = match seconds {
        30 | 60 => seconds,
        _ => 15,
    };
    let h = &s.telemetry;
    let bins = duration(seconds);
    let levels = h.levels.window(ms, bins, s.connected);
    let dynamics = h.dynamics.window(ms, bins, s.connected);
    let known = s.connected && analyzer_known(s) && h.analyzer_confirmed(ms);
    let rta = h.spectrum.window(ms, bins, known);
    let channel = known.then(|| selected(s)).flatten();
    let detail = h.detail.window(ms, bins, known && channel.is_some());
    let mut findings = Vec::new();
    headroom(&levels, &mut findings);
    let inputs: Vec<_> = (0..16)
        .map(|i| {
            input(
                s,
                i,
                &levels,
                &dynamics,
                seconds,
                ms / BIN_MS,
                &mut findings,
            )
        })
        .collect();
    let spectrum = spectrum(s, &rta, known, &mut findings);
    if s.connected {
        routes(s, &mut findings);
    }
    json!({
        "model":s.model,"seconds":seconds,"connected":s.connected,"epoch":s.epoch,"demo":s.demo,"generation":h.generation(),
        "banks":{"levels":levels.meta,"dynamics":dynamics.meta,"spectrum":rta.meta,"detail":detail.meta},
        "inputs":inputs,"spectrum":spectrum,
        "detail":{"channel":channel,"meters_db":detail.frames.last().map(|f|f.values),"verified":false},
        "findings":findings,
        "limitations":[
            "Meters can miss short peaks. No audio, true peaks, phase, loudness or musical intent were measured.",
            "Measured findings describe reported settings and meter statistics. Inferred findings depend on attribution to the shared analyzer. All suggestions require operator judgment.",
            "A usable window requires at least 90% of 100 ms bins, samples near both edges and no detected one-second gap. Transport loss within a bin may be invisible.",
            "RTA and detail replies have no source ID. Selection is inferred. Frequencies assume a logarithmic 20 Hz–20 kHz scale. Confirm by listening.",
            "Changes can come from other controllers. Recheck current settings before acting."
        ]
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Profile;

    fn mixer() -> State {
        let mut s = State {
            connected: true,
            ..Default::default()
        };
        for path in RTA_PATHS {
            s.values.insert(path.into(), json!(0));
        }
        s
    }

    fn has(data: &Value, code: &str) -> bool {
        data["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["code"] == code)
    }

    #[test]
    fn bounded_windows_distinguish_peak_from_typical_and_compare() {
        let mut s = mixer();
        for n in 0..=1200 {
            let at = n * BIN_MS;
            let db = if n <= 600 { -25. } else { -18. };
            s.telemetry.record(at, "1", &[db; 40]);
        }
        let mut transient = [-20.; 40];
        transient[0] = -2.;
        transient[26] = -1.;
        transient[37] = -0.5;
        s.telemetry.record(120_001, "1", &transient);
        s.telemetry.record(120_020, "1", &[-30.; 40]);
        assert_eq!(s.telemetry.levels.frames.len(), 1200);
        let data = report_at(&s, 60, 120_025);
        assert_eq!(data["banks"]["levels"]["frames"], 602);
        assert_eq!(data["banks"]["levels"]["age_ms"], 5);
        let row = &data["inputs"][0];
        assert_eq!(row["peak_dbfs"], -2.);
        assert_eq!(row["typical_dbfs"], -18.);
        assert_eq!(row["previous_peak_dbfs"], -25.);
        assert_eq!(row["series_dbfs"][0], -18.);
        assert_eq!(row["series_dbfs"][59], -2.);
        assert_eq!(row["reduction_db"], Value::Null);
        assert!(has(&data, "peak_change"));
        let findings = data["findings"].as_array().unwrap();
        assert_eq!(
            findings
                .iter()
                .filter(|v| v["code"] == "low_headroom")
                .count(),
            3
        );
        assert!(
            findings
                .iter()
                .any(|v| v["evidence"].as_str().unwrap().contains("Main R"))
        );
    }

    #[test]
    fn bursts_do_not_fake_coverage_and_gaps_are_not_silence() {
        let mut s = mixer();
        for n in (0..150).step_by(2) {
            for i in 0..10 {
                s.telemetry.record(n * 100 + i, "1", &[-1.; 40]);
            }
        }
        let sparse = report_at(&s, 15, 14_990);
        assert_eq!(sparse["banks"]["levels"]["coverage_pct"], 50.);
        assert_eq!(sparse["banks"]["levels"]["frames"], 750);
        assert_eq!(sparse["banks"]["levels"]["status"], "collecting");
        assert!(sparse["inputs"][0]["peak_dbfs"].is_null());
        assert_eq!(sparse["findings"], json!([]));
        let stale = report_at(&s, 15, 15_810);
        assert_eq!(stale["banks"]["levels"]["status"], "stale");
        assert!(
            stale["inputs"][0]["series_dbfs"]
                .as_array()
                .unwrap()
                .iter()
                .all(Value::is_null)
        );
        let id = s.telemetry.generation();
        s.telemetry.record(15_811, "1", &[-1.; 40]);
        assert_ne!(s.telemetry.generation(), id);
        let restart = report_at(&s, 15, 15_820);
        assert_eq!(restart["banks"]["levels"]["frames"], 1);
        assert!(restart["inputs"][0]["series_dbfs"][13].is_null());
        assert_eq!(restart["inputs"][0]["series_dbfs"][14], -1.);
        assert!(!has(&restart, "low_headroom"));
    }

    #[test]
    fn dynamics_require_matching_processor_mode_and_fresh_banks() {
        let mut s = mixer();
        let mut levels = [-12.; 40];
        levels[1] = -21.;
        levels[2] = -37.;
        let mut dynamics = [0.; 39];
        dynamics[0] = -4.;
        dynamics[16] = -12.;
        dynamics[17] = 10.; // Unknown reduction convention. Do not silently flip sign.
        s.telemetry.fill_window(levels, dynamics, [-80.; 100]);
        let unknown = report_at(&s, 15, 16_000);
        assert!(!has(&unknown, "compression"));
        assert!(!has(&unknown, "gate_activity"));
        assert!(!has(&unknown, "stereo_gap"));
        assert!(has(&unknown, "low_signal"));
        for proc in ["gate", "dyn"] {
            s.values.insert(format!("/ch/01/{proc}/on"), json!(1));
            s.values.insert(format!("/ch/01/{proc}/mode"), json!(0));
        }
        s.values.insert("/config/chlink/1-2".into(), json!(1));
        let ready = report_at(&s, 15, 16_000);
        assert!(s.telemetry.current(15, false));
        assert_eq!(ready["inputs"][0]["reduction_db"], 12.);
        assert!(ready["inputs"][1]["reduction_db"].is_null());
        assert_eq!(ready["inputs"][0]["gate_pct"], 100.);
        assert!(has(&ready, "compression"));
        assert!(has(&ready, "gate_activity"));
        assert!(has(&ready, "stereo_gap"));
        s.telemetry.record(16_500, "1", &levels);
        s.telemetry.record(17_000, "1", &levels);
        let missing = report_at(&s, 15, 17_000);
        assert!(missing["inputs"][0]["reduction_db"].is_null());
        assert!(!has(&missing, "compression"));
        assert_eq!(missing["banks"]["levels"]["status"], "ready");
        assert_eq!(missing["banks"]["dynamics"]["status"], "stale");
    }

    #[test]
    fn rta_requires_stable_attribution_and_persistence() {
        let mut s = mixer();
        let mut bins = [-80.; 100];
        bins[30] = -28.;
        bins[50] = -25.;
        bins[60] = -68.;
        for n in 0..=150 {
            bins[50] = if n < 110 { -25. } else { -80. };
            s.telemetry.analyzer_ms = [Some(n * 100); 3];
            s.telemetry.record(n * 100, "4", &bins);
        }
        let report = report_at(&s, 15, 15_000);
        assert!(has(&report, "persistent_peak"));
        assert_eq!(report["spectrum"]["peaks"].as_array().unwrap().len(), 1);
        assert_eq!(report["spectrum"]["peaks"][0]["bin"], 30);
        assert_eq!(report["spectrum"]["peaks"][0]["persistence_pct"], 100.);
        assert_eq!(report["spectrum"]["bins_db"][30], -28.);
        s.telemetry.analyzer_ms[0] = Some(12_500);
        let stale = report_at(&s, 15, 15_000);
        assert_eq!(stale["banks"]["spectrum"]["status"], "unknown");
        assert!(stale["spectrum"]["bins_db"].as_array().unwrap().is_empty());
        assert!(!has(&stale, "persistent_peak"));
    }

    #[test]
    fn edits_and_malformed_packets_invalidate_evidence_with_cow_snapshots() {
        for path in RTA_PATHS.into_iter().chain(["/-prefs/rta/decay"]) {
            let mut s = mixer();
            s.telemetry.fill_window([-15.; 40], [-2.; 39], [-50.; 100]);
            s.meters.insert("4".into(), vec![-50.; 100]);
            let old = s.clone();
            assert!(s.telemetry.current(15, true));
            changed(&mut s, path);
            assert!(s.telemetry.awaiting_analyzer("4"));
            assert!(!s.meters.contains_key("4"));
            assert!(!s.telemetry.current(15, true));
            assert!(s.telemetry.current(15, false));
            assert!(old.telemetry.current(15, true));
            assert_ne!(old.telemetry.generation(), s.telemetry.generation());
            s.telemetry.invalid("6");
            assert!(!s.telemetry.current(15, false));
            assert!(old.telemetry.current(15, false));
            changed(&mut s, "/headamp/01/gain");
            assert!(s.telemetry.levels.frames.is_empty());
        }
    }

    #[test]
    fn routing_uses_known_live_settings_only() {
        let mut s = mixer();
        s.profile = Some(Profile {
            loops: vec![("/ch/10".into(), "/bus/2".into())],
            ..Default::default()
        });
        assert_eq!(report(&s, 15)["findings"], json!([]));
        s.values.insert("/routing/aux/02/src".into(), json!(26));
        s.values.insert("/lr/mix/on".into(), json!(0));
        let data = report(&s, 15);
        assert!(has(&data, "patch_mismatch"));
        assert!(has(&data, "monitoring"));
        s.connected = false;
        assert_eq!(report(&s, 15)["findings"], json!([]));
    }
}
