//! Compile observed action phases into ordinary simulator stages. Only
//! contacts accepted by the current world can unlock hit continuations.
mod chaser;
mod dragon;
mod hs1;
mod prerequisite;
mod ring;
mod roar;
mod rx;
mod schema;
mod slide;
mod spear;
mod spiral;
mod status;
mod summon;
#[cfg(test)]
mod tests;
mod travel;
use schema::{
    Attack, Cast, Controller, Delegated, Gate, Layer, Object, Phase, observed_primary, rule,
};

use crate::common::level::lerp_pair;
use dnf_catalog::{SkillCatalog, SkillKind, SkillRecord, six_profession_catalog};
use dnf_sim::{
    Pose,
    control::{VolumeOrigin, bounds, scale_box},
    rule::{Command, Cost, Effect, Plan, Request, Signal, Spawn, Stage, Strike, Travel, When},
    world::{Track, World},
};

fn rate(percent: Option<f64>) -> f64 {
    percent.unwrap_or(100.) / 100.
}

pub(super) fn route(
    s: &SkillRecord,
    variant: u32,
) -> Result<(&SkillRecord, u32, &'static Cast), &'static str> {
    let (active, variant) = selection(s, variant, six_profession_catalog())?;
    let cast = rule(active, variant)?;
    if s.key() == dnf_catalog::SkillKey::new(2, 5, 356)
        && !cast
            .slide_exit
            .as_ref()
            .is_some_and(|fx| fx.demonstrates(s, active))
    {
        return Err("unverifiedInput");
    }
    if active.key() != s.key()
        && (cast
            .status
            .as_ref()
            .is_some_and(|st| !st.demonstrates(s, active))
            || chaser::supports(active.key())
            || cast.dragon.is_some()
            || cast.roar.is_some())
    {
        return Err("unverifiedInput");
    }
    if s.kind == SkillKind::Passive && (cast.ring.is_some() || !cast.permits_demo(s.skill)) {
        return Err("passive");
    }
    if s.is_linked_active() && cast.ring.as_ref().is_some_and(|ring| !ring.includes(s)) {
        return Err("linkedActive");
    }
    Ok((active, variant, cast))
}

fn selection<'a>(
    s: &'a SkillRecord,
    variant: u32,
    catalog: &'a SkillCatalog,
) -> Result<(&'a SkillRecord, u32), &'static str> {
    let reason = if s.is_linked_active() {
        "linkedActive"
    } else if s.kind == SkillKind::Passive {
        "passive"
    } else {
        return Ok((s, variant));
    };
    if variant != 0 {
        return Err("variant");
    }
    let active = observed_primary(s, catalog).ok_or(reason)?;
    Ok((active, active.controls().selected))
}

pub(super) fn prepare(w: &World, r: Request, s: &SkillRecord) -> Result<Plan, &'static str> {
    prepare_selection(w, r, s, route(s, r.variant)?)
}

fn prepare_selection(
    w: &World,
    r: Request,
    s: &SkillRecord,
    (active, variant, cast): (&SkillRecord, u32, &Cast),
) -> Result<Plan, &'static str> {
    if r.level != s.level {
        return Err("level");
    }
    if s.key() != active.key()
        && [s, active]
            .iter()
            .any(|a| w.actor().passives.get(&a.skill) != Some(&a.level))
    {
        return Err("preset");
    }
    let request = Request {
        key: active.key(),
        level: active.level,
        variant,
        ..r
    };
    cast.prepare(w, request, active)
}

const EMPTY_ROUTE: &str = "liveEmpty";

impl Cast {
    fn permits_demo(&self, id: u32) -> bool {
        std::iter::once(self)
            .chain(self.empty.as_deref())
            .filter_map(|route| route.delegated.as_ref())
            .all(|d| matches!(d.controller, Controller::Passive { passive, .. } if passive == id))
    }

    fn prepare(&self, w: &World, r: Request, s: &SkillRecord) -> Result<Plan, &'static str> {
        // Decide once, before the cast pays or runs. Out-of-range targets
        // and failed contacts still belong to the ordinary route.
        let alternate = self.empty.as_deref().filter(|_| w.targets().is_empty());
        alternate.unwrap_or(self).plan(w, r, s, alternate.is_some())
    }

    fn plan(
        &self,
        w: &World,
        r: Request,
        s: &SkillRecord,
        empty: bool,
    ) -> Result<Plan, &'static str> {
        if r.linked || r.finish {
            return Err("unverifiedInput");
        }
        if let Some(required) = &self.requires {
            required.check(w, r)?;
        }
        if self.air && w.actor().pose.z <= 0. {
            return Err("grounded");
        }
        if let Some(flash) = &self.slide_exit {
            flash.preflight(w, r.key)?;
        }
        let mut stages = Vec::with_capacity(self.stages.len());
        for (index, phase) in self.stages.iter().enumerate() {
            // Preflight every actor motion before the world spends resources
            // or starts the first stage. A missing continuation is a refusal.
            let speed = rate(phase.rate);
            let motion = w
                .library()
                .timed_motion(r.key, &phase.motion, speed, phase.ms)
                .ok_or("missingMotion")?;
            let offset = motion
                .clock
                .frames
                .get(phase.frame)
                .ok_or("missingFrame")?
                .start_ms;
            let limit = phase.ms.map_or(motion.clock.duration_ms, |ms| ms + offset);
            if !limit.is_finite() || limit <= offset {
                return Err("missingMotion");
            }
            let mut stage = Stage::new(&phase.motion)
                .rate(speed)
                .ms(limit)
                .manual_media();
            if empty {
                stage
                    .cues
                    .push((When::Enter, Command::Local(EMPTY_ROUTE, 1.)));
            }
            stage.turn = phase.turn;
            stage.start_frame = phase.frame;
            stage.scale = phase.scale.unwrap_or(1.);
            // A short attack can open and close within one ordinary world
            // update. Request extra collision slices for that phase only.
            stage.contact_interval = phase
                .attacks
                .iter()
                .chain(phase.objects.iter().flat_map(|o| &o.attacks))
                .fold(stage.contact_interval, |interval, attack| {
                    let mut interval = attack
                        .end
                        .map_or(interval, |end| interval.min(end - attack.at));
                    for pair in attack.windows.windows(2) {
                        let span = pair[1].0 - pair[0].0;
                        if span > 0. && !pair[0].1.is_empty() {
                            interval = interval.min(span);
                        }
                    }
                    interval
                })
                .max(0.25);
            phase.configure_travel(&mut stage);
            if let Some([at, ms]) = phase.hold {
                stage = stage.hold_at(offset + at, ms);
            }
            attacks(w, &mut stage, &phase.attacks, &phase.fx, offset, None, None);
            layers(&mut stage, &phase.fx, offset);
            for (i, obj) in phase
                .objects
                .iter()
                .enumerate()
                .filter(|(_, o)| !o.layer.on_hit)
            {
                let spawn = obj.spawn(w, index, i, None, empty);
                cue(&mut stage, offset, obj.layer.at, spawn.into());
            }
            // The 5:1:27 body outlives SetRobot. Queue it on stage entry so
            // it retains this cast's pose even after the actor moves again.
            for visual in &self.rx_visuals {
                stage.cues.push((When::Enter, visual.command(w, r.key)?));
            }
            stages.push(stage);
        }
        let speed = self.stages.first().map_or(1., |a| rate(a.rate));
        let mut plan = Plan::new(r, &s.name, speed, stages);
        if let Some(required) = &self.requires {
            required.apply(&mut plan);
        }
        if let Some(d) = &self.delegated {
            plan.autonomous = d.commands(w, r, empty)?;
        }
        if let Some(ring) = &self.ring {
            plan.autonomous = ring.commands(w, r)?;
        }
        if let Some(status) = &self.status {
            plan.autonomous = status.commands(w, r)?;
        }
        if let Some(roar) = &self.roar {
            plan.autonomous = roar.commands(w, r)?;
        }
        if let Some(dragon) = &self.dragon {
            plan.autonomous = dragon.commands(w, r)?;
        }
        plan.weapon_pause = 0.;
        plan.air = self.air;
        let interpolated = |pair: &[u32]| lerp_pair(pair, r.level, s.maximum).unwrap_or_default();
        plan.cost = Cost {
            mp: self.mp.map_or_else(|| interpolated(&s.cost), i64::from),
            hp: i64::from(self.hp),
            cubes: i64::from(self.cubes),
            cooldown: self
                .cooldown
                .unwrap_or_else(|| interpolated(&s.cooldown) as f64),
            charges: 1,
            ..Default::default()
        };
        Ok(plan)
    }
}

impl Delegated {
    fn commands(&self, w: &World, r: Request, empty: bool) -> Result<Vec<Command>, &'static str> {
        if let Controller::Passive { passive, level } = &self.controller
            && w.actor().passives.get(passive) != Some(level)
        {
            return Err("preset");
        }
        // A delegated cast has no actor track on which to install cues.
        // Preflight the entire route before allowing payment or registration.
        let mut commands = Vec::with_capacity(self.objects.len() + 2 * self.summon_visuals.len());
        if let Some(chaser) = &self.chaser {
            chaser.prepare(w, r, &mut commands)?;
        }
        let mut visible = false;
        for (i, obj) in self.objects.iter().enumerate() {
            for layer in std::iter::once(&obj.layer).chain(&obj.fx) {
                let motion = w
                    .library()
                    .timed_motion(r.key, &layer.motion, rate(layer.rate), layer.ms)
                    .ok_or("missingMotion")?;
                if motion.clock.frames.is_empty()
                    || !motion.clock.duration_ms.is_finite()
                    || motion.clock.duration_ms <= 0.
                {
                    return Err("missingFrame");
                }
            }
            // A valid ANI clock can consist solely of collision geometry.
            // Hit-only effects cannot make an otherwise invisible cast usable.
            if !visible && obj.motion_end != Some(0.) {
                visible = w.library().has_image(r.key, &obj.layer.motion);
            }
            let mut op = Command::from(obj.spawn(w, 0, i, None, empty));
            resolve_cues(w.actor().pose, std::slice::from_mut(&mut op));
            let at = obj.layer.at;
            commands.push(if at == 0. {
                op
            } else {
                Command::Schedule(w.now() + at, vec![op])
            });
        }
        let bodies =
            !self.summon_visuals.is_empty() || !self.rx_visuals.is_empty() || self.hs1.is_some();
        if visible && bodies {
            // These children are collision-only. The verified visible body is separate.
            return Err("unexpectedImage");
        }
        if let Some(hs1) = &self.hs1 {
            commands.extend(hs1.commands(w, r, empty)?);
        }
        for visual in &self.summon_visuals {
            visual.schedule(w, r.key, &mut commands)?;
        }
        for visual in &self.rx_visuals {
            commands.push(visual.command(w, r.key)?);
        }
        if !visible && !bodies {
            return Err("missingImage");
        }
        Ok(commands)
    }
}

fn cue(stage: &mut Stage, offset: f64, at: f64, op: Command) {
    if let Some(limit) = stage.duration
        && at + offset >= limit
    {
        // The registration belongs to the completed action even if the
        // independent tail starts after control has returned to the player.
        let delay = at + offset - limit;
        let op = if delay > 0. {
            Stage::timer("liveTail", delay).exit(op).timeline()
        } else {
            op
        };
        stage.cues.push((When::Exit, op));
    } else {
        stage.cues.push((when(at, offset), op));
    }
}

fn when(at: f64, offset: f64) -> When {
    if at == 0. {
        When::Enter
    } else {
        When::Time(at + offset)
    }
}

fn attacks(
    w: &World,
    stage: &mut Stage,
    list: &[Attack],
    fx: &[Layer],
    offset: f64,
    object: Option<u32>,
    exclude: Option<usize>,
) {
    for (index, a) in list.iter().enumerate() {
        let slot = match object {
            Some(id) if a.object_slot.is_some() => a
                .object_slot
                .and_then(|i| w.library().object_attack(id, i))
                .unwrap_or_default(),
            Some(_) if !a.slot.ends_with(".atk") => "",
            _ => &a.slot,
        };
        // Empty settlement key records an accepted collision without inventing
        // a damage formula or a one-point HP write.
        let mut strike = Strike::new(slot, "").pause(a.pause);
        spear::attach(&mut strike, fx, index);
        strike.box6 = a.area;
        strike.stagger = a.stagger;
        strike.single = a.single;
        strike.grab = a.grab;
        strike.open = a.at + offset;
        strike.close = a.end.map_or(f64::INFINITY, |end| end + offset);
        strike.pulses = a.pulses.unwrap_or(1);
        if let Some(interval) = a.interval {
            strike.interval = interval;
        }
        // Install on the object's own clock, after spawn. This bypasses the
        // legacy object factory's synthetic radius for a motion without boxes.
        let fire = when(a.at, offset);
        stage.cues.push((fire, Command::Install(strike)));
        if a.pulses.is_some_and(|n| n > 1) {
            stage.cues.push((fire, Command::PulseStart(a.at + offset)));
        }
        if let Some(target) = exclude {
            stage.cues.push((fire, Command::Remember(target)));
        }
    }
    if list.iter().any(|a| !a.windows.is_empty()) {
        stage
            .cues
            .push((When::Enter, Command::Local("liveWindows", 1.)));
    }
}

fn layers(stage: &mut Stage, fx: &[Layer], offset: f64) {
    for layer in fx.iter().filter(|l| !l.on_hit) {
        cue(stage, offset, layer.at, layer.draw(None));
    }
}

impl Layer {
    fn draw(&self, target: Option<usize>) -> Command {
        let mut effect = Effect::new(&self.motion)
            .rate(rate(self.rate))
            .scale(self.scale.unwrap_or(1.))
            .depth(self.depth.unwrap_or(1));
        effect.offset = self.pos;
        effect.angle_rad = self.angle.unwrap_or(0.);
        effect.follow = self.follow;
        if self.target {
            effect.target = target;
        }
        effect.face = self.reverse.then_some(-1);
        effect.life = self.ms;
        Command::Effect(effect)
    }
}

impl Object {
    fn spawn(
        &self,
        w: &World,
        phase: usize,
        index: usize,
        target: Option<usize>,
        empty: bool,
    ) -> Spawn {
        let l = &self.layer;
        let mut obj = Spawn::new(self.id, "")
            .path(&l.motion)
            .rate(rate(l.rate))
            .scale(l.scale.unwrap_or(1.))
            .depth(l.depth.unwrap_or(1));
        obj.offset = l.pos;
        obj.follow = l.follow;
        obj.velocity = self.velocity;
        obj.waypoints = self.path.clone();
        obj.stage.duration = l.ms;
        obj.hidden = l.motion.is_empty();
        if l.target {
            obj.anchor = target;
        }
        if l.reverse {
            obj.face = Some(-1);
            obj.offset[0] *= -1.;
        }
        obj = obj
            .on(When::Enter, Command::Local("livePhase", phase as f64))
            .on(When::Enter, Command::Local("liveObject", index as f64));
        if empty {
            obj = obj.on(When::Enter, Command::Local(EMPTY_ROUTE, 1.));
        }
        if let Some(end) = self.motion_end {
            // The original sprite stops here. The same object keeps its
            // velocity, collision windows and target list under the next layer.
            obj = obj.on(when(end, 0.), Command::Hide);
        }
        let excluded = if self.exclude_hit { target } else { None };
        attacks(
            w,
            &mut obj.stage,
            &self.attacks,
            &[],
            0.,
            Some(self.id),
            excluded,
        );
        let first_cue = obj.stage.cues.len();
        layers(&mut obj.stage, &self.fx, 0.);
        spiral::bind(&mut obj, first_cue, &self.fx);
        obj
    }
}

pub(super) fn event(w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    if needs_rule(t, signal)
        && let Some(record) = six_profession_catalog().find(t.request().key)
        && let Ok(cast) = rule(record, t.variant())
    {
        cast.event(w, t, signal, out);
    }
    resolve_cues(t.pose, out);
}

fn needs_rule(t: &Track, signal: Signal<'_>) -> bool {
    if t.object.is_none() && t.origin.entity != 0 {
        return false;
    }
    match signal {
        Signal::Exit | Signal::Contact(_) => true,
        Signal::Clock => t.object.is_some() && t.frame < 0,
        Signal::Update => t.value("liveWindows") != 0. || ring::needs_update(t),
        Signal::Travel => matches!(t.stage.travel, Travel::Stay),
        Signal::Enter => t.origin.entity == 0 && t.value("liveCarry") > 0.,
        _ => false,
    }
}

// Facing in a live cue is local until it fires. A hit-only turn may be
// skipped, and a delayed spawn can outlive the actor phase that owns it.
fn resolve_cues(pose: Pose, out: &mut [Command]) {
    for op in out {
        let face = match op {
            Command::Effect(effect) => &mut effect.face,
            Command::Spawn(spawn) => {
                spawn.origin = Some(pose);
                &mut spawn.face
            }
            _ => continue,
        };
        if let Some(local) = face {
            *local *= pose.dir;
        }
    }
}

impl Cast {
    fn event(&self, w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
        if let Some(ring) = &self.ring {
            ring.event(w, t, signal, out);
            return;
        }
        if signal == Signal::Clock && t.object.is_some() && t.frame < 0 {
            // Object offsets are measured from registration, one update
            // earlier than the legacy first-pose clock.
            out.push(Command::ClockAt(w.now() - t.start));
            return;
        }
        // Each object keeps its source route even after the actor recovers
        // or starts a different cast. Never re-query the room to select it.
        let empty = t.value(EMPTY_ROUTE) != 0.;
        let route = if empty {
            let Some(alternate) = self.empty.as_deref() else {
                return;
            };
            alternate
        } else {
            self
        };
        if t.object.is_some() {
            if let Some(chaser) = route.delegated.as_ref().and_then(|d| d.chaser.as_ref()) {
                chaser.contact(w, t, signal, out);
            }
            // Delegated objects own the same tracks as ordinary projectiles,
            // but never index an actor stage or unlock an actor continuation.
            let objects = match &route.delegated {
                Some(d) => Some(&d.objects),
                None => route
                    .stages
                    .get(t.value("livePhase") as usize)
                    .map(|a| &a.objects),
            };
            if let Some(obj) = objects.and_then(|list| list.get(t.value("liveObject") as usize)) {
                obj.event(w, t, signal, out);
            }
            return;
        }
        let Some(phase) = route.stages.get(t.index) else {
            return;
        };
        match signal {
            Signal::Enter if t.origin.entity == 0 && t.value("liveCarry") > 0. => {
                // Preserve fractional transition times. Rounding each phase
                // to the next update would accumulate lag over a long combo.
                out.push(Command::ClockAt(t.elapsed + t.value("liveCarry")));
            }
            Signal::Travel => out.push(Command::Position(phase.position(t))),
            Signal::Update => update_windows(t, &phase.attacks, out),
            Signal::Contact(target) => {
                on_hit_fx(&phase.fx, target, out);
                for (i, obj) in phase
                    .objects
                    .iter()
                    .enumerate()
                    .filter(|(_, o)| o.layer.on_hit)
                {
                    let spawn = obj.spawn(w, t.index, i, Some(target), empty);
                    after_hit(out, obj.layer.at, spawn.into());
                }
            }
            Signal::Exit if t.origin.entity == 0 => {
                if t.index + 1 == route.stages.len() && t.elapsed >= t.limit {
                    if let Some(flash) = &route.slide_exit {
                        flash.schedule(w, t, out);
                    }
                }
                route.branch(w, phase, t, out);
            }
            _ => {}
        }
    }

    fn branch(&self, w: &World, phase: &Phase, t: &Track, out: &mut Vec<Command>) {
        out.push(Command::Local("liveCarry", (t.elapsed - t.limit).max(0.)));
        // Consecutive hit/miss phases share the last unconditional phase's
        // decision. A conditional phase need not itself contain an attack.
        let hit = if phase.when == Gate::Always {
            let hit = t.count != 0 || w.var("liveObjectHit") == t.origin.cast as f64;
            out.push(Command::Local("liveHit", f64::from(hit)));
            out.push(Command::Set("liveObjectHit", 0.));
            hit
        } else {
            t.value("liveHit") != 0.
        };
        let mut next = t.index + 1;
        while let Some(stage) = self.stages.get(next) {
            if stage.when == Gate::Always || (stage.when == Gate::Hit) == hit {
                break;
            }
            next += 1;
        }
        if next != t.index + 1 {
            out.push(Command::Goto(next));
        }
        if next == self.stages.len() && self.idle_turn {
            out.push(Command::Face(-t.pose.dir));
        }
    }
}

impl Object {
    fn event(&self, w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
        match signal {
            Signal::Update => update_windows(t, &self.attacks, out),
            Signal::Contact(target) => {
                on_hit_fx(&self.fx, target, out);
                if w.active()
                    .is_some_and(|actor| actor.origin.cast == t.origin.cast)
                {
                    out.push(Command::Set("liveObjectHit", t.origin.cast as f64));
                }
                if self.hit_end {
                    out.extend([Command::Close, Command::Hide, Command::Finish]);
                }
            }
            _ => {}
        }
    }
}

fn on_hit_fx(fx: &[Layer], target: usize, out: &mut Vec<Command>) {
    for layer in fx.iter().filter(|l| l.on_hit && l.hit_index.is_none()) {
        after_hit(out, layer.at, layer.draw(Some(target)));
    }
}

fn after_hit(out: &mut Vec<Command>, delay: f64, command: Command) {
    out.push(if delay > 0. {
        Stage::timer("liveHitDelay", delay).exit(command).timeline()
    } else {
        command
    });
}

fn update_windows(t: &Track, attacks: &[Attack], out: &mut Vec<Command>) {
    // Logic-only objects have no frame zero. Motion::frame_start(0) would
    // return the full duration in that case and suppress every local window.
    let at = if t.stage.start_frame == 0 {
        t.elapsed
    } else {
        t.elapsed - t.frame_start(t.stage.start_frame)
    };
    let Some(attack) = attacks.iter().rev().find(|a| a.at <= at) else {
        return;
    };
    let p = t.pose;
    let origin = VolumeOrigin::new(p.x, p.y, p.z, p.dir);
    let world = |b| bounds(scale_box(b, t.scale), origin);
    let fields = if !attack.windows.is_empty() {
        attack
            .windows
            .iter()
            .rev()
            .find(|(start, _)| *start <= at)
            .map_or_else(Vec::new, |(_, boxes)| {
                boxes.iter().copied().map(world).collect()
            })
    } else if let Some(area) = attack.area {
        vec![world(area)]
    } else {
        t.motion
            .clock
            .frames
            .get(t.frame as usize)
            .map_or_else(Vec::new, |f| {
                f.attack_boxes
                    .iter()
                    .map(|b| world(b.map(f64::from)))
                    .collect()
            })
    };
    // Changing the field geometry does not clear the already-hit set.
    out.push(Command::Fields(fields));
}
