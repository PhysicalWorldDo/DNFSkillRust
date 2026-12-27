//! Fire Breath commands the existing unit of skill 131. The separate
//! resolution source in the capture has no associated collision or birth.
use dnf_catalog::{SkillCatalog, SkillKey, SkillKind, SkillRecord};
use dnf_sim::{
    rule::{Command, Request},
    world::{BAG_HULL, World},
};
use serde::Deserialize;

#[cfg(test)]
mod tests;

pub(super) const KEY: SkillKey = SkillKey::new(12, 4, 129);
const OWNER: SkillKey = SkillKey::new(12, 4, 131);
const STAY: &str = "passiveobject/character/knight/animation/summonastr/summonastr_astrac_stay.ani";
const BREATH: &str =
    "passiveobject/character/knight/animation/dragonbreath/dragonbreath_astrac.ani";
const EFF1: &str = "passiveobject/character/knight/animation/dragonbreath/dragonbreath_eff01.ani";
const EFF2: &str = "passiveobject/character/knight/animation/dragonbreath/dragonbreath_eff02.ani";
const HOME: [i32; 3] = [-55, 1, 71];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Dragon {
    owner: u32,
    level: u32,
    object: u32,
    unit: u64,
    token: u64,
    notify_seq: u64,
    enter_seq: u64,
    breath_seq: u64,
    restore_seq: u64,
    end_seq: u64,
    enter: f64,
    breath: f64,
    restore: f64,
    end: f64,
    pos: [i32; 3],
    direction: i32,
    empty: bool,
    body: [Phase; 3],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Phase {
    state: u32,
    motion: String,
    at: f64,
    ms: f64,
    rate: f64,
    frames: Vec<(f64, u32)>,
    positions: Vec<(f64, i32, i32, i32)>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    idle_seq: u64,
    queued_seq: u64,
    query_seq: u64,
    check_seq: u64,
    input_seq: u64,
    owner_seq: u64,
    notify_seq: u64,
    owner_key_seq: u64,
    enter_seq: u64,
    breath_seq: u64,
    key_seq: u64,
    descriptor_seq: u64,
    restore_seq: u64,
    end_seq: u64,
    cutoff_seq: u64,
    unit: u64,
    token: u64,
    origin: u32,
}

impl Dragon {
    pub(super) fn valid(&self, s: &SkillRecord, catalog: &SkillCatalog, empty: bool) -> bool {
        let Some(owner) = catalog.find(OWNER) else {
            return false;
        };
        let obs = &s.manifest["observation"];
        let obs = if empty { &obs["empty"] } else { obs };
        let Ok(r) = Receipt::deserialize(&obs["dragon"]) else {
            return false;
        };
        let chain = [
            r.idle_seq,
            r.queued_seq,
            r.query_seq,
            r.check_seq,
            r.input_seq,
            r.owner_seq,
            r.notify_seq,
            r.owner_key_seq,
            r.enter_seq,
            r.breath_seq,
            r.key_seq,
            r.descriptor_seq,
            r.restore_seq,
            r.end_seq,
            r.cutoff_seq,
        ];
        s.key() == KEY
            && s.action == Some(124)
            && s.level == 52
            && s.learned_level() == Some(52)
            && s.manifest["route"] == "controller"
            && s.manifest["live"].is_object()
            && s.controls().selected == 0
            && s.controls().tags.len() == 1
            && owner.kind == SkillKind::Active
            && owner.action == Some(122)
            && owner.level == 20
            && owner.learned_level() == Some(20)
            && (self.owner, self.level, self.object) == (131, 20, 26360)
            && self.pos == HOME
            && self.direction == 1
            && self.empty == empty
            && obs["op"] == "cast"
            && r.origin == 120131
            && r.unit != 0
            && r.token != 0
            && (r.unit, r.token) == (self.unit, self.token)
            && chain[0] > 0
            && chain.is_sorted_by(|a, b| a < b)
            && r.notify_seq == self.notify_seq
            && r.enter_seq == self.enter_seq
            && r.breath_seq == self.breath_seq
            && r.restore_seq == self.restore_seq
            && r.end_seq == self.end_seq
            && (5.0..=10.0).contains(&self.enter)
            && (85.0..=94.0).contains(&self.breath)
            && (730.0..=742.0).contains(&self.restore)
            && (2010.0..=2030.0).contains(&self.end)
            && self.body[0].valid(4, STAY, self.enter, self.breath, 2)
            && self.body[1].valid(7, BREATH, self.breath, self.restore, 10)
            && self.body[2].valid(3, STAY, self.restore, self.end, 16)
            && self.valid_positions()
    }

    fn valid_positions(&self) -> bool {
        let [approach, breath, back] = self.body.each_ref().map(|p| p.positions.as_slice());
        let &[(0., x, 1, z)] = breath else {
            return false;
        };
        // Three independent captures. A room switch cannot splice an approach
        // and a return from different positions or insert a moving breath.
        if !matches!(
            (self.empty, x, z, approach.len(), back.len()),
            (false, 15, 50, 19, 63) | (false, 18, 47, 20, 65) | (true, 16, 50, 20, 63)
        ) {
            return false;
        }
        let (_, ax, ay, az) = approach[approach.len() - 1];
        let (_, bx, _, bz) = back[back.len() - 1];
        approach[0] == (0., -55, 1, 71)
            && (ax, ay, az) == (x, 1, z)
            && back[0] == breath[0]
            && bx == -55
            && (70..=72).contains(&bz)
            && back.iter().any(|&(_, x, y, z)| [x, y, z] == HOME)
            && approach.windows(2).all(|pair| {
                let [(a, x0, _, z0), (b, x1, _, z1)] = [pair[0], pair[1]];
                (1.0..=8.0).contains(&(b - a))
                    && (2..=6).contains(&(x1 - x0))
                    && (-6..=0).contains(&(z1 - z0))
            })
            && back.windows(2).all(|pair| {
                let [(a, x0, _, z0), (b, x1, _, z1)] = [pair[0], pair[1]];
                (1.0..=300.0).contains(&(b - a))
                    && (-2..=0).contains(&(x1 - x0))
                    && (-1..=1).contains(&(z1 - z0))
                    && (x0, z0) != (x1, z1)
            })
    }

    pub(super) fn commands(&self, w: &World, r: Request) -> Result<Vec<Command>, &'static str> {
        let now = w.now();
        let actor = w.actor();
        let pose = actor.pose;
        if r.key != KEY
            || r.variant != 0
            || r.level != 52
            || actor.passives.get(&KEY.id) != Some(&52)
            || actor.passives.get(&self.owner) != Some(&self.level)
            || pose.dir != self.direction
            || pose.z != 0.
            || actor.gait.moving()
            || w.active().is_some()
            || now < w.var("liveDragonEnd")
            || w.objects()
                .iter()
                .any(|o| o.track.object == Some(self.object))
        {
            return Err("dragonPreset");
        }
        match w.targets() {
            [] if self.empty => {}
            [t] if !self.empty
                && t.fixed
                && t.hp > 0
                && t.hurt() == BAG_HULL
                && [t.pose.x - pose.x, t.pose.y - pose.y, t.pose.z - pose.z] == [100., 0., 0.] => {}
            _ => return Err("dragonTarget"),
        }
        // The two authored layers belong to the breath clip. No separate
        // effect is spawned from the createFireBreath offset marker.
        for (path, count) in [(STAY, 8), (BREATH, 10), (EFF1, 9), (EFF2, 9)] {
            let motion = w.library().motion(KEY, path, 1.).ok_or("missingMotion")?;
            let mut ms = 0.;
            if motion.clock.path != path || motion.clock.frames.len() != count {
                return Err("missingFrame");
            }
            for (index, frame) in motion.clock.frames.iter().enumerate() {
                let start = ms;
                ms += if path != STAY && index < 4 { 40. } else { 80. };
                if frame.frame != index as i32 || frame.start_ms != start || frame.end_ms != ms {
                    return Err("missingFrame");
                }
            }
            if motion.clock.duration_ms != ms || !w.library().has_image(KEY, path) {
                return Err("missingImage");
            }
        }
        let mut out = vec![
            Command::Set("liveDragonStart", now),
            Command::Set("liveDragonEnd", now + self.end),
            Command::Set("liveDragonRestore", now + self.restore),
            Command::Set("liveDragonEmpty", if self.empty { 1. } else { 0. }),
            Command::Set("liveDragonX", pose.x),
            Command::Set("liveDragonY", pose.y),
            Command::Set("liveDragonZ", pose.z),
            Command::Set("liveDragonDir", f64::from(pose.dir)),
            Command::Set("liveDragonState", 3.),
            Command::Set("liveDragonFrame", 1.),
        ];
        out.extend(position(self.pos));
        for p in &self.body {
            // Coordinates and cels change independently. Preserve the native
            // microsecond precision when adding two relative clocks.
            let at = |t: f64| now + ((p.at + t) * 1000.).round() / 1000.;
            out.push(Command::Schedule(
                at(0.),
                vec![Command::Set("liveDragonState", f64::from(p.state))],
            ));
            for &(t, frame) in &p.frames {
                out.push(Command::Schedule(
                    at(t),
                    vec![Command::Set("liveDragonFrame", f64::from(frame))],
                ));
            }
            for &(t, x, y, z) in &p.positions {
                out.push(Command::Schedule(at(t), position([x, y, z]).into()));
            }
        }
        out.push(Command::Schedule(
            now + self.end,
            vec![Command::Set("liveDragonFrame", 0.)],
        ));
        Ok(out)
    }
}

fn position(offset: [i32; 3]) -> [Command; 3] {
    let [x, y, z] = offset.map(f64::from);
    [
        Command::Set("liveDragonDX", x),
        Command::Set("liveDragonDY", y),
        Command::Set("liveDragonDZ", z),
    ]
}

impl Phase {
    fn valid(&self, state: u32, path: &str, at: f64, end: f64, frames: usize) -> bool {
        self.state == state
            && self.motion == path
            && self.at == at
            && self.rate == 100.
            && (self.at + self.ms - end).abs() < 0.0001
            && self.frames.len() == frames
            && self.frames[0].0 == 0.
            && self.frames.iter().enumerate().all(|(i, &(t, frame))| {
                let next = self.frames.get(i + 1).map_or(self.ms, |x| x.0);
                let expected = match state {
                    4 => 1 + i,
                    7 => i,
                    _ => i % 8,
                };
                let dt = match state {
                    4 => 8.0..=76.0,
                    7 if i < 4 => 30.0..=50.0,
                    _ => 68.0..=95.0,
                };
                frame == expected as u32 && dt.contains(&(next - t))
            })
            && self.positions.iter().all(|&(t, x, y, z)| {
                (0.0..self.ms).contains(&t)
                    && (-55..=18).contains(&x)
                    && y == 1
                    && (47..=72).contains(&z)
            })
    }
}
