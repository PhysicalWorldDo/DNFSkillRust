use super::*;
use crate::Clip;

fn displacement(points: &[(f64, [f64; 3])], velocity: [f64; 3], elapsed: f64) -> [f64; 3] {
    if points.is_empty() {
        return velocity.map(|v| v * elapsed / 1000.);
    }
    let i = points.partition_point(|(t, _)| *t <= elapsed);
    if i == 0 {
        return points[0].1;
    }
    let (a, from) = points[i - 1];
    let Some(&(b, to)) = points.get(i) else {
        return from;
    };
    let u = (elapsed - a) / (b - a);
    std::array::from_fn(|axis| from[axis] + (to[axis] - from[axis]) * u)
}

#[test]
fn object_moves_locally_then_stops_at_the_last_observed_position() {
    let points = [(0., [0.; 3]), (12., [30., 2., 8.]), (20., [26., 4., 0.])];
    let speed = [200., 0., -100.];
    assert_eq!(displacement(&[], speed, 125.), [25., 0., -12.5]);
    assert_eq!(displacement(&points, speed, 0.), [0.; 3]);
    assert_eq!(displacement(&points, speed, 6.), [15., 1., 4.]);
    assert_eq!(displacement(&points, speed, 12.), points[1].1);
    assert_eq!(displacement(&points, speed, 16.), [28., 3., 4.]);
    assert_eq!(displacement(&points, speed, 90.), points[2].1);
}

impl World {
    pub(super) fn spawn(&mut self, source: Origin, mut spec: Spawn) {
        let source = Origin {
            request: spec.request.unwrap_or(source.request),
            ..source
        };
        let key = self.media_key(source.request.key);
        let origin = Origin {
            entity: self.next_id(),
            ..source
        };
        let stage = &mut spec.stage;
        if stage.motion.is_empty() && (!spec.hidden || self.rules.training_defaults(key)) {
            stage.motion = self
                .library
                .object_motion(spec.id, spec.motion)
                .unwrap_or_default()
                .into();
        }
        let rate = stage.rate.unwrap_or(1.);
        let mut visual = self
            .library
            .timed_motion(key, &stage.motion, rate, stage.duration);
        if let (Some(ms), Some(m)) = (stage.first_delay, visual.as_mut()) {
            m.delay_first(ms);
        }
        let raw = visual.as_ref().is_some_and(Motion::has_boxes);
        let duration = visual.as_ref().map_or(0., |m| m.clock.duration_ms);
        if let Some(s) = &mut stage.strike {
            if s.slot.is_empty() && self.rules.training_defaults(key) {
                s.slot = self
                    .library
                    .object_attack(spec.id, 0)
                    .unwrap_or_default()
                    .into();
            }
            if self.rules.training_defaults(key)
                && s.box6.is_none()
                && (!raw || s.pulses > 1 && !spec.frame_boxes)
            {
                s.box6 = Some([-125., -56.25, -30., 250., 112.5, 220.]);
            }
            if s.pulses > 1 && stage.duration.is_none() {
                stage.duration = Some(duration.max((s.pulses - 1) as f64 * s.interval + 70.));
            }
        }
        let mut at = spec
            .anchor
            .and_then(|i| self.targets.get(i))
            .map_or(spec.origin.unwrap_or(self.actor.pose), |t| t.pose);
        at.dir = spec
            .face
            .unwrap_or(spec.origin.unwrap_or(self.actor.pose).dir);
        let pose = actor::offset(at, spec.offset);
        let motion = visual.unwrap_or_else(|| {
            spec.hidden = true;
            if !stage.motion.is_empty() {
                self.emit(
                    origin,
                    EventKind::Missing {
                        kind_name: "object",
                        name: stage.motion.clone(),
                    },
                );
            }
            Motion {
                clock: Clip {
                    path: String::new(),
                    duration_ms: stage.duration.unwrap_or(140.),
                    frames: vec![],
                    looped: false,
                },
                cues: vec![],
                markers: vec![],
            }
        });
        let mut track = Track::new(origin, 0, spec.stage, motion, rate, pose, self.now);
        track.object = Some(spec.id);
        track.draw_flip = spec.draw_flip;
        self.install(&mut track);
        self.emit_from(
            origin,
            source.entity,
            if track.stage.summon {
                EventKind::Summon { template: spec.id }
            } else {
                EventKind::Register {
                    object: spec.id,
                    path: track.motion.clock.path.clone(),
                }
            },
        );
        if track.stage.cue_on_spawn
            && let Some(key) = self.library.object_cue(spec.id).map(str::to_owned)
        {
            self.voice(origin, &key, pose, false, 0);
        }
        if spec.draw_first {
            // A pre-draw precedes the object's Enter and Update cues.
            track.stage.object_draw = None;
            self.visit(&mut track);
        }
        self.objects.push(Object {
            track,
            ready: if spec.next_update {
                self.next_update + spec.delay - 1e-7
            } else {
                self.now + self.dt + spec.delay
            },
            velocity: spec.velocity,
            waypoints: spec.waypoints,
            hidden: spec.hidden,
            depth: spec.depth,
            follow: spec.follow,
            anchor: spec.anchor,
            offset: spec.offset,
        });
    }
    pub(super) fn update_objects(&mut self) {
        if self.objects.is_empty() {
            return;
        }
        // Snapshot identity, not the world. Other live objects remain visible
        // to sibling rules such as stack renewal or an explicit recall.
        let mut ids: Vec<_> = self
            .objects
            .iter()
            .map(|o| (o.track.stage.order, o.track.origin.entity))
            .collect();
        if ids.iter().any(|(order, _)| *order != 0) {
            ids.sort_unstable();
        }
        for (_, entity) in ids {
            let Ok(index) = self
                .objects
                .binary_search_by_key(&entity, |o| o.track.origin.entity)
            else {
                continue;
            };
            let mut obj = self.objects.remove(index);
            if self.update_object(&mut obj) {
                let index = self
                    .objects
                    .partition_point(|o| o.track.origin.entity < entity);
                self.objects.insert(index, obj);
            }
        }
    }
    pub(super) fn update_object(&mut self, obj: &mut Object) -> bool {
        // Fractional steps can reach the same instant by different sums
        // (e.g. 705.6 vs 705.6000000000001 ms). Match World::advance.
        if self.now + 1e-8 < obj.ready {
            return true;
        }
        let t = &mut obj.track;
        let id = t.object.unwrap();
        t.defer = t.stage.previous_interval && !t.stage.contact_on_register && t.frame < 0;
        if t.frame < 0 {
            t.previous_step = self.dt;
        }
        self.signal(t, Signal::Clock);
        let timed = t.strike().is_some_and(|s| s.realtime);
        if timed
            && let Some(s) = t.strike()
            && t.pulse < s.pulses
            && t.frame >= 0
            && t.motion
                .clock
                .frames
                .get(t.frame as usize)
                .is_some_and(|f| !f.attack_boxes.is_empty())
        {
            let open = t
                .motion
                .clock
                .frames
                .iter()
                .find(|f| !f.attack_boxes.is_empty())
                .map_or(0., |f| f.start_ms);
            if self.now - obj.ready >= open + t.pulse as f64 * s.interval {
                t.pulse += 1;
                t.targets.clear();
                t.last_check = 0;
                self.contact(t);
            }
        }
        if t.frame < 0 {
            if !t.stage.cue_on_spawn
                && let Some(key) = self.library.object_cue(id).map(str::to_owned)
            {
                self.voice(t.origin, &key, t.pose, false, 0);
            }
            self.visit(t);
            if t.motion.clock.frames.is_empty() {
                t.frame = 0;
            }
            self.signal(t, Signal::Enter);
        } else if !self.advance_track(t) {
            return true;
        }
        t.active_ms += self.dt;
        if obj.follow || obj.anchor.is_some() {
            let mut base = obj
                .anchor
                .and_then(|i| self.targets.get(i))
                .map_or(self.actor.pose, |t| t.pose);
            base.dir = t.pose.dir;
            t.pose = actor::offset(base, obj.offset);
        } else {
            t.pose = actor::offset(
                t.from,
                displacement(&obj.waypoints, obj.velocity, t.elapsed),
            );
        }
        self.signal(t, Signal::Update);
        if t.elapsed >= t.limit || t.flags & NEXT != 0 {
            self.signal(t, Signal::Exit);
            self.emit(t.origin, EventKind::Remove { object: id });
            self.release_draws(t.origin);
            false
        } else {
            if !timed && !t.defer {
                self.contact(t);
            }
            true
        }
    }

    pub(super) fn draw(&mut self, owner: Origin, pose: Pose, parent_rate: f64, e: Effect) {
        self.draw_child(owner, pose, parent_rate, e, 1);
    }
    pub(super) fn draw_child(
        &mut self,
        owner: Origin,
        pose: Pose,
        parent_rate: f64,
        e: Effect,
        nesting: u8,
    ) {
        let rate = e.rate.unwrap_or(parent_rate);
        let Some(motion) =
            self.library
                .timed_motion(self.media_key(owner.request.key), &e.name, rate, e.life)
        else {
            self.emit(
                owner,
                EventKind::Missing {
                    kind_name: "effect",
                    name: e.name,
                },
            );
            return;
        };
        let origin = Origin {
            entity: self.next_id(),
            ..owner
        };
        let mut p = e
            .target
            .and_then(|i| self.targets.get(i))
            .map_or(pose, |t| t.pose);
        p.dir = pose.dir;
        let mut spawned = actor::offset(p, e.offset);
        spawned.dir = e.face.unwrap_or(pose.dir);
        let mut track = Track::new(
            origin,
            0,
            Stage::new(&e.name),
            motion,
            rate,
            spawned,
            self.now,
        );
        track.scale = e.scale;
        track.draw_scale = e.draw_scale;
        track.draw_flip = e.draw_flip;
        track.angle_rad = e.angle_rad;
        if e.hold_last || e.life.is_some() {
            track.limit = f64::INFINITY;
        }
        if let Some(group) = e.group {
            track.vars.insert("group", group as f64);
        }
        if e.crimson {
            track.vars.insert("crimson", 1.);
        }
        if let Some((frame, carry)) = e.sync_frame {
            track.elapsed = track.frame_start(frame) + carry;
            track.frame = frame as i32 - 1;
            track.cue_index = track
                .motion
                .cues
                .partition_point(|c| c.time < track.frame_start(frame));
        }
        track.nesting = nesting;
        self.emit(
            origin,
            EventKind::FxCreate {
                path: track.motion.clock.path.clone(),
            },
        );
        self.visit(&mut track);
        self.effects.push(Draw {
            release_at: e.life.map(|ms| self.now + ms),
            repeat_clip: e.hold_last && track.motion.clock.looped,
            face: e.face,
            separate: e.separate,
            glide: e.glide,
            track,
            owner,
            depth: e.depth,
            offset: e.offset,
            follow: e.follow,
            bound: e.bound,
            target: e.target,
        });
    }
    pub(super) fn update_effects(&mut self) {
        if self.effects.is_empty() {
            return;
        }
        let mut alive = Vec::with_capacity(self.effects.len());
        for mut fx in std::mem::take(&mut self.effects) {
            let t = &mut fx.track;
            if fx.release_at.is_some_and(|at| self.now >= at) {
                self.fx_release(t);
                continue;
            }
            let owner = if fx.owner.entity == 0 {
                self.active()
            } else {
                self.objects
                    .iter()
                    .find(|o| o.track.origin.entity == fx.owner.entity)
                    .map(|o| &o.track)
                    // A moving timeline can own a layer too (the already
                    // present Chaser has no new object registration).
                    .or_else(|| self.timelines.iter().find(|t| t.origin.entity == fx.owner.entity))
            };
            if fx.follow {
                let p = fx
                    .target
                    .and_then(|i| self.targets.get(i))
                    .map_or_else(|| owner.map_or(self.actor.pose, |t| t.pose), |t| t.pose);
                t.pose = actor::offset(p, fx.offset);
                if let Some(face) = fx.face {
                    t.pose.dir = face;
                }
            }
            if !fx.bound || !owner.is_some_and(|a| a.freeze > 0.) {
                self.advance_track(t);
                // Held looped layers (e.g. Tempest's sword backlight) keep
                // their entity and group through every pass until released.
                if fx.repeat_clip {
                    self.loop_clip(t);
                }
            }
            if let Some((target, span)) = fx.glide
                && let Some(p) = self.targets.get(target)
            {
                let u = (t.elapsed / span).min(1.);
                t.pose.x = t.from.x + (p.pose.x - t.from.x) * u;
                t.pose.y = t.from.y + (p.pose.y - t.from.y) * u;
                t.pose.z = t.from.z * (1. - u);
            }
            if t.elapsed < t.limit {
                alive.push(fx);
            } else {
                self.fx_release(t);
            }
        }
        alive.append(&mut self.effects);
        self.effects = alive;
    }
    fn fx_release(&mut self, track: &Track) {
        self.emit(
            track.origin,
            EventKind::FxRelease {
                path: track.motion.clock.path.clone(),
            },
        );
    }
    pub(super) fn retain_draws(&mut self, keep: impl Fn(&Draw) -> bool) {
        let mut removed = Vec::new();
        self.effects.retain(|fx| {
            if keep(fx) {
                return true;
            }
            removed.push((fx.track.origin, fx.track.motion.clock.path.clone()));
            false
        });
        for (origin, path) in removed {
            self.emit(origin, EventKind::FxRelease { path });
        }
    }
    pub(super) fn continue_draws(&mut self, origin: Origin, rate: f64) {
        let key = self.media_key(origin.request.key);
        for fx in &mut self.effects {
            if !fx.bound || fx.owner.cast != origin.cast || fx.owner.entity != origin.entity {
                continue;
            }
            let t = &mut fx.track;
            if rate > 0. && t.rate != rate
                && let Some(motion) = self.library.motion(key, &t.stage.motion, rate)
            {
                // Preserve progress in animation time, including the partial cel.
                t.elapsed *= t.rate / rate;
                if t.limit.is_finite() {
                    t.limit = motion.clock.duration_ms;
                }
                t.rate = rate;
                t.motion = motion;
            }
        }
    }
    pub(super) fn release_draws(&mut self, origin: Origin) {
        self.release_afterimages(origin);
        self.retain_draws(|e| {
            !e.bound || e.owner.cast != origin.cast || e.owner.entity != origin.entity
        });
    }
}
