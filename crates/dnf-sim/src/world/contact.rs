use super::*;
use crate::{
    control::{VolumeOrigin, bounds, overlaps, scale_box, swept_hit},
    media::AttackTable,
};

fn volume(p: Pose) -> VolumeOrigin {
    VolumeOrigin::new(p.x, p.y, p.z, p.dir)
}

pub fn attack_bounds(t: &Track) -> Vec<[f64; 6]> {
    let Some(s) = t.strike() else { return vec![] };
    if s.closed || t.elapsed < s.open || t.elapsed >= s.close {
        return vec![];
    }
    if let Some(fields) = &t.fields {
        return fields.clone();
    }
    let scale = s.scale * t.scale;
    if let Some(b) = s.box6 {
        return vec![bounds(scale_box(b, scale), volume(t.pose))];
    }
    let Some(f) = t.motion.clock.frames.get(t.frame as usize) else {
        return vec![];
    };
    f.attack_boxes
        .iter()
        .map(|b| {
            let mut local = b.map(f64::from);
            local[1] *= s.depth_scale;
            local[4] *= s.depth_scale;
            local[0] -= s.trail;
            local[3] += s.trail;
            bounds(scale_box(local, scale), volume(t.pose))
        })
        .collect()
}

impl World {
    pub(super) fn install(&mut self, t: &mut Track) {
        self.install_at(t, t.index);
    }
    pub(super) fn install_at(&mut self, t: &mut Track, index: usize) {
        let Some(s) = t.strike() else {
            return;
        };
        let skill = self.media_key(t.request().key);
        let mut table = self.library.table(skill, &s.slot).unwrap_or_default();
        table.stagger = s.stagger.or(table.stagger);
        table.launch = s.launch.unwrap_or(table.launch);
        table.pause = s.pause.or(table.pause).or(Some(t.weapon_pause));
        table.sound = s.sound.clone().or(table.sound).or_else(|| {
            if t.object.is_some() && (skill.job, skill.branch) == (1, 2) {
                return None;
            }
            self.weapon_cue(skill, 2 + index % 2).map(str::to_owned)
        });
        self.emit(
            t.origin,
            EventKind::Install {
                slot: s.slot.clone(),
                path: table.path.clone(),
                key: s.key.clone(),
            },
        );
        t.table = Some(table);
        t.targets.clear();
        t.first_hit_window = None;
        t.pulse = 0;
        t.last_check = 0;
    }

    pub(super) fn contact(&mut self, t: &mut Track) {
        let Some(s) = t.strike() else { return };
        if s.closed || t.elapsed < s.open || t.elapsed >= s.close {
            return;
        }
        let boxes = attack_bounds(t);
        let direct = s.direct;
        let contact_only = s.contact_only;
        if direct.is_none() && boxes.is_empty() {
            return;
        }
        let pulse_ms = if s.scene_clock {
            self.now - t.start
        } else {
            t.elapsed
        };
        let (n, interval, realtime) = (s.pulses, s.interval, s.realtime);
        let first =
            *t.first_hit_window
                .get_or_insert(if t.object.is_some() { 0. } else { t.elapsed });
        if !realtime && t.pulse + 1 < n && pulse_ms - first >= (t.pulse + 1) as f64 * interval {
            t.pulse += 1;
            t.targets.clear();
            t.last_check = 0;
        }
        if !contact_only
            && direct.is_none()
            && t.flags & SWUNG == 0
            && t.origin.entity == 0
            && t.request().key.job == 0
        {
            t.flags |= SWUNG;
            if let Some(cue) = self
                .weapon_cue(t.request().key, t.index % 2)
                .map(str::to_owned)
            {
                self.voice(t.origin, &cue, t.pose, false, 0);
            }
        }
        if t.defer {
            return;
        }
        for i in 0..self.targets.len() {
            let target = &self.targets[i];
            if direct.is_some_and(|idx| idx != i)
                || target.hp <= 0
                || target.mode == "immune"
                || t.targets.contains(&i)
            {
                continue;
            }
            let Some(s) = t.strike() else { break };
            if s.closed {
                break;
            }
            if s.max_contacts.is_some_and(|n| t.contacts(i) >= n) {
                continue;
            }
            if s.grab && target.mode == "ungrabbable" {
                continue;
            }
            let hurt = bounds(
                target.hurt(),
                volume(Pose {
                    dir: 1,
                    ..target.pose
                }),
            );
            let a = t.pose;
            let b = t.previous;
            let c = target.pose;
            let d = target.previous;
            let rel = [
                a.x - b.x - c.x + d.x,
                a.y - b.y - c.y + d.y,
                a.z - b.z - c.z + d.z,
            ];
            let sweep = t.last_check > 0
                && t.last_check + 1 == self.slice
                && (t.last_frame == t.frame || s.box6.is_some());
            let intersect = |b| {
                boxes
                    .iter()
                    .find(|&&v| overlaps(v, b) || (sweep && swept_hit(v, b, rel)))
                    .map(|hit| (*hit, b))
            };
            let found = if let Some((name, frame)) = target.training_motion() {
                self.library
                    .damage_boxes(name, frame)
                    .into_iter()
                    .find_map(|local| intersect(bounds(local, volume(target.pose))))
            } else {
                intersect(hurt)
            };
            if direct.is_none() && found.is_none() {
                continue;
            }
            // The first overlap owns the accuracy roll, including a miss.
            if let Some(group) = s.shared_hit_group
                && !self
                    .shared_hits
                    .entry(t.origin.cast)
                    .or_default()
                    .insert((group, i))
            {
                continue;
            }
            let (hit, hurt) = found.unwrap_or((hurt, hurt));
            let impact =
                std::array::from_fn(|j| (hurt[j].max(hit[j]) + hurt[j + 3].min(hit[j + 3])) / 2.);
            if !contact_only
                && target.evasion > 0.
                && (!s.key.is_empty() || !self.rules.training_defaults(t.request().key))
                && direct.is_none()
                && self.rng.accuracy.next_unit()
                    >= 1. - target.evasion + self.rules.accuracy_bonus(self, t.request())
            {
                t.targets.insert(i);
                continue;
            }
            let relay = s.relay || s.relay_repeat && t.pulse > 0;
            let single = s.single;
            let key = s.key.clone();
            let commands = s.on_hit.clone();
            t.impact = impact;
            let target_id = target.id.clone();
            let pose = target.pose;
            t.targets.insert(i);
            t.first_contact.entry(i).or_insert(t.active_ms);
            t.count += 1;
            *t.contacts.entry(i).or_default() += 1;
            t.last_target = Some(i);
            self.emit(t.origin, EventKind::Accept { target: target_id });
            if !self.buffs.is_empty()
                && let Some((buff, ops)) = self.rules.buff_on_contact(self, t, i)
                && let Some(origin) = self.buffs.get(buff).map(|b| b.origin)
            {
                for op in ops {
                    self.apply_as(origin, None, op);
                }
            }
            if contact_only {
                continue;
            }
            if relay {
                let mut child = Strike::new(-1, key).pause(0.);
                child.sound = t
                    .table
                    .as_ref()
                    .and_then(|q| q.sound.clone())
                    .or(Some(String::new()));
                self.spawn(
                    t.origin,
                    Spawn::new(30582, "").strike(child).life(65.).hide().lock(i),
                );
                continue;
            }
            if !key.is_empty() {
                self.settle(
                    t.origin,
                    i,
                    &key,
                    false,
                    t.table.as_ref().map_or(0., |q| q.damage_bonus),
                    Some(t),
                );
            }
            if let Some(table) = &t.table {
                if let Some(sound) = &table.sound
                    && !sound.is_empty()
                {
                    self.voice(t.origin, sound, pose, true, 0);
                }
                t.freeze = t.freeze.max(table.pause.unwrap_or(0.));
                self.react(i, t, table);
            }
            for op in commands {
                self.apply(Some(t), op);
            }
            self.signal(t, Signal::Contact(i));
            if single {
                if let Some(s) = t.stage.strike.as_mut() {
                    s.closed = true;
                }
                break;
            }
        }
        t.last_frame = t.frame;
        t.last_check = self.slice;
    }

    pub(super) fn write(&mut self, o: Origin, i: usize, key: &str, periodic: bool) {
        self.settle(o, i, key, periodic, 0., None);
    }

    pub(super) fn repeat_impact(
        &mut self,
        o: Origin,
        target: usize,
        key: &str,
        mut offset: Pose,
        effect: crate::media::HitEffect,
    ) {
        if self.settle(o, target, key, false, 0., None) {
            let at = self.targets[target].pose;
            offset.x += at.x;
            offset.y += at.y;
            offset.z += at.z;
            self.impact_effect(o, offset, effect);
        }
    }

    pub(super) fn direct_attack(&mut self, o: Origin, target: usize, key: &str, slot: &str) {
        let Some(table) = self.library.table(self.media_key(o.request.key), slot) else {
            self.emit(
                o,
                EventKind::Missing {
                    kind_name: "attack",
                    name: slot.to_owned(),
                },
            );
            return;
        };
        if self.settle(o, target, key, false, table.damage_bonus, None)
            && let Some(sound) = table.sound.filter(|s| !s.is_empty())
        {
            self.voice(o, &sound, self.targets[target].pose, true, 0);
        }
    }

    fn settle(
        &mut self,
        o: Origin,
        i: usize,
        key: &str,
        periodic: bool,
        bonus: f64,
        contact: Option<&Track>,
    ) -> bool {
        let Some(t) = self.targets.get(i) else {
            return false;
        };
        if t.hp <= 0 || t.mode == "immune" {
            return false;
        }
        let object = contact.and_then(|track| track.object);
        let damage_input = self
            .rules
            .damage_input_from(self, o.request, key, bonus, object);
        if damage_input.is_none() && !self.rules.training_defaults(o.request.key) {
            return false;
        }
        let mut stats = self.rules.damage_stats(self, o.request);
        t.calibrate_damage(&mut stats);
        if let Some(d) = t.defence {
            stats.reduction = d;
        }
        let rng = if periodic {
            &mut self.rng.periodic
        } else {
            &mut self.rng.hit
        };
        let roll = (rng.next_unit() * 1000.) as u32;
        let crit = rng.next_unit() < self.critical_chance;
        let t = &mut self.targets[i];
        if !periodic {
            let due = ((self.now / 500.).floor() + 1.) * 500.;
            if t.strikes.0 != due {
                t.strikes = (due, 0);
            }
            t.strikes.1 += 1;
        }
        let before = t.hp;
        let amount = damage_input.map_or(1, |d| stats.resolve(d, roll, crit));
        let net = if t.mode == "lock" {
            0
        } else {
            amount.min(before)
        };
        if net < before
            && damage_input.is_some()
            && let Some(track) = contact
            && let Some((name, duration)) = self.rules.status_before_damage(self, track, i)
        {
            self.add_status(o, i, name, duration);
        }
        let t = &mut self.targets[i];
        t.hp -= net;
        if t.hp == 0 {
            t.state = "dead";
            t.velocity = [0.; 3];
            t.freeze = 0.;
        }
        let entry = EventKind::Write {
            target: t.id.clone(),
            target_pose: t.pose,
            key: key.into(),
            before,
            after: t.hp,
            amount,
            net,
            critical: crit,
            damage_input,
        };
        self.emit(o, entry);
        if !periodic && damage_input.is_some() {
            let mut commands = Vec::new();
            self.rules.after_damage(self, o.request, &mut commands);
            for op in commands {
                self.apply_as(o, None, op);
            }
        }
        true
    }
    fn impact_effect(&mut self, origin: Origin, mut at: Pose, effect: crate::media::HitEffect) {
        let mut sample = |[low, high]: [f64; 2]| {
            if low == high {
                low
            } else {
                low + (high - low) * self.rng.effect.next_unit()
            }
        };
        let scale = sample(effect.scale);
        at.x += f64::from(at.dir) * sample(effect.x);
        at.z += sample(effect.z);
        // BAG191 and FAR196 show distinct rotations of the same burst.
        // Sampling the visual stream must not advance damage or sound RNG.
        let mut draw = Effect::new(effect.motion).scale(scale);
        draw.angle_rad = self.rng.effect.next_unit() * std::f64::consts::TAU;
        self.draw(origin, at, 1., draw);
    }

    pub(super) fn react(&mut self, i: usize, source: &Track, table: &AttackTable) {
        let dir = source.pose.dir;
        if let Some(effect) = table.hit_effect {
            let [x, y, z] = source.impact;
            self.impact_effect(source.origin, Pose { x, y, z, dir }, effect);
        }
        let t = &mut self.targets[i];
        t.has_hit_effect = table.hit_effect.is_some();
        t.last_contact = Some((self.now, source.request()));
        if t.hp == 0 || t.mode == "armor" || t.control_immune || table.no_reaction {
            return;
        }
        t.since = self.now;
        t.freeze = t.freeze.max(table.pause.unwrap_or(0.));
        t.stun = self.dt.max((100. * table.stagger.unwrap_or(1.)).round());
        if t.fixed {
            t.state = "impact";
        } else if t.doll_react(source.pose, table) {
            return;
        } else if table.down || table.launch != 0. {
            t.state = "air";
            t.velocity = [dir as f64 * table.push, 0., table.launch];
        } else {
            t.state = if t.pose.z > 0. { "air" } else { "stun" };
            if table.push != 0. {
                t.velocity[0] = dir as f64 * table.push;
            }
        }
    }
}
