//! Female Brawler. The observed success path may end earlier than a miss.
use super::*;
pub(super) mod block;
pub(super) mod dragon_mine;
pub(super) mod mines;
pub(super) mod painkiller;
pub(super) mod snake_chaos;
pub(super) mod spin;
use dnf_sim::{rule::InputAction, world::Gait};

pub(super) fn configure(r: Request, index: usize, stage: &mut Stage) {
    // These skills read their level data on return to idle, even in an empty
    // room. The samples establish no expiration before reset.
    let name = match (r.key.id, index) {
        (38, 0) => "enchantPoison",
        (43, 0) => "doubleThrow",
        (59, 0) => "poisonSnake",
        _ => return,
    };
    stage.cues.push((When::Exit, Command::Buff(name, -1.)));
}

// Lv 10 reads 700 at the return to idle, then 60000 and 200 on the
// following update. Only the presence of the attachments is modeled.
pub(super) fn provoke(w: &World, t: &Track, out: &mut Vec<Command>) {
    let mut effects = Vec::new();
    for (i, target) in w.targets().iter().enumerate() {
        let dx = target.pose.x - t.pose.x;
        let dy = target.pose.y - t.pose.y;
        if target.hp > 0 && dx.hypot(dy) <= 700. {
            effects.push(Command::Status(i, "provoke", 60000.));
        }
    }
    effects.push(Command::Buff("provoke", 60000.));
    out.push(Command::Schedule(w.now() + 4., effects));
}

pub(crate) fn attack(w: &World) -> Option<InputAction> {
    if w.active().is_some() || w.actor().gait != Gait::Idle || w.actor().pose.z != 0. {
        return None;
    }
    if let Some(snake) = w.buffs().get("poisonSnake") {
        let stages = (1..=3)
            .map(|i| {
                Stage::new(format!(
                    "character/fighter/animation/poisonsnakeattack0{i}_body.ani"
                ))
                .named("brawlerBasic")
                .manual_media()
                .rate(1.722)
                .strike(Strike::new(70 + i, "").pause(10.))
            })
            .collect();
        let mut plan = Plan::new(snake.origin.request, "poisonSnakeCombo", 1.722, stages);
        plan.free = true;
        return Some(InputAction::Play(plan));
    }
    // The same X sequence follows either buff. Double Throw does not
    // double the punches, nor change the source of attack_ep to 43.
    let mut r = w
        .buffs()
        .get("enchantPoison")
        .or_else(|| w.buffs().get("doubleThrow"))
        .map(|buff| buff.origin.request)
        .or_else(|| {
            matches!(w.selection().key.id, 52 | 76 | 104 | 106 | 130).then_some(w.selection())
        })?;
    if matches!(r.key.id, 52 | 76 | 104 | 106 | 130) {
        r.key.id = 0;
        r.level = 0;
        r.variant = 0;
    }
    let stages = (1..=3)
        .map(|i| {
            Stage::new(format!("character/fighter/animation/attack{i}.ani"))
                .manual_media()
                .named("brawlerBasic")
                .rate(1.722)
                .strike(Strike::new(format!("attackInfo{i}"), "").pause(70.))
        })
        .collect();
    let mut plan = Plan::new(r, "brawlerBasic", 1.722, stages);
    plan.free = true;
    Some(InputAction::Play(plan))
}

pub(super) fn sting(w: &World, plan: &mut Plan) {
    // Pounce enables cancellation on the first frame of End, including
    // during the 50 ms contact stop. The new input can reverse the pin.
    plan.interrupt = w.active().is_some_and(|t| t.skill() == 130 && t.index == 2);
    if w.has("poisonSnake") {
        let dir = "passiveobject/character/fighter/animation/hiddensting/lv95poisonspirit";
        let mut floor = Effect::new(format!("{dir}/hiddenstingbottom_00.ani")).rate(1.53);
        floor.life = Some(300.);
        let spirit = Spawn::new(109064732, "")
            .path(format!("{dir}/hiddenstingfront_01.ani"))
            .at(0., 1., 0.)
            .rate(1.53)
            .life(745.)
            .strike(
                Strike::new(
                    "passiveobject/character/fighter/attackinfo/poisonspirit.atk",
                    "",
                )
                .pause(10.),
            )
            .on(When::Time(112.), floor);
        plan.stages[0] =
            Stage::new("character/fighter/animation/hiddensting_poisonspirit_body.ani")
                .rate(1.53)
                .manual_media()
                .at(4., spirit);
    } else {
        // The pin follows the hand through its 70 ms hit stop. With no
        // contact its own 490 ms ANI ends together with the body.
        for (_, command) in &mut plan.stages[0].cues {
            if let Command::Effect(pin) = command {
                pin.life = None;
                pin.bound = true;
            }
        }
    }
}

pub(super) fn web(w: &World, r: Request, plan: &mut Plan) -> Result<(), &'static str> {
    let [_, release] = plan.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    plan.interrupt = w
        .active()
        .is_some_and(|t| t.stage.name == "brawlerBasic" && t.index == 0 && t.frame == 1);
    if r.variant == 1 || r.variant == 0 && w.held("down") {
        let net = if r.variant == 1 {
            "throwwebvp01web_00_back"
        } else {
            *release = Stage::new("character/fighter/animation/throwweb_throw.ani")
                .manual_media()
                .rate(1.7)
                .ms(241.);
            "ring_back_normal"
        };
        let mut strike = Strike::new(
            "passiveobject/character/fighter/attackinfo/throwweblongtype.atk",
            "",
        )
        .pause(0.);
        strike.scale = 1.05;
        let mut obj = Spawn::new(25236, "")
            .path(format!(
                "passiveobject/character/fighter/animation/throwweblongtype/{net}.ani"
            ))
            .strike(strike);
        obj.stage.duration = Some(945.);
        release.cues.push((When::Time(47.), obj.into()));
    } else {
        // The ANI owns the expansion: five volumes for normal and up to
        // ten for VP2. Scaling the sprite too would move the caster.
        let mut strike = Strike::new("22", "").pause(50.);
        strike.scale = if r.variant == 2 { 1. } else { 1.05 };
        release.strike = Some(strike);
    }
    Ok(())
}

pub(super) fn basic_event(t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    let can_chain = if t.skill() == 59 {
        matches!((t.index, t.frame), (0, 7..) | (1, 6..))
    } else {
        matches!((t.index, t.frame), (0, 1) | (1, 3))
    };
    match signal {
        Signal::Enter => out.push(Command::Local("chainBasic", 0.)),
        Signal::Button("X") if can_chain && t.freeze <= 0. => {
            out.extend([Command::Local("chainBasic", 1.), Command::Next]);
        }
        Signal::Exit if t.value("chainBasic") == 0. => out.push(Command::StopAfter),
        _ => {}
    }
}

pub(super) fn normalize(skill: u32, cast: &mut Cast) -> Result<(), &'static str> {
    if skill == 130 {
        let [_, _, end] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        // Slot 146 is installed on the dash, but settles along the
        // traversed line when End begins. The body ANI has no boxes.
        end.ms = Some(242.);
        end.attacks.push(Attack {
            slot: "146".into(),
            at: 6.,
            end: Some(16.),
            pause: 50.,
            stagger: Some(1.),
            area: Some([-250., -24., 0., 250., 48., 100.]),
            ..Default::default()
        });
    }
    if skill == 126 {
        return painkiller::normalize(cast);
    }
    if skill == 114 {
        let [_, _, burst] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        // The first three flashes appear twice at the transition. Keep
        // one registration plus the frame-zero clips from the body ANI.
        burst.fx.retain(|fx| {
            fx.at < 2.
                || fx.motion.ends_with("up_00.ani")
                || fx.motion.ends_with("down_00.ani")
                || fx.motion.ends_with("crack_01.ani")
        });
    }
    if skill == 76 {
        return mines::normalize(cast);
    }
    if skill == 75 {
        let [phase] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        let [sting] = phase.attacks.as_mut_slice() else {
            return Err("invalidRule");
        };
        if sting.slot != "23" {
            return Err("invalidRule");
        }
        sting.windows.clear();
        sting.at = 0.;
        sting.end = None;
        sting.pause = 70.;
        phase.ms = None;
    }
    if skill == 64 {
        let [_, throw, fall, land] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        let [cloud] = throw.objects.as_mut_slice() else {
            return Err("invalidRule");
        };
        if cloud.id != 109122681 {
            return Err("invalidRule");
        }
        throw.z = None;
        fall.frame = 12;
        land.frame = 13;
        // Still looping 12.79 s after creation in the longer jump captures.
        // This is a preview bound, not an observed detonation.
        cloud.layer.ms = Some(12820.);
        for layer in &mut cloud.fx {
            if layer.motion.contains("/mistarea/poisonmistloop") {
                layer.repeat_clip = true;
                layer.ms = Some(12820. - layer.at);
            }
        }
    }
    if skill == 60 {
        let [swing] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        let ([hit], [pieces]) = (swing.attacks.as_mut_slice(), swing.objects.as_mut_slice()) else {
            return Err("invalidRule");
        };
        if hit.slot != "17" || pieces.id != 21013 || swing.fx.len() != 1 {
            return Err("invalidRule");
        }
        swing.ms = None;
        hit.at = 0.;
        hit.area = None;
        hit.end = None;
        hit.pause = 300.;
        pieces.layer.at = 0.;
        // The dust starts on the fragments' clock while the hand is frozen.
        let mut dust = swing.fx.remove(0);
        dust.at = 200.;
        dust.pos = [0.; 3];
        pieces.fx.push(dust);
    }
    if skill == 59 {
        let free = cast.empty.take().ok_or("invalidRule")?;
        cast.stages = free.stages;
        let [start] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        let [burst] = start.attacks.as_mut_slice() else {
            return Err("invalidRule");
        };
        if burst.slot != "83" {
            return Err("invalidRule");
        }
        burst.pause = 50.;
    }
    if skill == 14 {
        let free = cast.empty.take().ok_or("invalidRule")?;
        let [mut start, mut miss]: [Phase; 2] =
            free.stages.try_into().map_err(|_| "invalidRule")?;
        let [_, slide, ..] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        let [grab] = start.attacks.as_mut_slice() else {
            return Err("invalidRule");
        };
        if grab.slot != "112" || slide.fx.len() != 4 {
            return Err("invalidRule");
        }
        grab.single = true;
        grab.pause = 70.;
        // The body ANI supplies MountStart and the first pair of MountEnd
        // layers. The second pair is created after arriving at the victim.
        start.fx.clear();
        slide.fx.drain(..2);
        slide.travel.clear();
        cast.stages[0] = start;
        for phase in &mut cast.stages[1..] {
            phase.when = Gate::Hit;
        }
        miss.when = Gate::Miss;
        cast.stages.push(miss);
    }
    if skill == 13 {
        let [_, release] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        if release.objects.len() != 2 {
            return Err("invalidRule");
        }
        for sand in &mut release.objects {
            let [strike] = sand.attacks.as_mut_slice() else {
                return Err("invalidRule");
            };
            if sand.id != 21004 || strike.windows.len() != 4 {
                return Err("invalidRule");
            }
            // Both captured timelines include a 20 ms first-frame stop.
            // Restore the free windows so a late contact pauses its own frame.
            sand.layer.ms = Some(367.);
            strike.end = sand.layer.ms;
            strike.pause = 20.;
            for (at, _) in strike.windows.iter_mut().skip(1) {
                *at -= strike.pause;
            }
        }
    }
    if matches!(skill, 3 | 99) {
        let [attempt] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        let ([hand], [blast]) = (
            attempt.attacks.as_mut_slice(),
            attempt.objects.as_mut_slice(),
        ) else {
            return Err("invalidRule");
        };
        let (slot, object) = if skill == 99 {
            ("145", 21046)
        } else {
            ("13", 109121795)
        };
        if hand.slot != slot || blast.id != object {
            return Err("invalidRule");
        }
        // Use the full animation on a miss and its own boxes on frames 1–3.
        attempt.ms = None;
        hand.area = None;
        hand.at = 0.;
        hand.end = None;
        hand.single = true;
        hand.pause = 70.;
        blast.layer.on_hit = true;
        if skill == 99 {
            // The EX explosion is a separate area hit 120 ms after
            // release, including bystanders. Keep its own back layer.
            return Ok(());
        }
        blast.layer.ms = Some(960.);
        // ExplosionFront already creates this draw-only child.
        blast
            .fx
            .retain(|layer| !layer.motion.ends_with("/explosionback.ani"));
    }
    Ok(())
}

pub(super) fn shatter(w: &World, t: &Track, phase: &Phase, i: usize, out: &mut Vec<Command>) {
    let mut pieces = phase.objects[0].spawn(w, 0, 0, Some(i), false);
    // The shard burst is centered in the intersection, even on a glancing
    // hit. Keep the imported anchor if a swept hit has no current overlap.
    let target = &w.targets()[i];
    let p = target.pose;
    let b = bounds(target.hurt(), VolumeOrigin::new(p.x, p.y, p.z, 1));
    if let Some(a) = dnf_sim::world::attack_bounds(t)
        .into_iter()
        .find(|a| dnf_sim::control::overlaps(*a, b))
    {
        let mid = |j: usize| ((a[j].max(b[j]) + a[j + 3].min(b[j + 3])) / 2.).floor();
        pieces.offset = [
            (mid(0) - t.pose.x) * f64::from(t.pose.dir),
            mid(1) - t.pose.y,
            mid(2) - t.pose.z,
        ];
    }
    out.push(pieces.into());
}

pub(super) fn snake_cave(w: &World, plan: &mut Plan) -> Result<(), &'static str> {
    if !w
        .active()
        .is_some_and(|t| t.stage.name == "airWalkJump" && t.pose.z > 0.)
    {
        return Ok(());
    }
    plan.interrupt = true;
    plan.air = true;
    let ready = "character/fighter/animation/snakecavereadyair2_body.ani";
    let dive = "character/fighter/animation/snakecavereadyair3_body.ani";
    for (name, ms) in [(ready, 298.), (dive, 59.)] {
        w.library()
            .timed_motion(plan.request.key, name, 1.722, Some(ms))
            .ok_or("missingMotion")?;
    }
    let intro = &mut plan.stages[0];
    intro.motion = ready.into();
    intro.duration = Some(298.);
    intro
        .cues
        .retain(|(_, op)| !matches!(op, Command::Effect(_)));
    let flash =
        Effect::new("character/fighter/effect/animation/poisonsnake/snakecavereadyair1_12.ani")
            .depth(2);
    intro.cues.push((When::Time(36.), Command::Effect(flash)));
    let drop = &mut plan.stages[1];
    drop.motion = dive.into();
    drop.duration = Some(59.);
    drop.travel = Travel::Linear(30.);
    drop.arc = Some((0., 0.));
    Ok(())
}

pub(super) fn airborne_mist(w: &World, plan: &mut Plan) {
    if !w
        .active()
        .is_some_and(|a| a.skill() == 0 && a.stage.name == "airWalkJump" && a.pose.z > 0.)
    {
        return;
    }
    plan.interrupt = true;
    plan.air = true;
    plan.stages.remove(0);
    let z = w.actor().pose.z;
    for (_, command) in &mut plan.stages[0].cues {
        if let Command::Spawn(obj) = command {
            obj.offset[2] = -z;
        }
    }
    // The descent starts at rest at the current jump height. Keep the
    // original frame clock, changing only the time until ground contact.
    plan.stages[1].name = "airMistFall".into();
    plan.stages[2].travel = Travel::Linear(0.);
}

pub(super) fn mist_fall(t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    use crate::fighter::jump::{GRAVITY, height};
    let start = t.frame_start(12);
    match signal {
        Signal::Enter => out.push(Command::Limit(
            start + (2. * t.from.z / GRAVITY).sqrt() * 1000.,
        )),
        Signal::Travel => {
            let z = height(t.from.z, 0., (t.elapsed - start).max(0.) / 1000.);
            out.push(Command::Position([t.from.x, t.from.y, z]));
        }
        _ => {}
    }
}

pub(super) fn poison_explosion(t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    match (t.index, signal) {
        (1, Signal::Contact(i)) => {
            // Contact holds frame 5 for 70 ms, then the victim skips the
            // last recovery frame. Misses play that frame without a hold.
            out.push(Command::Limit(t.limit - 70.));
            out.push(Command::Local("poisonVictim", i as f64));
        }
        (2, Signal::Enter) if t.variant() != 2 => {
            let mut kick = Strike::new("97", "").pause(50.);
            kick.direct = Some(t.value("poisonVictim") as usize);
            out.push(Command::Install(kick));
        }
        _ => {}
    }
}

pub(super) fn mount(w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    match (t.index, signal) {
        (0, Signal::Exit) if let Some(i) = t.last_target => {
            let p = w.targets()[i].pose;
            let dir = if p.x < t.pose.x { -1 } else { 1 };
            out.extend([
                Command::Local("mountX", p.x - 50. * f64::from(dir)),
                Command::Local("mountY", p.y + 1.),
                Command::Local("mountDir", f64::from(dir)),
            ]);
        }
        (1, Signal::Travel | Signal::Exit) => {
            out.push(Command::Position([
                t.value("mountX"),
                t.value("mountY"),
                0.,
            ]));
            out.push(Command::Face(t.value("mountDir") as i32));
        }
        (2..=7, Signal::Button("jump")) if t.variant() == 2 => out.push(Command::Goto(8)),
        _ => {}
    }
}

pub(super) fn grab_explosion(
    w: &World,
    t: &Track,
    s: Signal<'_>,
    phase: &Phase,
    out: &mut Vec<Command>,
) -> bool {
    match s {
        Signal::Contact(_) => {
            out.push(Command::Limit(t.frame_start(4)));
            true
        }
        Signal::Exit if t.skill() == 99 && t.elapsed >= t.limit && t.last_target.is_some() => {
            out.push(phase.objects[0].spawn(w, 0, 0, None, false).into());
            false
        }
        Signal::Exit
            if t.elapsed >= t.limit
                && let Some(target) = t.last_target =>
        {
            // Only the captured target receives the follow-up. The sprite stays
            // relative to the caster even if that target has since moved.
            let mut strike = Strike::new("", "").pause(0.);
            strike.direct = Some(target);
            let mut wave = phase.objects[0].spawn(w, 0, 0, None, false).strike(strike);
            wave.stage.substep_while_idle = true;
            out.push(wave.into());
            false
        }
        _ => false,
    }
}
