//! Male Ranger. Keep attack stops separate from the actor motion clock.
use super::*;
use dnf_sim::rule::InputAction;
mod deadly_approach;
mod fast_draw;
mod gatling;
pub(super) mod grenade;
mod jump_shot;
pub(super) mod land_runner;
mod multi_headshot;
mod scud;
mod seventh_flow;
mod suppressing_fire;
mod triple_tap;
mod walk_shoot;
mod wild_shot;
mod wipe_out;

pub(super) fn normalize(id: u32, cast: &mut Cast) -> Result<(), &'static str> {
    if id == 258 {
        deadly_approach::normalize(cast)?;
    }
    if id == 257 {
        triple_tap::normalize(cast)?;
    }
    if id == 37 {
        let [_, slide] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        let [hit] = slide.attacks.as_mut_slice() else {
            return Err("invalidRule");
        };
        if hit.slot != "26"
            || !slide.motion.ends_with("/highangleslidingattack_body.ani")
            || !matches!(slide.travel.get(2..4),Some([(a,x),(b,y)]) if x==y && b-a>=200.)
        {
            return Err("invalidRule");
        }
        // The recorded slide stood still at the first overlap. Remove
        // those 200 ms from every clock that rides on the actor.
        hit.pause = 200.;
        slide.ms = slide.ms.map(|ms| ms - hit.pause);
        hit.end = hit.end.map(|ms| ms - hit.pause);
        for (at, _) in slide.travel.iter_mut().skip(3) {
            *at -= hit.pause;
        }
        for (at, _) in hit.windows.iter_mut().skip(1) {
            *at -= hit.pause;
        }
        for fx in slide.fx.iter_mut().filter(|fx| fx.at > 200.) {
            fx.at -= hit.pause;
        }
    }
    if id == 12 {
        let [_, fire, cool] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        if fire.objects.len() != 16 || fire.objects.iter().any(|b| b.id != 22200) {
            return Err("invalidRule");
        }
        // The sampled volley is one possible input, not a fixed sequence.
        fire.objects.clear();
        fire.fx.clear();
        cool.fx.clear();
    }
    if id == 7 {
        let [kick] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        let [hit] = kick.attacks.as_mut_slice() else {
            return Err("invalidRule");
        };
        if hit.slot != "3" || !kick.motion.ends_with("/fastknee.ani") {
            return Err("invalidRule");
        }
        kick.ms = None;
        hit.pause = 120.;
        hit.end = hit.end.map(|ms| ms - hit.pause);
        for (at, _) in hit.windows.iter_mut().skip(2) {
            *at -= hit.pause;
        }
    }
    if id == 47 {
        // Both the empty and occupied routes can cancel on LiftShotStart.
        // The opening recoil postpones that point only on a body hit.
        let [ready, _, attack] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        let [hit] = ready.attacks.as_mut_slice() else {
            return Err("invalidRule");
        };
        if hit.slot != "119" {
            return Err("invalidRule");
        }
        hit.pause = 70.;
        ready.ms = ready.ms.map(|ms| ms - hit.pause);
        hit.end = hit.end.map(|ms| ms - hit.pause);
        for (at, _) in hit.windows.iter_mut().skip(1) {
            *at -= hit.pause;
        }
        let [round] = attack.objects.as_mut_slice() else {
            return Err("invalidRule");
        };
        let [bullet] = round.attacks.as_mut_slice() else {
            return Err("invalidRule");
        };
        if round.id != 22001 {
            return Err("invalidRule");
        }
        // The sampled 557 ms path includes a 50 ms projectile stop.
        round.path.clear();
        round.layer.ms = Some(505.);
        bullet.pause = 50.;
        bullet.end = round.layer.ms;
    }
    if id == 6 {
        let [reach, shoot] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        let [floor] = shoot.objects.as_mut_slice() else {
            return Err("invalidRule");
        };
        let [hit] = floor.attacks.as_mut_slice() else {
            return Err("invalidRule");
        };
        if floor.id != 25231 || reach.attacks.len() != 1 || reach.attacks[0].slot != "2" {
            return Err("invalidRule");
        }
        reach.ms = None;
        reach.attacks.clear();
        // The floor has its own 50 ms stop, including on a rear hit.
        floor.layer.ms = Some(426.);
        hit.pause = 50.;
        hit.end = hit.end.map(|ms| ms - hit.pause);
        for (at, _) in hit.windows.iter_mut().skip(1) {
            *at -= hit.pause;
        }
    }
    if id == 20 {
        // The linked Headshot uses this same cast. Only a successful
        // opening strike holds back the projectile and the recovery.
        let [shot] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        let [hit] = shot.attacks.as_mut_slice() else {
            return Err("invalidRule");
        };
        if hit.slot != "46" || !shot.turn {
            return Err("invalidRule");
        }
        hit.pause = 70.;
    }
    if matches!(id, 4 | 14) {
        let [knee] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        let [hit] = knee.attacks.as_mut_slice() else {
            return Err("invalidRule");
        };
        let motion = if id == 4 {
            "/aerialknee.ani"
        } else {
            "/aerialgatlingtry_body.ani"
        };
        if hit.slot != "1" || !knee.motion.ends_with(motion) {
            return Err("invalidRule");
        }
        // The body carries the two boxes at frame 1 and the single
        // box at frame 2. Let them close on frame 3 even after a miss.
        knee.ms = None;
        hit.windows.clear();
        hit.at = 0.;
        hit.end = None;
        hit.pause = 150.;
    }
    if id == 3 {
        let [roll, stand] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        if roll.attacks.len() != 2 || !roll.motion.ends_with("/windmillroll.ani") {
            return Err("invalidRule");
        }
        // Four equal roll frames. Reset the victim set on frame two,
        // allowing each half of the spin to pause independently.
        let frame = 100. / rate(roll.rate);
        roll.ms = None;
        stand.ms = None;
        for (i, hit) in roll.attacks.iter_mut().enumerate() {
            hit.pause = 95.;
            hit.at = 2. * i as f64 * frame;
            hit.end = Some(hit.at + 2. * frame);
            hit.windows.clear();
        }
    }
    Ok(())
}

pub(super) fn prepare(w: &World, plan: &mut Plan) -> Result<(), &'static str> {
    if plan.request.key.id == 257 && w.held("down") {
        triple_tap::aim_low(plan);
    }
    if plan.request.key.id == 72 && plan.request.variant == 2 {
        multi_headshot::aim(w, plan);
    }
    if plan.request.key.id == 60 {
        // Death by Revolver is applied as the cast completes. It has
        // no independent projectile or extra on-hit registration.
        plan.stages[0]
            .cues
            .push((When::Exit, Command::Buff("deathByRevolver", -1.)));
    }
    if plan.request.key.id == 56 {
        grenade::prepare(w, plan)?;
    }
    if plan.request.key.id == 33 {
        plan.stages[0]
            .cues
            .push((When::Exit, Command::Buff("aerialFire", 25000.)));
    }
    if plan.request.key.id == 30 {
        let [_, load] = plan.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        // The level-20 trial reads 32 from SilverBullet column zero.
        load.cues.extend([
            (When::Enter, Command::Buff("silverBullet", -1.)),
            (When::Enter, Command::Set("silverRounds", 32.)),
        ]);
    }
    if plan.request.key.id == 15 {
        plan.stages[0].armor = true;
        plan.stages[0].travel = Travel::Stay;
    }
    if (matches!(plan.request.key.id, 72 | 104 | 258 | 272 | 337 | 338)
        || plan.request.key.id == 15 && plan.request.variant == 1)
        && let Some(t) = w.active()
        && t.stage.name == "rangerBasic"
        && t.frame >= 1
        && t.freeze <= 0.
    {
        plan.interrupt = true;
    }
    if matches!(plan.request.key.id, 13 | 20)
        && let Some(t) = w.active()
    {
        // Both cancels preserve the close hit and suppress only a pending
        // bullet. Western Fire was observed during the low aim.
        let raised = plan.request.key.id == 13 && t.stage.name == "rangerBasic" && t.frame == 2;
        let aiming = t.stage.name == "rangerPistol"
            && w.now() - t.start < 50.
            && (plan.request.key.id == 13 || t.stage.motion.ends_with("/attack1shootdown.ani"));
        if raised || aiming {
            plan.interrupt = true;
        }
    }
    if plan.request.key.id == 9 {
        wild_shot::prepare(w, plan);
    }
    if plan.request.key.id == 3 {
        for stage in &mut plan.stages {
            stage.travel = Travel::Stay;
        }
    }
    if matches!(plan.request.key.id, 3 | 7 | 37 | 47) {
        if let Some(t) = w.active() {
            if plan.request.key.id == 7 && t.skill() == 337 && t.index == 1 && t.elapsed < 37. {
                // The kick interrupts the end pose before the final slide.
                plan.interrupt = true;
            }
            if plan.request.key.id != 37
                && t.skill() == 258
                && t.stage.motion.ends_with("/deadlyapproach_end_body.ani")
            {
                plan.interrupt = true;
                plan.stages[0]
                    .cues
                    .push((When::Enter, Command::Face(-t.pose.dir)));
            }
            if plan.request.key.id == 7
                && t.skill() == 47
                && t.stage.motion.ends_with("/liftshotstart_body.ani")
            {
                plan.interrupt = true;
                plan.stages[0].rate = Some(2.699);
                plan.stages[0].duration = None;
            }
            if plan.request.key.id == 3 && t.skill() == 37 && t.index == 1 && t.count > 0 {
                plan.interrupt = true;
            }
            if matches!(plan.request.key.id, 3 | 37)
                && t.stage.name == "rangerSlide"
                && t.index == 1
                && t.frame == 0
            {
                plan.interrupt = true;
            }
        }
    }
    Ok(())
}

pub(crate) fn input(w: &World, key: &str) -> Option<InputAction> {
    let mut r = w.selection();
    if key == "jump" && w.active().is_none() && w.has("aerialFire") {
        return Some(jump_shot::jump(r));
    }
    if key == "X"
        && w.active()
            .is_some_and(|t| t.skill() == 37 && t.index == 1 && t.count > 0)
    {
        r.key.id = 3;
        r.level = six_profession_catalog().find(r.key)?.level;
        r.variant = 0;
        return Some(InputAction::Cast(r));
    }
    if key != "X" || w.active().is_some() {
        return None;
    }
    let slide = matches!(r.key.id, 3 | 37) && w.actor().gait == dnf_sim::world::Gait::Run;
    let pistol = matches!(
        r.key.id,
        9 | 12 | 13 | 15 | 20 | 30 | 33 | 37 | 60 | 72 | 104 | 127 | 258 | 272 | 337 | 338
    ) || w.has("silverBullet")
        || w.has("deathByRevolver");
    if !slide && (!pistol || w.actor().pose.z > 0.) {
        return None;
    }
    r.key.id = 0;
    r.level = 0;
    r.variant = 0;
    if !slide {
        // Only X inputs received after the barrage has fully ended start
        // a pistol attack. The close-range hit can delay the muzzle flash.
        let windup = Stage::new("character/gunner/animation/attack1.ani")
            .rate(2.789)
            .ms(200. / 2.789)
            .strike(Strike::new(-1, "").pause(70.));
        let mut bullet = Spawn::new(22001, "")
            .path("passiveobject/character/gunner/animation/bulletpistol.ani")
            .at(90., 0., 121.)
            .life(560.)
            .strike(
                Strike::new(-1, "")
                    .area([-12., -16., -36., 25., 32., 40.])
                    .pause(0.)
                    .then(Command::Finish),
            );
        bullet.velocity = [800., 0., 40.];
        let mut shoot = Stage::new("character/gunner/animation/attack1shootup.ani")
            .named("rangerPistol")
            .rate(1.)
            .ms(256.)
            .on(When::Frame(1), bullet);
        shoot.first_delay = Some(50.);
        let mut p = Plan::new(r, "rangerBasic", 1., vec![windup, shoot]);
        p.free = true;
        p.weapon_pause = 0.;
        return Some(InputAction::Play(p));
    }
    let ready = Stage::new("character/gunner/animation/dash.ani")
        .rate(1.704)
        .ms(153.);
    let slide = Stage::new("character/gunner/animation/dashattack.ani")
        .rate(1.704)
        .strike(Strike::new("", "").pause(200.));
    let mut p = Plan::new(r, "rangerSlide", 1.704, vec![ready, slide]);
    p.free = true;
    p.weapon_pause = 0.;
    Some(InputAction::Play(p))
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.skill() == 338 && s == Signal::Button("jump") {
        // The jump press during the opening volley did not cancel it.
        out.push(Command::Face(t.pose.dir));
        return;
    }
    if t.skill() == 337 {
        match s {
            Signal::Button("jump") if t.index == 0 && t.elapsed >= 135. => {
                out.push(Command::Finish)
            }
            Signal::Button("jump" | "linked" | "Z") => out.push(Command::Face(t.pose.dir)),
            Signal::Exit if t.index == 1 && t.elapsed >= t.limit => {
                out.push(Command::Face(-t.pose.dir))
            }
            _ => {}
        }
        return;
    }
    if t.skill() == 272 {
        wipe_out::event(w, t, s, out);
        return;
    }
    if t.skill() == 258 {
        deadly_approach::event(w, t, s, out);
        return;
    }
    if t.skill() == 130 {
        seventh_flow::event(w, t, s, out);
        return;
    }
    if t.skill() == 127 {
        fast_draw::event(w, t, s, out);
        return;
    }
    if t.skill() == 104 {
        suppressing_fire::event(w, t, s, out);
        return;
    }
    if t.skill() == 72 {
        multi_headshot::event(w, t, s, out);
        return;
    }
    if t.skill() == 64 {
        scud::event(w, t, s, out);
        return;
    }
    if matches!((t.skill(), t.index), (47, 2) | (257, 1 | 2)) && s == Signal::Update {
        // Use the current muzzle, including the turn on Deadly Approach's
        // landing, to determine the distance to the practice room wall.
        for op in out.iter_mut() {
            if let Command::Spawn(b) = op
                && b.id == 22001
            {
                let x = t.pose.x + b.offset[0] * f64::from(t.pose.dir);
                let distance = if t.pose.dir > 0 { 1393. - x } else { x - 175. };
                let [yaw, pitch] = w.effect_samples::<2>();
                b.velocity = [900., (yaw - 0.5) * 36., (pitch - 0.5) * 180.];
                b.stage.duration = Some((distance / 0.9).clamp(1., 505.));
                for (_, cue) in &mut b.stage.cues {
                    if let Command::Effect(fx) = cue {
                        fx.bound = true;
                    }
                }
                out.push(Command::ConsumeSamples(2));
                break;
            }
        }
    }
    if t.stage.name == "rangerAir" {
        jump_shot::event(w, t, s, out);
        return;
    }
    if t.stage.name == "rangerPistol" {
        if s == Signal::Frame(1) && w.has("silverBullet") && w.var("silverRounds") > 0. {
            for op in out.iter_mut() {
                if let Command::Spawn(b) = op
                    && b.id == 22001
                {
                    b.stage.name = "rangerSilver".into();
                }
            }
            // Spend the round on discharge, including an empty-room miss.
            // A bullet that was cancelled before this cue spends nothing.
            out.push(Command::Add("silverRounds", -1.));
            if w.var("silverRounds") == 1. {
                out.push(Command::RemoveBuff("silverBullet"));
            }
        }
        const DOWN: &str = "character/gunner/animation/attack1shootdown.ani";
        if s == Signal::Enter && w.held("down") {
            // The low aim has the same 10 s placeholder as the up aim.
            // Enter its last 50 ms, keeping the frame-one bullet cue.
            out.extend([
                Command::ContinueMotion(DOWN.into()),
                Command::ClockAt(9950.),
                Command::Limit(9950. + 256.),
            ]);
        }
        if s == Signal::Frame(1) && t.stage.motion == DOWN {
            for op in out {
                if let Command::Spawn(b) = op
                    && b.id == 22001
                {
                    b.id = 22002;
                    b.offset[2] = 92.;
                    b.velocity[2] = -160.;
                }
            }
        }
        return;
    }
    if t.skill() == 15 {
        walk_shoot::event(w, t, s, out);
        return;
    }
    if t.skill() == 12 {
        gatling::event(w, t, s, out);
        return;
    }
    if t.skill() == 9 {
        wild_shot::event(w, t, s, out);
        return;
    }
    if t.skill() == 6
        && t.index == 0
        && s == Signal::Update
        && t.frame == 1
        && t.value("treadStop") == 0.
    {
        // The reach on frame one can stop the actor, but has no settlement.
        let p = t.pose;
        let hand = bounds(
            [18., -10., 21., 52., 20., 63.],
            VolumeOrigin::new(p.x, p.y, p.z, p.dir),
        );
        if w.targets().iter().any(|b| {
            let q = b.pose;
            b.hp > 0
                && dnf_sim::control::overlaps(
                    hand,
                    bounds(b.hurt(), VolumeOrigin::new(q.x, q.y, q.z, 1)),
                )
        }) {
            out.extend([Command::Local("treadStop", 1.), Command::Pause(50.)]);
        }
    }
    if t.skill() == 3 && s == Signal::Travel {
        out.push(Command::Position([
            t.pose.x + w.x_axis() as f64 * w.dt() * 0.432,
            t.pose.y,
            0.,
        ]));
    }
}
