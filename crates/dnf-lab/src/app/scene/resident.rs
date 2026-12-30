//! A companion that exists before the input and keeps its identity across
//! animation changes. The position and the active cel may change separately.
use super::*;
use serde_json::Value;

pub(super) struct Resident {
    pub pose: Pose,
    pub path: &'static str,
    pub frame: Option<u32>,
    pub elapsed: f64,
    pub separate: Option<&'static str>,
}

// The room clock can be reached either by adding a relative duration to
// the cast start or by seeking to an absolute microsecond. Accept the same
// boundary in both representations (e.g. 50.0 + 17.823 vs. 67.823).
pub(super) fn deadline(start: f64, offset: f64) -> f64 {
    let us = (offset * 1000.).round();
    (start + us / 1000.).min((start * 1000. + us) / 1000.)
}

pub(super) fn latest(rows: &[Value], start: f64, offset: f64, now: f64) -> Option<(&Value, f64)> {
    let time = |ms: f64| deadline(start, offset + ms);
    let i = rows.partition_point(|r| r[0].as_f64().is_some_and(|t| time(t) <= now));
    let row = rows.get(i.checked_sub(1)?)?;
    Some((row, time(row[0].as_f64()?)))
}

impl<'a> StageView<'a> {
    pub(super) fn resident_layer(&mut self, layer: Resident) {
        let Some(motion) = self.scripts.motion(layer.path) else {
            self.warning
                .get_or_insert_with(|| format!("缺少常驻动作 {}", layer.path));
            return;
        };
        let Some(frame) = layer.frame else {
            self.ground_layer(motion, layer.pose, layer.elapsed, 1.);
            return;
        };
        let Some(clock) = self.animations.clock(motion, 1.) else {
            self.warning
                .get_or_insert_with(|| format!("{} 无有效帧时长", motion.id));
            return;
        };
        let Some(cel) = clock.frames.get(frame as usize) else {
            self.warning
                .get_or_insert_with(|| format!("缺少常驻动作帧 {} #{frame}", motion.id));
            return;
        };
        // Preserve the authored child clocks within the observed parent cel.
        // WaveStart children, for example, change at 20 ms inside cel 0.
        self.layers(
            motion,
            Sample {
                clock: &clock,
                ms: (cel.start_ms + layer.elapsed).min(cel.end_ms.next_down()),
                frame,
                rate: 1.,
                p: layer.pose,
                scale: 1.,
                separate: layer.separate,
                rx: None,
            },
            0,
        );
    }
}
