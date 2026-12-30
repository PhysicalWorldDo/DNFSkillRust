use super::*;
impl World {
    pub(super) fn signal(&mut self, t: &mut Track, signal: Signal<'_>) -> bool {
        let mut commands = Vec::new();
        for (i, (when, op)) in t.stage.cues.iter().enumerate() {
            let fire = match (*when, signal) {
                (When::Enter, Signal::Enter)
                | (When::Exit, Signal::Exit)
                | (When::Block, Signal::Block)
                | (When::Contact, Signal::Contact(_)) => true,
                (When::Frame(n), Signal::Frame(f)) => n == f,
                (When::Button(k), Signal::Button(b)) => k == b,
                (When::Marker(tag), Signal::Frame(f)) => t
                    .motion
                    .markers
                    .iter()
                    .any(|m| m.frame == f && m.tag == tag),
                (When::Time(ms), Signal::Update) => t.elapsed >= ms && t.triggered.insert(i),
                _ => false,
            };
            if fire {
                commands.push(op.clone());
            }
        }
        self.rules.event(self, t, signal, &mut commands);
        let handled = !commands.is_empty();
        for op in commands {
            self.apply(Some(t), op);
        }
        handled
    }
    pub(super) fn apply_global(&mut self, commands: Vec<Command>) {
        for op in commands {
            self.apply(None, op);
        }
    }
    pub(super) fn apply(&mut self, track: Option<&mut Track>, command: Command) {
        let o = track.as_ref().map_or_else(|| self.origin(), |t| t.origin);
        self.apply_as(o, track, command)
    }
    pub(super) fn apply_as(&mut self, o: Origin, mut track: Option<&mut Track>, command: Command) {
        use Command::*;
        let pose = track.as_ref().map_or(self.actor.pose, |t| t.pose);
        match command {
            Equip(weapon, delta) => {
                self.actor.weapon = weapon.to_string();
                self.actor.speed += delta;
            }
            Instant(r, ops) => {
                let origin = Origin {
                    request: r,
                    cast: self.next_id(),
                    entity: 0,
                };
                self.emit(
                    origin,
                    EventKind::Begin {
                        rate: 1.,
                        level: r.level,
                        variant: r.variant,
                    },
                );
                for op in ops {
                    self.apply_as(origin, None, op);
                }
            }
            StageCost(mp) => {
                let mp = if self.unlimited_mp() { 0 } else { mp };
                self.actor.mp = (self.actor.mp - mp).max(0);
                self.emit(o, EventKind::StageCost { mp });
            }
            Begin(plan) => {
                self.cast(*plan);
            }
            Cast(r) => {
                self.perform(InputAction::Cast(r));
            }
            Schedule(when, ops) => self.scheduled.push((when, o, ops)),
            RepeatHit(i) => {
                if let Some(mut c) = self.active.take() {
                    let current = &mut c.track;
                    if current.origin.cast == o.cast
                        && let Some(hit) = current.strike().cloned()
                        && self
                            .targets
                            .get(i)
                            .is_some_and(|t| t.hp > 0 && t.mode != "immune")
                    {
                        self.write(o, i, &hit.key, false);
                        if let Some(table) = &current.table {
                            current.freeze = current.freeze.max(table.pause.unwrap_or_default());
                            if let Some(key) = &table.sound {
                                self.voice(o, key, self.targets[i].pose, true, 0);
                            }
                            self.react(i, current, table);
                        }
                    }
                    self.active = Some(c);
                }
            }
            Refuse(reason) => {
                self.refuse(reason);
            }
            Branch(next) => {
                if let Some(c) = &mut self.active {
                    let plan = std::sync::Arc::make_mut(&mut c.plan);
                    plan.stages.truncate(c.track.index + 1);
                    plan.stages.push(*next);
                    c.track.flags |= NEXT;
                }
            }
            Parallel(req, ops) => match self.rules.prepare(self, req) {
                Ok(mut plan) => {
                    plan.parallel = true;
                    self.begin_plan(plan, Some(ops));
                }
                Err(reason) => {
                    self.refuse(reason);
                }
            },
            ConsumeSamples(n) => {
                for _ in 0..n {
                    self.rng.effect.next_unit();
                }
            }
            Scatter(mut e, width, height) => {
                e.offset[0] +=
                    ((self.rng.effect.next_unit() - 0.5) * width).floor() * pose.dir as f64;
                e.offset[1] += ((self.rng.effect.next_unit() - 0.5) * height).floor();
                e.face = Some(if self.rng.effect.next_unit() < 0.5 {
                    -1
                } else {
                    1
                });
                self.draw(o, pose, 1., e);
            }
            RandomEffect(a, b) => {
                let ops = if self.rng.effect.next_unit() < 0.5 {
                    a
                } else {
                    b
                };
                for op in ops {
                    self.apply_as(o, track.as_deref_mut(), op);
                }
            }
            Chance(p, ops) => {
                if self.rng.status.next_unit() < p {
                    for op in ops {
                        self.apply_as(o, track.as_deref_mut(), op);
                    }
                }
            }
            Spawn(mut s) => {
                if track.as_ref().is_some_and(|t| t.detached_speed.is_some()) {
                    s.origin.get_or_insert(pose);
                }
                self.spawn(o, *s);
            }
            Voice(cue) => self.voice(o, &cue, pose, false, 0),
            StopVoice(actual) => self.emit(o, EventKind::VoiceStop { actual }),
            Effect(e) => self.draw(o, pose, track.as_ref().map_or(1., |t| t.rate), e),
            EffectAt(at, e) => self.draw(o, at, 1., e),
            DimRoom {
                alpha,
                fade_in,
                hold,
                fade_out,
            } => self.dim_room(alpha, fade_in, hold, fade_out),
            Shake { duration, power } => {
                self.add_shake(duration, power);
                self.emit(o, EventKind::Shake { duration, power });
            }
            Buff(key, ms) => self.add_buff(o, key, ms),
            RemoveBuff(key) => self.remove_buff(key),
            Local(k, v) => {
                if let Some(t) = track {
                    t.vars.insert(k, v);
                }
            }
            Shock(i, life) => self.shock(o, i, life, "lightning"),
            Electric(i, life) => self.shock(o, i, life, "attack_electric"),
            Set(k, v) => {
                self.vars.insert(k, v);
            }
            Add(k, v) => {
                *self.vars.entry(k).or_default() += v;
            }
            Hp(v) => self.actor.hp = (self.actor.hp + v).clamp(0, self.actor.max_hp),
            Mp(v) => {
                if v >= 0 || !self.unlimited_mp() {
                    self.actor.mp = (self.actor.mp + v).clamp(0, self.actor.max_mp);
                }
            }
            Mark {
                target,
                name,
                stacks,
                until,
                expire_key,
            } => {
                if let Some(t) = self.targets.get_mut(target) {
                    t.marks.insert(name, (stacks, until, o, expire_key));
                    self.add_status(o, target, name, until - self.now);
                }
            }
            Status(i, k, ms) => self.add_status(o, i, k, ms),
            Periodic {
                target,
                key,
                interval,
                delay,
                duration,
            } => self.periodic(o, target, key, interval, delay, duration),
            Incoming(n) => {
                self.pending_damage.push(n);
            }
            Cooldown(id, ms) => {
                if o.cast == 0 || o.cast > self.refreshed_through {
                    self.cooldowns
                        .insert(id, Vec::from([self.now..self.now + ms]));
                }
            }
            Direct(i, key) => self.write(o, i, &key, false),
            RepeatImpact {
                target,
                key,
                offset,
                effect,
            } => self.repeat_impact(o, target, &key, offset, effect),
            DirectAttack { target, key, slot } => self.direct_attack(o, target, &key, &slot),
            EndTimer(name) => {
                if let Some(i) = self.timelines.iter().position(|t| t.stage.name == name) {
                    let mut t = self.timelines.remove(i);
                    t.elapsed = self.now - t.start;
                    self.signal(&mut t, Signal::Exit);
                    self.release_draws(t.origin);
                }
            }
            Timeline(stage) => self.add_timer(o, pose, *stage),
            Remember(i) => {
                if let Some(t) = track {
                    t.targets.insert(i);
                }
            }
            Dispel(i, name) => {
                if let Some(t) = self.targets.get_mut(i) {
                    t.statuses.remove(name);
                    t.marks.remove(name);
                }
            }
            PauseLayers(ms) => {
                for fx in &mut self.effects {
                    if fx.bound && fx.owner.cast == o.cast && fx.owner.entity == o.entity {
                        fx.track.freeze = ms;
                    }
                }
            }
            ClearLayers(group) => {
                self.retain_draws(|fx| {
                    fx.owner.cast != o.cast
                        || fx
                            .track
                            .vars
                            .get("group")
                            .is_none_or(|g| group.is_some_and(|id| id as f64 != *g))
                });
            }
            PlaceLayers(group, at) => {
                for fx in &mut self.effects {
                    if fx.owner.cast == o.cast
                        && fx.track.vars.get("group") == Some(&(group as f64))
                    {
                        fx.track.pose = at;
                    }
                }
            }
            LayerAlpha(group, alpha) => {
                for fx in &mut self.effects {
                    if fx.owner.cast == o.cast
                        && fx.track.vars.get("group") == Some(&(group as f64))
                    {
                        fx.track.draw_alpha = alpha;
                    }
                }
            }
            RemoveEntity(entity) => {
                self.objects.retain(|v| v.track.origin.entity != entity);
                self.retain_draws(|v| v.track.origin.entity != entity && v.owner.entity != entity);
            }
            Recall(skills) => {
                let old = |origin: Origin| {
                    origin.cast != 0
                        && origin.cast != o.cast
                        && skills.contains(&origin.request.key.id)
                };
                self.timelines.retain(|b| !old(b.origin));
                self.objects.retain(|b| !old(b.track.origin));
                self.retain_draws(|e| !old(e.track.origin));
                self.buffs.retain(|_, b| !old(b.origin));
                self.scheduled.retain(|(_, origin, _)| !old(*origin));
            }
            Object(entity, ops) => {
                if let Ok(index) = self
                    .objects
                    .binary_search_by_key(&entity, |o| o.track.origin.entity)
                {
                    let mut obj = self.objects.remove(index);
                    for op in ops {
                        self.apply(Some(&mut obj.track), op);
                    }
                    let index = self
                        .objects
                        .partition_point(|o| o.track.origin.entity < entity);
                    self.objects.insert(index, obj);
                }
            }
            RemoveObjects(id) => {
                self.objects.retain(|b| b.track.object != Some(id));
            }
            Launch(i, velocity) => {
                if let Some(t) = self.targets.get_mut(i)
                    && t.grabbable()
                {
                    t.velocity = t.launch_velocity(velocity);
                    t.state = "air";
                    t.since = self.now;
                }
            }
            Release(i) => {
                if let Some(t) = self.targets.get_mut(i) {
                    t.statuses.remove("grab");
                    t.statuses.remove("overpower");
                }
            }
            PullTarget(i, [x, y, z]) => {
                if let Some(t) = self.targets.get_mut(i)
                    && t.hp > 0
                    && !t.fixed
                    && !t.control_immune
                {
                    t.pose.x = edge(x);
                    t.pose.y = lane(y);
                    t.pose.z = z.max(0.);
                }
            }
            MoveTarget(i, [x, y, z]) => {
                if let Some(t) = self.targets.get_mut(i)
                    && t.grabbable()
                {
                    t.pose.x = edge(x);
                    t.pose.y = lane(y);
                    t.pose.z = z.max(0.);
                }
            }
            Move(_) | Position(_) | Face(_) => {
                let p = if let Some(t) = track.as_deref_mut()
                    && t.origin.entity != 0
                {
                    &mut t.pose
                } else {
                    &mut self.actor.pose
                };
                match command {
                    Move(delta) => *p = actor::offset(*p, delta),
                    Position([x, y, z]) => {
                        p.x = x;
                        p.y = y;
                        p.z = z;
                    }
                    Face(d) => p.dir = if d < 0 { -1 } else { 1 },
                    _ => unreachable!(),
                }
                if o.entity == 0 {
                    self.actor.pose.x = edge(self.actor.pose.x);
                    self.actor.pose.y = lane(self.actor.pose.y);
                    self.actor.pose.z = self.actor.pose.z.max(0.);
                    if let Some(t) = track {
                        t.pose = self.actor.pose;
                    }
                }
            }
            _ => {
                let Some(t) = track else { return };
                match command {
                    Trigger(key) => {
                        self.signal(t, Signal::Trigger(key));
                    }
                    Conclude(reason) => t.conclusion = Some(reason),
                    FollowUp(next) => t.follow_up = Some(next),
                    ChainBasic => t.flags |= track::CHAIN_BASIC | STOP | NEXT,
                    DetachMotion { speed } => {
                        if speed.is_finite() && speed > 0. && t.conclusion.is_some() {
                            t.detached_speed = Some(speed);
                        }
                    }
                    Owner(request) => t.origin.request = request,
                    Rebase => t.from = t.pose,
                    Recover(rate) => self.retime(t, t.frame.max(0) as usize, rate, true),
                    Defer => t.defer = true,
                    PauseCaster => {
                        if let Some(c) = self.active.as_mut()
                            && c.track.origin.cast == t.origin.cast
                            && c.track.index == 0
                        {
                            c.track.freeze = c.track.freeze.max(t.freeze);
                        }
                    }
                    Show => t.hidden = false,
                    Hide => t.hidden = true,
                    Key(key) => {
                        if let Some(hit) = t.stage.strike.as_mut() {
                            hit.key = key;
                        }
                    }
                    ClockAt(ms) => {
                        t.elapsed = ms;
                    }
                    PulseStart(at) => t.first_hit_window = Some(at),
                    Fields(b) => t.fields = Some(b),
                    ObjectMotion(slot, rate) => {
                        if let Some(motion) =
                            self.library
                                .motion(self.media_key(t.request().key), &slot, rate)
                        {
                            if t.origin.entity == 0 {
                                t.freeze = 0.;
                                self.emit(
                                    t.origin,
                                    EventKind::Motion {
                                        path: motion.clock.path.clone(),
                                        slot: slot.clone(),
                                        rate,
                                    },
                                );
                            }
                            t.stage.object_draw = None;
                            t.stage.motion = slot;
                            t.rate = rate;
                            t.elapsed = 0.;
                            t.limit = motion.clock.duration_ms;
                            t.frame = -1;
                            t.cue_index = 0;
                            t.vars.remove("aniRepeats");
                            t.draw_alpha = 255;
                            t.motion = motion;
                            self.visit(t);
                        }
                    }
                    ContinueMotion(slot) => {
                        if let Some(m) =
                            self.library
                                .motion(self.media_key(t.request().key), &slot, t.rate)
                        {
                            t.limit = m.clock.duration_ms;
                            t.stage.object_draw = None;
                            t.stage.motion = slot.clone();
                            t.cue_index = m.cues.partition_point(|c| c.time <= t.elapsed);
                            t.vars.remove("aniRepeats");
                            t.draw_alpha = 255;
                            self.emit(
                                t.origin,
                                EventKind::Motion {
                                    path: m.clock.path.clone(),
                                    rate: t.rate,
                                    slot,
                                },
                            );
                            t.motion = m;
                        }
                    }
                    Retime(from, rate) => self.retime(t, from, rate, false),
                    Recheck => {
                        t.targets.clear();
                        self.contact(t);
                    }
                    HoldPose => t.elapsed = (t.elapsed - self.dt).max(0.),
                    Scale(value) => t.scale = value,
                    DrawAlpha(alpha) => t.draw_alpha = alpha,
                    Interval(value) => t.stage.contact_interval = value,
                    Swung => t.flags |= SWUNG,
                    Armor(b) => t.stage.armor = b,
                    Invincible(b) => t.stage.invincible = b,
                    Rehit(i) => {
                        if t.targets.remove(&i)
                            && let Some(s) = t.stage.strike.as_mut()
                        {
                            let previous = s.direct.replace(i);
                            self.contact(t);
                            if let Some(s) = t.stage.strike.as_mut() {
                                s.direct = previous;
                            }
                        }
                    }
                    Targeted(i, mut s) => {
                        s.direct = Some(i);
                        t.stage.strike = Some(s);
                        self.install_at(t, 0);
                        self.contact(t);
                        if let Some(s) = t.stage.strike.as_mut() {
                            s.closed = true;
                        }
                    }
                    Install(s) => {
                        t.stage.strike = Some(s);
                        self.install_at(t, 0);
                    }
                    Clear => {
                        t.targets.clear();
                        t.last_check = 0;
                    }
                    Close => {
                        if let Some(s) = t.stage.strike.as_mut() {
                            s.closed = true;
                        }
                    }
                    Limit(ms) => t.limit = ms,
                    Extend(ms) => t.limit += ms,
                    Seek(f) => self.seek(t, f),
                    RepeatMotion => self.repeat_motion(t),
                    LoopClip => self.loop_clip(t),
                    Pause(ms) => t.freeze = ms,
                    Next => t.flags |= NEXT,
                    Finish => t.flags |= STOP | NEXT,
                    StopAfter => t.flags |= STOP,
                    Goto(index) => {
                        t.skip_to = Some(index);
                        t.flags |= NEXT;
                    }
                    _ => unreachable!(),
                }
            }
        }
    }
}
