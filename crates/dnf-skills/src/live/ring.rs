//! A targeted summon with no actor action. The primary's effect, each
//! preparation and each landed summon have different owners and lifetimes.
use dnf_catalog::{SkillCatalog, SkillKey, SkillKind, SkillRecord};
use dnf_sim::{
    Pose,
    rule::{Command, Effect, Request, Signal, Spawn, When},
    world::{Track, World},
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeSet;

#[cfg(test)]
mod tests;

const ROOT: &str = "character/mage/effect/animation/ringofdomination/start/rodstarta_p";
const CIRCLE: &str = "common/commoneffect/animation/summoncircle";
const PREPARATION: u32 = 48024;

pub(super) fn needs_update(t: &Track) -> bool {
    t.object == Some(PREPARATION) && t.value("ringStart") > 0.
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Ring {
    notify_seq: u64,
    pos: [f64; 3],
    reverse: bool,
    effect: Draw,
    circles: Vec<Circle>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Draw {
    motion: String,
    at: f64,
    ms: f64,
    rate: f64,
    depth: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Circle {
    source: u32,
    level: u32,
    notify_seq: u64,
    id: u32,
    unit: u64,
    born_at: f64,
    at: f64,
    ms: f64,
    motion: String,
    rate: f64,
    frame: usize,
    layers: Vec<Draw>,
    summon: Landing,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Landing {
    template: u32,
    unit: u64,
    registration: u64,
    at: f64,
    placed_at: f64,
    pos: [f64; 3],
    reverse: bool,
}

#[derive(Deserialize)]
struct Receipt {
    anchor_seq: u64,
    check_seq: u64,
    notify_seq: u64,
    marker_seq: u64,
    visual_seq: u64,
    release_seq: u64,
    end_seq: u64,
    cutoff_ms: f64,
    registrations: [u64; 15],
}

// Internal skill, MOB, preparation animation family, initial height.
// Notification order is distinct from the order of the landings.
const SOURCES: [(u32, u32, &str, f64); 15] = [
    (311, 917, "", 0.),
    (47, 904, "", 0.),
    (46, 902, "", 0.),
    (79, 60023, "firehigher", 0.),
    (78, 60020, "waterhigher", 40.),
    (77, 60022, "lighthigher", 40.),
    (76, 60021, "darkhigher", 0.),
    (45, 109012315, "", 0.),
    (44, 901, "", 0.),
    (80, 60030, "", 0.),
    (23, 60008, "dark", 0.),
    (24, 60009, "light", 40.),
    (21, 60007, "fire", 0.),
    (22, 60006, "water", 40.),
    (25, 900, "", 0.),
];

impl Ring {
    pub(super) fn includes(&self, linked: &SkillRecord) -> bool {
        let proof = &linked.manifest["live_linked"];
        proof["kind"] == "summon"
            && self.circles.iter().any(|c| {
                c.source == linked.skill && c.level == linked.level && proof["seq"] == c.notify_seq
            })
    }

    pub(super) fn valid(&self, s: &SkillRecord, catalog: &SkillCatalog) -> bool {
        let obs = &s.manifest["observation"]["ring"];
        let Ok(r) = Receipt::deserialize(obs) else {
            return false;
        };
        let sequence = [
            r.anchor_seq,
            r.check_seq,
            r.notify_seq,
            r.marker_seq,
            r.visual_seq,
        ]
        .into_iter()
        .chain(self.circles.iter().map(|c| c.notify_seq))
        .chain([r.release_seq, r.end_seq]);
        if s.key() != SkillKey::new(3, 2, 310)
            || s.learned_level() != Some(1)
            || s.action != Some(113)
            || obs.get("body_action") != Some(&Value::Null)
            || self.notify_seq != r.notify_seq
            || r.anchor_seq == 0
            || !sequence.is_sorted_by(|a, b| a < b)
            || self.circles.len() != SOURCES.len()
            || self.reverse
            || self.pos[0] <= 0.
            || self.pos[2] != 0.
            || !self.effect.matches(&format!("{ROOT}01.ani"), 1)
            || self.effect.at + self.effect.ms >= r.cutoff_ms
        {
            return false;
        }
        let mut units = BTreeSet::new();
        let mut registrations = BTreeSet::new();
        let mut previous = self.effect.at;
        for (i, c) in self.circles.iter().enumerate() {
            let m = &c.summon;
            let (source, template, family, z) = SOURCES[i];
            let Some(entry) = catalog.find(s.key().profession().skill(source)) else {
                return false;
            };
            let end = c.at + c.ms;
            if c.source != source
                || c.level == 0
                || entry.kind != SkillKind::Active
                || entry.is_legacy()
                || entry.key() != s.key().profession().skill(source)
                || entry.learned_level() != Some(c.level)
                || entry.manifest["route"] != "no-cast-route"
                || c.id != PREPARATION
                || m.template != template
                || c.unit == 0
                || m.unit == 0
                || !units.insert(c.unit)
                || !units.insert(m.unit)
                || m.registration != r.registrations[i]
                || m.registration <= c.notify_seq
                || m.registration >= r.end_seq
                || !registrations.insert(m.registration)
                || m.reverse != self.reverse
                || m.pos != [self.pos[0], self.pos[1], z]
                || !(previous < c.born_at
                    && c.born_at <= c.at
                    && c.at < m.at
                    && m.at <= m.placed_at
                    && m.placed_at < end
                    && end < r.cutoff_ms)
                || !c.valid_media(family)
            {
                return false;
            }
            previous = c.at;
        }
        true
    }

    pub(super) fn commands(&self, w: &World, r: Request) -> Result<Vec<Command>, &'static str> {
        if w.targets().is_empty() {
            return Err("missingTarget");
        }
        if w.actor().passives.get(&310) != Some(&r.level)
            || self
                .circles
                .iter()
                .any(|c| w.actor().passives.get(&c.source) != Some(&c.level))
        {
            return Err("preset");
        }
        let pose = w.actor().pose;
        let center = offset(pose, self.pos, self.reverse);
        let mut actions = Vec::new();
        for i in 2..=4 {
            preflight(w, r.key, &format!("{ROOT}0{i}.ani"), 0)?;
        }
        self.effect.schedule(w, r.key, center, &mut actions)?;
        for c in &self.circles {
            preflight(w, r.key, &c.motion, c.frame)?;
            let mut prep = Spawn::new(c.id, "")
                .path(&c.motion)
                .from(center)
                .rate(c.rate / 100.)
                .life(c.ms)
                // Ask for one rule update at the first played frame. The
                // object timer must include the fraction of a step between
                // the actual playback request and the simulated registration.
                .on(
                    When::Frame(c.frame as i32),
                    Command::Local("ringStart", w.now() + c.at),
                );
            prep.stage.start_frame = c.frame;
            actions.push((c.born_at, Command::from(prep)));
            for layer in &c.layers {
                layer.schedule(w, r.key, center, &mut actions)?;
            }
            // Registration precedes the first usable position. Never draw
            // a placeholder MOB at an uninitialized coordinate. No death
            // or attack was proved for these units in the observed window.
            let m = &c.summon;
            let mut unit = Spawn::new(m.template, "")
                .from(offset(pose, m.pos, m.reverse))
                .hide()
                .life(f64::INFINITY);
            unit.stage.summon = true;
            actions.push((m.placed_at, Command::from(unit)));
        }
        actions.sort_by(|a, b| a.0.total_cmp(&b.0));
        Ok(actions
            .into_iter()
            .map(|(at, op)| Command::Schedule(w.now() + at, vec![op]))
            .collect())
    }

    pub(super) fn event(&self, w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
        if t.object != Some(PREPARATION) {
            return;
        }
        if signal == Signal::Update && needs_update(t) {
            out.push(Command::ClockAt((w.now() - t.value("ringStart")).max(0.)));
            out.push(Command::Local("ringStart", 0.));
            return;
        }
        if signal != Signal::Clock || t.frame >= 0 {
            return;
        }
        let start = t.stage.start_frame;
        let elapsed = w.now() - t.start;
        if start > 0 {
            // Seek visits the observed initial frame itself. The object
            // update then advances it by one step on this same tick.
            out.push(Command::Seek(start));
            out.push(Command::ClockAt(
                t.frame_start(start) + (elapsed - w.dt()).max(0.),
            ));
        } else {
            out.push(Command::ClockAt(elapsed));
        }
    }
}

fn offset(mut pose: Pose, pos: [f64; 3], reverse: bool) -> Pose {
    pose.x += pos[0] * f64::from(pose.dir);
    pose.y += pos[1];
    pose.z += pos[2];
    if reverse {
        pose.dir = -pose.dir;
    }
    pose
}

fn preflight(w: &World, key: SkillKey, path: &str, frame: usize) -> Result<(), &'static str> {
    let motion = w.library().motion(key, path, 1.).ok_or("missingMotion")?;
    let clock = &motion.clock;
    // The four basic spirits start with a zero-duration blank. A truncated
    // script or a replacement clock is not evidence for this landing.
    let (count, delay) = match path.strip_prefix(ROOT) {
        Some("01.ani") => (21, 60.),
        Some("02.ani") => (14, 60.),
        Some("03.ani" | "04.ani") => (8, 60.),
        _ if path.starts_with(CIRCLE) => (20, 80.),
        _ if path.contains("higherspirit/") => (2, 500.),
        _ if path.contains("darkspirit/") => (8, 100.),
        _ if path.contains("firespirit/") => (11, 100.),
        _ => (9, 100.),
    };
    if clock.path != path
        || clock.frames.len() != count + frame
        || clock.duration_ms != delay * count as f64
        || clock.frames.iter().enumerate().any(|(i, f)| {
            f.start_ms != i.saturating_sub(frame) as f64 * delay
                || f.end_ms != (i + 1).saturating_sub(frame) as f64 * delay
        })
    {
        return Err("missingFrame");
    }
    if !w.library().has_image(key, path) {
        return Err("missingImage");
    }
    Ok(())
}

impl Draw {
    fn matches(&self, path: &str, depth: i32) -> bool {
        self.motion == path
            && self.depth == depth
            && self.at > 0.
            && self.ms > 0.
            && self.rate == 100.
    }

    fn schedule(
        &self,
        w: &World,
        key: SkillKey,
        pose: Pose,
        actions: &mut Vec<(f64, Command)>,
    ) -> Result<(), &'static str> {
        preflight(w, key, &self.motion, 0)?;
        let mut fx = Effect::new(&self.motion)
            .rate(self.rate / 100.)
            .depth(self.depth);
        fx.life = Some(self.ms);
        // Each layer has a cast-scoped group. A late registration must
        // not postpone its release until the next update after the deadline.
        let group = Some(actions.len() as u32 + 1);
        fx.group = group;
        actions.push((self.at, Command::EffectAt(pose, fx)));
        actions.push((self.at + self.ms, Command::ClearLayers(group)));
        Ok(())
    }
}

impl Circle {
    fn valid_media(&self, family: &str) -> bool {
        if self.rate != 100. || self.frame != usize::from(matches!(self.source, 21..=24)) {
            return false;
        }
        if !family.is_empty() {
            return self.layers.is_empty()
                && self.motion
                    == format!("monster/spirit/mage{family}spirit/animation/summon.ani");
        }
        let [back, front] = self.layers.as_slice() else {
            return false;
        };
        self.motion == format!("{CIRCLE}.ani")
            && back.matches(&format!("{CIRCLE}back.ani"), -100)
            && front.matches(&format!("{CIRCLE}front.ani"), 100)
            && self
                .layers
                .iter()
                .all(|l| l.at >= self.born_at && (l.at + l.ms - self.at - self.ms).abs() < 1e-6)
    }
}
