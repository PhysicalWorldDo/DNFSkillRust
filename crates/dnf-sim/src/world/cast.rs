use super::*;
impl World {
    fn set_timer(&mut self, plan: &Plan) {
        let id = plan.request.key.id;
        let cost = &plan.cost;
        let ready = self.cooldowns.entry(id).or_default();
        ready.retain(|r| r.end > self.now);
        let start = ready.last().map_or(self.now, |r| r.end);
        ready.push(start..start + cost.cooldown);
        if ready.len() < cost.charges {
            ready.insert(0, 0.0..0.0);
        }
    }
    pub(super) fn cast(&mut self, plan: Plan) -> bool {
        self.begin_plan(plan, None)
    }
    pub(super) fn begin_plan(&mut self, mut plan: Plan, side: Option<Vec<Command>>) -> bool {
        // Normalize before both the affordability check and deferred guard payment.
        if self.unlimited_mp() {
            plan.cost.mp = 0;
        }
        if self.unlimited_cubes() {
            plan.cost.cubes = 0;
        }
        let r = plan.request;
        let c = &plan.cost;
        if r.key.profession() != self.selection.key.profession() {
            return self.refuse("profession");
        }
        if self.actor.hp <= 0 {
            return self.refuse("dead");
        }
        if self.active.is_some() && !plan.interrupt && !plan.parallel {
            return self.refuse("busy");
        }
        if self.actor.pose.z > 0. && !plan.air && !plan.parallel {
            return self.refuse("airborne");
        }
        if !plan.free && !r.finish && self.cooldown(r.key.id) > 0. {
            if let Some(key) = plan.cooldown_voice {
                // This is the requested shortcut, even if the selected
                // demo or a still-running action belongs to another skill.
                let origin = Origin {
                    request: r,
                    cast: 0,
                    entity: 0,
                };
                self.emit(origin, EventKind::RejectCast { reason: "cooldown" });
                self.cooldown_voice(origin, key);
                return false;
            }
            return self.refuse("cooldown");
        }
        if self.actor.mp < c.mp {
            return self.refuse("mp");
        }
        if self.actor.cubes < c.cubes {
            return self.refuse("cubes");
        }
        if self.actor.hp <= c.hp {
            return self.refuse("hp");
        }
        if !plan.autonomous.is_empty() {
            if !plan.stages.is_empty() || side.is_some() || c.on_guard || c.on_end {
                return self.refuse("invalidPlan");
            }
            let (origin, _) = self.pay(&plan);
            for op in plan.autonomous {
                self.apply_as(origin, None, op);
            }
            self.emit(
                origin,
                EventKind::End {
                    reason: "autonomous",
                },
            );
            return true;
        }
        if let Some(ops) = side {
            let (origin, _) = self.pay(&plan);
            for op in ops {
                self.apply_as(origin, None, op);
            }
            self.emit(origin, EventKind::End { reason: "parallel" });
            return true;
        }
        let Some(stage) = plan.stages.first() else {
            return self.refuse("emptyPlan");
        };
        let rate = stage.rate.unwrap_or(plan.rate);
        let Some(motion) =
            self.library
                .timed_motion(self.media_key(r.key), &stage.motion, rate, stage.duration)
        else {
            self.emit(
                self.selected_origin(),
                EventKind::Missing {
                    kind_name: "motion",
                    name: stage.motion.clone(),
                },
            );
            return self.refuse("missingMotion");
        };
        let leaving_idle =
            self.active.is_none() && self.actor.gait == Gait::Idle && self.actor.pose.z == 0.;
        if !plan.parallel {
            self.basic_due = None;
            self.clear_taps();
            self.actor.gait = Gait::Idle;
            let z = self.actor.pose.z;
            self.interrupt(plan.cancel_reason);
            if plan.air {
                self.actor.pose.z = z;
            }
            if !plan.keep_facing && self.x_axis() != 0 {
                self.actor.pose.dir = self.x_axis();
            }
        }
        let (origin, deferred_mp) = self.pay(&plan);
        let plan = Arc::new(plan);
        let mut track = self.start_track(&plan, origin, 0, motion, BTreeMap::new());
        if plan.parallel {
            self.signal(&mut track, Signal::Exit);
            self.emit(origin, EventKind::End { reason: "parallel" });
            return true;
        }
        if leaving_idle {
            for op in self.rules.leave_idle(self, &track) {
                self.apply(Some(&mut track), op);
            }
        }
        self.active = Some(Cast {
            plan,
            track,
            extra: 0,
            deferred_mp,
        });
        true
    }

    fn pay(&mut self, plan: &Plan) -> (Origin, i64) {
        let r = plan.request;
        let c = &plan.cost;
        let origin = Origin {
            request: r,
            cast: self.next_id(),
            entity: 0,
        };
        if !plan.reaction {
            self.emit(
                origin,
                EventKind::Begin {
                    rate: plan.rate,
                    level: r.level,
                    variant: r.variant,
                },
            );
        }
        let deferred_mp = if c.on_guard { c.mp } else { 0 };
        if !plan.free {
            self.actor.mp -= c.mp - deferred_mp;
            self.actor.cubes -= c.cubes;
            self.actor.hp -= c.hp;
            if !c.on_end && !r.finish {
                self.set_timer(plan);
            }
            self.emit(
                origin,
                EventKind::Cost {
                    mp: c.mp - deferred_mp,
                    cubes: c.cubes,
                    cooldown: c.cooldown,
                },
            );
        }
        (origin, deferred_mp)
    }
    fn start_track(
        &mut self,
        plan: &Plan,
        origin: Origin,
        index: usize,
        motion: Motion,
        vars: BTreeMap<&'static str, f64>,
    ) -> Track {
        let mut stage = plan.stages[index].clone();
        if stage.name.is_empty() {
            stage.name = plan.name.clone();
        }
        if stage.turn {
            self.actor.pose.dir *= -1;
        }
        if stage.steer && self.x_axis() != 0 {
            self.actor.pose.dir = self.x_axis();
        }
        let rate = stage.rate.unwrap_or(plan.rate);
        let mut t = Track::new(
            origin,
            index,
            stage,
            motion,
            rate,
            self.actor.pose,
            self.now,
        );
        t.vars = vars;
        t.weapon_pause = plan.weapon_pause;
        if let Some(ms) = t.stage.first_delay {
            t.motion.delay_first(ms);
            if t.stage.duration.is_none() {
                t.limit = t.motion.clock.duration_ms;
            }
        }
        if !t.stage.air_state {
            self.emit(
                origin,
                EventKind::Motion {
                    path: t.motion.clock.path.clone(),
                    slot: t.stage.motion.clone(),
                    rate,
                },
            );
        }
        self.install(&mut t);
        // Observed continuations enter directly at the acknowledged frame.
        // Playing the prefix here also fired its draw and attack cues.
        if t.stage.start_frame == 0 || self.rules.training_defaults(origin.request.key) {
            self.visit(&mut t);
        }
        if t.stage.start_frame != 0 {
            let first = t.stage.start_frame;
            self.seek(&mut t, first);
        }
        if origin.request.key.job == 0
            && !t.stage.manual_media
            && !plan.basic
            && t.stage.motion != "jump"
        {
            for channel in ["phaseVoice", "phaseEffect"] {
                if channel == "phaseVoice" && t.stage.manual_voice {
                    continue;
                }
                let cue = self
                    .library
                    .cue(origin.request.key, &format!("{channel}{index}"), 0)
                    .map(str::to_owned);
                if let Some(key) = cue {
                    self.voice(origin, &key, t.pose, false, 0);
                }
            }
        }
        self.signal(&mut t, Signal::Enter);
        t
    }

    pub(super) fn update_cast(&mut self, mut c: Cast) {
        let t = &mut c.track;
        let retained = t.stage.last_pose && t.elapsed >= t.limit;
        if !retained {
            t.defer = false;
            if t.stage.contact_on_pose && t.freeze <= 0. {
                self.contact(t);
            }
            self.signal(t, Signal::Clock);
            if !self.advance_track(t) {
                self.active = Some(c);
                return;
            }
            if let Some((at, duration)) = t.stage.hold
                && at.reached(t.elapsed, t.limit)
                && t.flags & RELEASED == 0
            {
                if self.held("A") && t.held < duration {
                    t.held += self.dt;
                    t.elapsed -= self.dt;
                    self.active = Some(c);
                    return;
                }
                t.flags |= RELEASED;
            }
            self.signal(t, Signal::Update);
            if t.flags & NEXT == 0 && t.elapsed < t.limit {
                if !t.stage.contact_on_pose {
                    self.contact(t);
                }
                self.active = Some(c);
                return;
            }
            if t.stage.last_pose && t.flags & NEXT == 0 {
                self.active = Some(c);
                return;
            }
        }
        self.signal(t, Signal::Exit);
        let i = t.skip_to.unwrap_or(t.index + 1);
        if t.stage.repeat && !self.held("A") {
            if c.extra > 0 {
                c.extra -= 1;
            } else {
                t.flags |= STOP;
            }
        }
        if t.flags & STOP == 0
            && let Some(next) = c.plan.stages.get(i)
        {
            let rate = next.rate.unwrap_or(c.plan.rate);
            if let Some(motion) = self.library.timed_motion(
                self.media_key(t.request().key),
                &next.motion,
                rate,
                next.duration,
            ) {
                if next.carry_layers {
                    self.continue_draws(t.origin, rate);
                } else {
                    self.release_draws(t.origin);
                }
                c.track =
                    self.start_track(&c.plan, t.origin, i, motion, std::mem::take(&mut t.vars));
                if retained {
                    self.update_cast(c);
                } else {
                    self.active = Some(c);
                }
                return;
            }
            self.emit(
                t.origin,
                EventKind::Missing {
                    kind_name: "motion",
                    name: next.motion.clone(),
                },
            );
            self.end(c, "missingMotion");
            return;
        }
        let follow_up = c.track.follow_up.take();
        let basic = c.plan.basic;
        let queued = c.track.flags & track::CHAIN_BASIC != 0;
        let repeat_ms = (c.plan.basic_repeat_ms - (self.now - c.track.start)).max(0.);
        let reason = if let Some(reason) = c.track.conclusion {
            reason
        } else if c.plan.reaction {
            "recovered"
        } else {
            "complete"
        };
        self.end(c, reason);
        if let Some(next) = follow_up {
            self.cast(*next);
            return;
        }
        if basic {
            self.last_basic = self.now;
            if queued || (self.held("X") && repeat_ms == 0.) {
                self.basic();
            } else if self.held("X") {
                self.basic_due = Some(self.now + repeat_ms);
            }
        }
    }

    pub(super) fn interrupt(&mut self, reason: &'static str) -> bool {
        let Some(mut c) = self.active.take() else {
            return false;
        };
        c.track.conclusion = Some(reason);
        self.signal(&mut c.track, Signal::Interrupt);
        self.end(c, reason);
        true
    }
    fn end(&mut self, c: Cast, reason: &'static str) {
        if c.plan.cost.on_end && c.track.origin.cast > self.refreshed_through {
            self.set_timer(&c.plan);
        }
        self.actor.pose.z = 0.;
        self.actor.pose_since = self.now;
        self.release_draws(c.track.origin);
        self.emit(c.track.origin, EventKind::End { reason });
        if c.track.detached_speed.is_some() {
            self.detach_motion(c.track);
        }
    }
}
