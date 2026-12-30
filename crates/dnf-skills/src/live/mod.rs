//! Compile observed action phases into ordinary simulator stages. Only
//! contacts accepted by the current world can unlock hit continuations.
pub(crate) mod assault;
pub(crate) mod battlemage;
pub(crate) mod brawler;
mod chaser;
mod dragon;
pub(crate) mod elementalist;
pub(crate) mod grappler;
mod hs1;
pub(crate) mod infighter;
pub(crate) mod launcher;
pub(crate) mod mechanic;
pub(crate) mod nenmaster;
mod prerequisite;
pub(crate) mod ranger;
mod ring;
mod roar;
mod rx;
mod schema;
mod slide;
mod spear;
mod spiral;
pub(crate) mod spitfire;
mod status;
mod summon;
pub(crate) mod summoner;
mod witch;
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
    let reason = if s.has_linked_observation() {
        "linkedActive"
    } else if s.kind == SkillKind::Passive {
        "passive"
    } else {
        return Ok((s, variant));
    };
    if variant != 0 && (!s.is_linked_active() || variant as usize >= s.controls().tags.len()) {
        return Err("variant");
    }
    let active = observed_primary(s, catalog).ok_or(reason)?;
    Ok((active, s.demonstration_variant(active)))
}

pub(super) fn prepare(w: &World, r: Request, s: &SkillRecord) -> Result<Plan, &'static str> {
    if r.key == dnf_catalog::SkillKey::new(3, 3, 320) {
        return battlemage::launcher::prepare(w, r, s);
    }
    prepare_selection(w, r, s, route(s, r.variant)?)
}

fn prepare_selection(
    w: &World,
    r: Request,
    s: &SkillRecord,
    (active, variant, cast): (&SkillRecord, u32, &Cast),
) -> Result<Plan, &'static str> {
    // Keep the source route's observed rank intact. The CN infighter has
    // level-dependent data for the same set of cast actions.
    let level = if (r.key.job, r.key.branch) == (14, 5)
        && s.key() == active.key()
        && s.kind == SkillKind::Active
    {
        if !(1..=s.maximum).contains(&r.level)
            || w.actor().passives.get(&s.skill) != Some(&r.level)
        {
            return Err("level");
        }
        r.level
    } else if r.level == s.level {
        active.level
    } else {
        return Err("level");
    };
    if s.key() != active.key()
        && [s, active]
            .iter()
            .any(|a| w.actor().passives.get(&a.skill) != Some(&a.level))
    {
        return Err("preset");
    }
    let request = Request {
        key: active.key(),
        level,
        variant,
        ..r
    };
    let mut plan = cast.prepare(w, request, active)?;
    if (request.key.job, request.key.branch) == (2, 3) {
        mechanic::prepare(w, &mut plan)?;
    }
    if (request.key.job, request.key.branch) == (2, 4) {
        spitfire::prepare(w, &mut plan)?;
    }
    if (request.key.job, request.key.branch) == (2, 5) {
        assault::prepare(w, &mut plan)?;
    }
    if request.key.job == 3 {
        elementalist::prepare(w, &mut plan)?;
    }
    if (request.key.job, request.key.branch) == (3, 2) {
        summoner::prepare(w, &mut plan, r)?;
    }
    if (request.key.job, request.key.branch) == (3, 3) {
        battlemage::prepare(w, &mut plan)?;
    }
    if (request.key.job, request.key.branch) == (3, 4) {
        witch::prepare(w, &mut plan)?;
    }
    Ok(plan)
}

const EMPTY_ROUTE: &str = "liveEmpty";
const AGGRESSIVE_ROUTE: &str = "liveAggressive";

impl Cast {
    fn permits_demo(&self, id: u32) -> bool {
        std::iter::once(self)
            .chain(self.empty.as_deref())
            .filter_map(|route| route.delegated.as_ref())
            .all(|d| matches!(d.controller, Controller::Passive { passive, .. } if passive == id))
    }

    fn prepare(&self, w: &World, r: Request, s: &SkillRecord) -> Result<Plan, &'static str> {
        // Stinger VP1 falls back to the ordinary cluster when facing
        // away or casting in an empty room. Keep the selected VP on the cast.
        if (r.key.job, r.key.branch, r.key.id, r.variant) == (2, 2, 75, 1) {
            let p = w.actor().pose;
            if !w.targets().iter().any(|b| {
                b.hp > 0 && b.mode != "immune" && (b.pose.x - p.x) * f64::from(p.dir) >= 0.
            }) {
                return rule(s, 0)?.plan(w, r, s, false);
            }
        }
        if let Some(alternate) = self.aggressive.as_deref()
            && w.flag("infighterAggressive")
        {
            return alternate.plan(w, r, s, false);
        }
        // Decide once, before the cast pays or runs. Most casts use the
        // ordinary route even with out-of-range targets.
        // Both projectiles start on the flight path. The near-bag route contains
        // the explosion geometry, applied on actual contact.
        let flight = matches!((r.key.job, r.key.branch, r.key.id), (1, 1, 12 | 109));
        let alternate = self
            .empty
            .as_deref()
            .filter(|_| flight || w.targets().is_empty());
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
            if self.measured_aggressive {
                stage.cues.push((When::Enter, Command::Local(AGGRESSIVE_ROUTE, 1.)));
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
            // CN summaries may combine several contacts in one update. The
            // travelling fist also starts checking on the slice after spawn.
            // Keep these clocks finer than the input tick, including at low FPS.
            if (r.key.job, r.key.branch) == (14, 5)
                && (!phase.objects.is_empty()
                    || phase.attacks.iter().any(|a| a.pulses.unwrap_or(1) > 1))
            {
                stage.contact_interval = stage.contact_interval.min(1.);
            }
            phase.configure_travel(&mut stage);
            if (r.key.job, r.key.branch) == (1, 1) {
                nenmaster::configure(w, r, index, &mut stage);
            }
            if (r.key.job, r.key.branch) == (1, 3) {
                brawler::configure(r, index, &mut stage);
            }
            if let Some([at, ms]) = phase.hold {
                stage = stage.hold_at(offset + at, ms);
            }
            let mut frames = Vec::new();
            for (index, attack) in phase.attacks.iter().enumerate() {
                if let Some(tag) = &attack.at_marker {
                    frames.push((index, actor_frame(&stage, &motion, tag)?));
                }
            }
            attacks(w, &mut stage, &phase.attacks, &phase.fx, offset, &frames, None);
            for layer in phase.fx.iter().filter(|l| !l.on_hit) {
                layer.actor_cue(&mut stage, &motion, offset, layer.draw(None))?;
            }
            for (i, obj) in phase
                .objects
                .iter()
                .enumerate()
                .filter(|(_, o)| !o.layer.on_hit)
            {
                if (r.key.job, r.key.branch, r.key.id, obj.id) == (2, 1, 27, 22214) {
                    if index != 0 || i != 0 || phase.objects.len() != 1 {
                        return Err("invalidRule");
                    }
                    // SetRobot places the summon. The summon, not the actor,
                    // owns the delayed explosion and its position.
                    cue(&mut stage, offset, 250., ranger::land_runner::place());
                    continue;
                }
                let mut spawn = obj.spawn(w, index, i, None, empty);
                if self.measured_aggressive {
                    spawn = spawn.on(When::Enter, Command::Local(AGGRESSIVE_ROUTE, 1.));
                }
                if (r.key.job, r.key.branch, r.key.id) == (2, 3, 121) {
                    if let Some(at) = mechanic::terminator::place(w, r, obj, i, &mut spawn)? {
                        cue(&mut stage, offset, at, spawn.into());
                    }
                    continue;
                }
                if (r.key.job, r.key.branch, r.key.id, obj.id) == (1, 4, 95, 25655) {
                    spawn.origin = grappler::torbellino::target(w);
                    spawn.face = Some(if spawn.offset[0] == 0. { -1 } else { 1 });
                }
                if (r.key.job, r.key.branch, r.key.id, obj.id) == (1, 1, 109, 26234) {
                    // Keep identity and route tags only. Travel, the first
                    // overlap and the hard range limit decide when it opens.
                    spawn.stage.cues.retain(|(at, _)| matches!(at, When::Enter));
                    spawn = spawn.on(When::Enter, Command::Local("liveWindows", 1.));
                }
                if (r.key.job, r.key.branch, r.key.id, obj.id) == (1, 1, 25, 25651)
                    && r.variant != 1
                {
                    spawn = spawn.on(When::Enter, Command::Local("liveWindows", 1.));
                }
                if (r.key.job, r.key.branch, r.key.id, obj.id) == (1, 1, 12, 21002) {
                    // A late burst may outlive the original flight clock.
                    for (_, op) in &mut spawn.stage.cues {
                        if let Command::Install(strike) = op {
                            strike.close = f64::INFINITY;
                        }
                    }
                    spawn = spawn.on(When::Enter, Command::Local("liveWindows", 1.));
                }
                obj.layer
                    .actor_cue(&mut stage, &motion, offset, spawn.into())?;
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
        if (r.key.job, r.key.branch) == (14, 5) {
            infighter::prepare(w, &mut plan)?;
        }
        if (r.key.job, r.key.branch) == (1, 4) {
            grappler::prepare(w, &mut plan, self)?;
        }
        if (r.key.job, r.key.branch) == (2, 1) {
            ranger::prepare(w, &mut plan)?;
        }
        if (r.key.job, r.key.branch) == (2, 2) {
            launcher::prepare(w, &mut plan)?;
        }
        if (r.key.job, r.key.branch) == (1, 3) {
            match r.key.id {
                52 => brawler::web(w, r, &mut plan)?,
                64 => brawler::airborne_mist(w, &mut plan),
                75 => brawler::sting(w, &mut plan),
                76 => brawler::mines::prepare(w, r, &mut plan),
                92 => brawler::dragon_mine::prepare(w, &mut plan)?,
                104 => brawler::block::prepare(w, &mut plan)?,
                106 | 130 => {
                    plan.interrupt = w.active().is_some_and(|t| {
                        (t.stage.name == "brawlerBasic" && t.index == 0 && t.frame == 1)
                            || (r.key.id == 130
                                && t.skill() == 2
                                && t.stage.motion.ends_with("/crouch.ani"))
                    });
                }
                114 => brawler::snake_cave(w, &mut plan)?,
                126 => brawler::painkiller::prepare(w, &mut plan)?,
                127 => brawler::snake_chaos::prepare(w, &mut plan)?,
                _ => {}
            }
        }
        if (r.key.job, r.key.branch) == (1, 1) {
            match r.key.id {
                17 => nenmaster::airwalk::prepare(w, &mut plan),
                25 if w.x_axis() != 0 => nenmaster::illusion::extend(&mut plan),
                58 => nenmaster::whirlwind::prepare(w, &mut plan),
                84 => nenmaster::tiger::prepare_chain(w, &mut plan)?,
                110 => nenmaster::light_dragon::prepare(w, &mut plan)?,
                90 => {
                    plan.interrupt = w.active().is_some_and(|t| {
                        t.stage.name == "tigerCombo" && t.index == 0 && t.frame >= 4
                    });
                }
                _ => {}
            }
        }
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
        let timed_robot = matches!((r.key.job, r.key.branch, r.key.id), (2, 3, 28 | 105 | 264));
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
            if timed_robot {
                // Keep the collision clock preflight, but give the fuse
                // to its robot so manual detonation can consume it.
                continue;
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
        if timed_robot {
            commands.push(mechanic::countdown(w, r, self, empty)?);
        }
        let bodies = timed_robot
            || !self.summon_visuals.is_empty()
            || !self.rx_visuals.is_empty()
            || self.hs1.is_some();
        if visible && bodies {
            // These children are collision-only. The verified visible body is separate.
            return Err("unexpectedImage");
        }
        if let Some(hs1) = &self.hs1 {
            commands.extend(hs1.commands(w, r, empty)?);
            commands.push(Command::Set(
                "liveHS1Alternate",
                f64::from(hs1::alternate(w, empty)),
            ));
        }
        for visual in &self.summon_visuals {
            visual.schedule(w, r.key, &mut commands)?;
        }
        for visual in &self.rx_visuals {
            commands.push(visual.command(w, r.key)?);
        }
        if r.key == dnf_catalog::SkillKey::new(2, 3, 63) {
            return mechanic::tempester::deploy(w, r, commands);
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
    frames: &[(usize, i32)],
    child: Option<(u32, Option<usize>)>,
) {
    let object = child.map(|(id, _)| id);
    let exclude = child.and_then(|(_, target)| target);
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
        if matches!(object, Some(109064719..=109064722))
            && slot.ends_with("/hellmarchmoveattack.atk")
        {
            strike.contact_only = true;
        }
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
        let fire = frames
            .iter()
            .find(|(slot, _)| *slot == index)
            .map_or_else(|| when(a.at, offset), |&(_, frame)| When::Frame(frame));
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

fn actor_frame(
    stage: &Stage,
    motion: &dnf_sim::media::Motion,
    tag: &str,
) -> Result<i32, &'static str> {
    // Resolve before spending resources. Scheduling the actual frame
    // preserves its sound, collision and visual edge across holds.
    let mut matches = motion.markers.iter().filter(|m| m.tag == tag);
    let frame = matches.next().ok_or("missingMarker")?.frame;
    if matches.next().is_some()
        || frame < 0
        || (frame as usize) < stage.start_frame
        || frame as usize >= motion.clock.frames.len()
        || stage
            .duration
            .is_some_and(|end| motion.frame_start(frame as usize) >= end)
    {
        return Err("invalidMarker");
    }
    Ok(frame)
}

impl Layer {
    fn actor_cue(
        &self,
        stage: &mut Stage,
        motion: &dnf_sim::media::Motion,
        offset: f64,
        op: Command,
    ) -> Result<(), &'static str> {
        if let Some(tag) = &self.at_marker {
            let frame = actor_frame(stage, motion, tag)?;
            stage.cues.push((When::Frame(frame), op));
        } else {
            cue(stage, offset, self.at, op);
        }
        Ok(())
    }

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
        effect.hold_last = self.repeat_clip;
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
        obj.stage.first_delay = self.first_delay;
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
            &[],
            Some((self.id, excluded)),
        );
        let first_cue = obj.stage.cues.len();
        layers(&mut obj.stage, &self.fx, 0.);
        spiral::bind(&mut obj, first_cue, &self.fx);
        obj
    }
}

pub(super) fn event(w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    if signal == Signal::Update
        && (t.stage.name == "mechanicViper"
            || t.stage.name == "mechanicTempester" && t.variant() != 2)
    {
        mechanic::fire_control(w, t, out);
    }
    if t.stage.name == "mechanicJump" && signal == Signal::Travel {
        mechanic::special_force::travel(w, t, out);
        return;
    }
    if t.stage.name == "mechanicZero" && signal == Signal::Update {
        mechanic::zero_viper::aim(w, t, out);
    }
    if signal == Signal::Trigger("zeroBeam") {
        mechanic::zero_viper::laser(w, t, out);
        return;
    }
    if signal == Signal::Update
        && t.object == Some(109127765)
        && t.request().key == dnf_catalog::SkillKey::new(2, 3, 83)
    {
        mechanic::bombing_run(t, out);
    }
    if let Signal::Trigger("mechanicIgnite") = signal {
        mechanic::detonation::ignite(w, t, out);
        return;
    }
    if t.request().key == dnf_catalog::SkillKey::new(2, 3, 50)
        && t.origin.entity == 0
        && t.index == 1
        && signal == Signal::Enter
    {
        mechanic::detonation::command(w, t, out);
    }
    if t.stage.name == "mechanicRX" {
        if signal == Signal::Update {
            mechanic::land_runner::update(w, t, out);
        }
        return;
    }
    if t.object == Some(26635)
        && t.request().key == dnf_catalog::SkillKey::new(2, 2, 275)
        && t.variant() != 1
    {
        if signal == Signal::Update {
            launcher::msc7::update(w, t, out);
        }
        return;
    }
    if t.object == Some(109129299) && t.request().key == dnf_catalog::SkillKey::new(2, 2, 107) {
        if signal == Signal::Update {
            launcher::plasma::update(w, t, out);
        }
        return;
    }
    if matches!(t.object, Some(26638 | 26639))
        && t.request().key == dnf_catalog::SkillKey::new(2, 2, 54)
        && signal == Signal::Update
    {
        launcher::satellite_beam::update(w, t, out);
        return;
    }
    if t.object == Some(109064030)
        && t.request().key == dnf_catalog::SkillKey::new(2, 2, 12)
        && signal == Signal::Update
    {
        launcher::satellite::update(w, t, out);
    }
    // The running attack belongs to this cast. Jumping out or chaining
    // into a kick retires it, but the separate final blast survives.
    if t.object == Some(109064099)
        && t.request().key == dnf_catalog::SkillKey::new(2, 1, 337)
        && signal == Signal::Update
        && w.active().is_none_or(|a| a.origin.cast != t.origin.cast)
    {
        out.push(Command::Finish);
        return;
    }
    if t.stage.name == "launcherCannonball" {
        if signal == Signal::Update {
            launcher::cannonball::update(w, t, out);
        }
        return;
    }
    if matches!(t.stage.name.as_str(), "fm31High" | "fm31Low") {
        if signal == Signal::Update {
            launcher::fm31::update(w, t, out);
        }
        return;
    }
    if t.stage.name == "rangerGrenade" {
        if signal == Signal::Update {
            ranger::grenade::update(w, t, out);
        }
        return;
    }
    if t.stage.name == "torbellinoMiss" {
        return;
    }
    if t.stage.name == "legSuplexMiss" {
        grappler::leg_suplex::miss(w, t, signal, out);
        return;
    }
    if t.stage.name == "airTackle" {
        // The airborne stages run their own travel and collision cues.
        return;
    }
    if t.request().key == dnf_catalog::SkillKey::new(1, 3, 127)
        && brawler::snake_chaos::event(w, t, signal, out)
    {
        return;
    }
    if t.origin.entity == 0
        && t.request().key == dnf_catalog::SkillKey::new(1, 3, 126)
        && brawler::painkiller::event(w, t, signal, out)
    {
        return;
    }
    if t.stage.name == "blockJump" && brawler::block::jump(w, t, signal, out) {
        return;
    }
    if matches!(signal, Signal::Travel) && brawler::dragon_mine::travel(t, out) {
        return;
    }
    if t.stage.name == "airMistFall" {
        brawler::mist_fall(t, signal, out);
        return;
    }
    if t.stage.name == "brawlerBasic" {
        brawler::basic_event(t, signal, out);
        return;
    }
    if nenmaster::airwalk::event(w, t, signal, out) {
        return;
    }
    if t.request().key == dnf_catalog::SkillKey::new(1, 1, 58) && t.origin.entity == 0 {
        nenmaster::whirlwind::event(w, t, signal, out);
        return;
    }
    if matches!(
        (t.request().key.job, t.request().key.branch, t.skill()),
        (1, 1, 0 | 79 | 84)
    ) && t.origin.entity == 0
        && nenmaster::tiger::event(w, t, signal, out)
    {
        return;
    }
    if t.stage.name == infighter::hurricane::FADE {
        return infighter::hurricane::fade(t, signal, out);
    }
    if needs_rule(t, signal)
        && let Some(record) = six_profession_catalog().find(t.request().key)
        && let Ok(cast) = rule(record, t.variant())
    {
        cast.event(w, t, signal, out);
    }
    let key = t.request().key;
    // Hurricane winds share the punch's hit list. Cannon waves can trigger
    // Mass Pistol. Only forward contacts, never independent object clocks.
    if (key.job, key.branch) == (14, 5)
        && (t.origin.entity == 0
            || matches!(signal, Signal::Contact(_))
                && matches!(
                    (key.id, t.variant(), t.object),
                    (302, 2, Some(109137758..=109137760))
                        | (305, 2, Some(109128437 | 109135259))
                ))
    {
        infighter::event(w, t, signal, out);
    }
    if (key.job, key.branch) == (1, 4) && t.origin.entity == 0 {
        grappler::event(w, t, signal, out);
    }
    if (key.job, key.branch) == (2, 1) && t.origin.entity == 0 {
        ranger::event(w, t, signal, out);
    }
    if (key.job, key.branch) == (2, 2) && t.origin.entity == 0 {
        launcher::event(w, t, signal, out);
    }
    if (key.job, key.branch) == (2, 4) {
        spitfire::event(w, t, signal, out);
    }
    if (key.job,key.branch)==(2,5){
        assault::event(w,t,signal,out);
    }
    if key.job == 3 {
        elementalist::event(w,t, signal, out);
    }
    if (key.job, key.branch) == (3, 2) {
        summoner::event(w, t, signal, out);
    }
    if (key.job, key.branch) == (3, 3) {
        battlemage::event(w, t, signal, out);
    }
    if (key.job, key.branch) == (3, 4) {
        witch::event(w, t, signal, out);
    }
    if (key.job, key.branch) == (2, 1)
        && t.stage.name == "rangerSilver"
        && let Signal::Contact(target) = signal
    {
        // The light hit is a separate target-bound object. Its parent can
        // have been retired by the time this command runs.
        let light = Spawn::new(48551, "")
            .hide()
            .life(8.)
            .strike(Strike::new(-1, "").pause(0.))
            .lock(target);
        out.push(Command::Schedule(w.now() + 4., vec![light.into()]));
    }
    if (key.job, key.branch, key.id) == (1, 3, 77) {
        brawler::spin::event(w, t, signal, out);
    }
    if (key.job, key.branch, key.id, t.origin.entity) == (1, 3, 61, 0) {
        brawler::poison_explosion(t, signal, out);
    }
    if (key.job, key.branch, key.id, t.origin.entity) == (1, 3, 14, 0) {
        brawler::mount(w, t, signal, out);
    }
    if (key.job, key.branch, key.id, t.origin.entity) == (1, 3, 44, 0)
        && signal == Signal::Exit
        && t.elapsed >= t.limit
    {
        brawler::provoke(w, t, out);
    }
    if (key.job, key.branch, key.id, t.origin.entity, t.index) == (1, 1, 120, 0, 1) {
        nenmaster::sky_step::anchor(t, signal, out);
    }
    if (key.job, key.branch, key.id) == (1, 1, 25) && t.origin.entity == 0 {
        nenmaster::illusion::actor(w, t, signal, out);
    }
    if (key.job, key.branch, key.id, t.origin.entity, t.index) == (1, 1, 128, 0, 1)
        && signal == Signal::Update
    {
        nenmaster::thunder_probe(w, t, out);
    }
    resolve_cues(t.pose, out);
    if (key.job, key.branch, key.id) == (1, 1, 8) && signal == Signal::Exit {
        nenmaster::place_illusion(w, t.pose, out);
    }
}

fn needs_rule(t: &Track, signal: Signal<'_>) -> bool {
    if t.object.is_none() && t.origin.entity != 0 {
        return false;
    }
    match signal {
        Signal::Exit | Signal::Contact(_) => true,
        Signal::Clock => t.object.is_some() && t.frame < 0,
        Signal::Update => {
            t.value("liveWindows") != 0. || ring::needs_update(t) || t.stage.name == "rangerRX"
        }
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
            // Torbellino's delayed cuts already use an absolute pose
            // and facing, even when fired by a post-recovery timer.
            // RX-78 likewise supplies the robot's world pose after pursuit.
            // Quantum Bomb VP1 and Stinger SW retain their acquired positions.
            // TN-80 keeps the cursor placement and the machine's firing side.
            Command::Spawn(spawn)
                if matches!(
                    spawn.id,
                    25655 | 22214 | 25717 | 26798
                        ..=26801 | 48012 | 109049302 | 109049303 | 109115277 | 109115276
                        | 490018450 // Autonomous Walker volleys originate on the target.
                ) && spawn.origin.is_some() =>
            {
                continue;
            }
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
        let route = if t.value(AGGRESSIVE_ROUTE) != 0. {
            let Some(alternate) = self.aggressive.as_deref() else {
                return;
            };
            alternate
        } else if empty {
            let Some(alternate) = self.empty.as_deref() else {
                return;
            };
            alternate
        } else {
            self
        };
        if t.object.is_some() {
            if t.stage.name == "rangerRX" {
                if signal == Signal::Update {
                    ranger::land_runner::update(w, t, &route.stages[0].objects[0], out);
                }
                return;
            }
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
                let key = t.request().key;
                if (key.job, key.branch, key.id, obj.id) == (1, 1, 109, 26234) {
                    if signal == Signal::Update
                        && let Some(hit) = self
                            .stages
                            .iter()
                            .flat_map(|p| &p.objects)
                            .find(|o| o.id == obj.id)
                    {
                        nenmaster::prison::advance(w, t, obj, hit, out);
                    }
                    return;
                }
                obj.event(w, t, signal, out);
                if (key.job, key.branch, key.id, obj.id) == (1, 3, 76, 109086666) {
                    brawler::mines::event(w, t, signal, out);
                }
                if (key.job, key.branch, key.id) == (1, 1, 129)
                    && matches!(signal, Signal::Contact(_))
                    && t.count == 1
                {
                    out.push(Command::Extend(10.));
                }
                if (key.job, key.branch, key.id, obj.id) == (1, 1, 25, 25651) && t.variant() != 1 {
                    nenmaster::illusion::detonate(w, t, signal, route, out);
                }
                if (key.job, key.branch, key.id, t.variant(), t.object)
                    == (1, 1, 16, 1, Some(109049297))
                    && let Signal::Contact(target) = signal
                {
                    nenmaster::energy_field_hits(w, target, out);
                }
                if (key.job, key.branch, key.id, obj.id) == (1, 1, 12, 21002)
                    && let Some(impact) = self
                        .stages
                        .iter()
                        .flat_map(|s| &s.objects)
                        .find(|o| o.id == obj.id)
                {
                    nenmaster::energy_ball(impact, t, signal, out);
                }
            }
            return;
        }
        // An airborne cast can omit the ground takeoff phase.
        let phase_index = t.index
            + usize::from(matches!(
                t.stage.name.as_str(),
                "airHurricane" | "airSplash"
            ));
        let Some(phase) = route.stages.get(phase_index) else {
            return;
        };
        if t.request().key == dnf_catalog::SkillKey::new(1, 3, 60)
            && let Signal::Contact(target) = signal
        {
            brawler::shatter(w, t, phase, target, out);
            return;
        }
        if matches!(t.skill(), 3 | 99)
            && t.request().key == dnf_catalog::SkillKey::new(1, 3, t.skill())
            && brawler::grab_explosion(w, t, signal, phase, out)
        {
            return;
        }
        match signal {
            Signal::Enter if t.origin.entity == 0 && t.value("liveCarry") > 0. => {
                // Preserve fractional transition times. Rounding each phase
                // to the next update would accumulate lag over a long combo.
                out.push(Command::ClockAt(t.elapsed + t.value("liveCarry")));
            }
            // A speed-adjusted stage still reads the original window and
            // movement tables, in the same local clock as its attack cues.
            Signal::Travel if t.value("livePhaseRate") > 0. => out.push(Command::Position(
                phase.position_at(t, t.elapsed * t.value("livePhaseRate")),
            )),
            Signal::Update if t.value("livePhaseRate") > 0. => {
                update_windows_at(t, &phase.attacks, t.elapsed * t.value("livePhaseRate"), t.pose, out);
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
                    let mut spawn = obj.spawn(w, t.index, i, Some(target), empty);
                    if route.measured_aggressive {
                        spawn = spawn.on(When::Enter, Command::Local(AGGRESSIVE_ROUTE, 1.));
                    }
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
            Signal::Update if self.id==26222 && t.request().key.job==3 && t.skill()==18=>{
                let mut pose=t.pose;
                pose.y=w.actor().pose.y;
                out.push(Command::Position([pose.x,pose.y,pose.z]));
                update_windows_at(t,&self.attacks,t.elapsed,pose,out);
            }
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
    update_windows_at(t, attacks, at, t.pose, out);
}

fn update_windows_at(t: &Track, attacks: &[Attack], at: f64, p: Pose, out: &mut Vec<Command>) {
    let Some(attack) = attacks.iter().rev().find(|a| a.at <= at) else {
        return;
    };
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
