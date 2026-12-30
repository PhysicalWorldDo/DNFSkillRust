//! Female Grappler. Uppercut uses this branch's measured slide and rate.
use super::*;
mod death_cradle;
mod hurricane;
pub(super) mod leg_suplex;
mod queenly_finale;
pub(super) mod torbellino;
mod wing_driver;

pub(super) fn normalize(skill: u32, cast: &mut Cast) -> Result<(), &'static str> {
    if skill == 117 {
        return queenly_finale::normalize(cast);
    }
    if skill == 116 {
        return wing_driver::normalize(cast);
    }
    if skill == 96 {
        return hurricane::normalize(cast);
    }
    if skill == 87 {
        let [reach, cannon] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        if reach.attacks.len() != 1 || reach.attacks[0].slot != "34" || cannon.objects.len() != 2 {
            return Err("invalidRule");
        }
        reach.attacks.clear();
        reach.ms = Some(262.);
        // The opening grab stop is cleared by the transition. Only the
        // final object holds the body for 50 ms.
        cannon.ms = Some(572.);
    }
    if skill == 86 {
        // Same impact object and hit stop, different jump timing.
        return super::nenmaster::normalize(skill, cast);
    }
    if skill == 5 {
        let [upper] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        let [hand] = upper.attacks.as_mut_slice() else {
            return Err("invalidRule");
        };
        if hand.slot != "1" || !upper.motion.ends_with("/liftupper.ani") {
            return Err("invalidRule");
        }
        // All slide samples follow frame 1's contact stop. The body
        // supplies the actual boxes on frames 1–3, even on a late hit.
        hand.windows.clear();
        hand.at = 0.;
        hand.end = None;
        hand.pause = 110.;
        for (at, _) in upper.travel.iter_mut().skip(1) {
            *at -= hand.pause;
        }
        upper.ms = upper.travel.last().map(|x| x.0);
    }
    if skill == 81 {
        let [punch] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        let [hit] = punch.attacks.as_mut_slice() else {
            return Err("invalidRule");
        };
        if hit.slot != "25" {
            return Err("invalidRule");
        }
        // The three body frames total 360 ms before attack speed.
        // The extra 120 ms in the imported motion is the contact stop.
        punch.ms = None;
        hit.area = None;
        hit.at = 0.;
        hit.end = None;
        hit.pause = 120.;
    }
    if skill == 63 {
        let [attempt, spin, _, _] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        if spin.objects.len() != 13 || !spin.objects.iter().all(|o| o.id == 30582) {
            return Err("invalidRule");
        }
        attempt.ms = Some(500.);
        attempt.attacks.clear();
        spin.attacks.clear();
    }
    if skill == 62 {
        let [attempt, _, rebound, landing] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        attempt.attacks.clear();
        rebound.frame = 6;
        landing.frame = 13;
    }
    if skill == 54 {
        let [_, dash] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        let [hit] = dash.attacks.as_mut_slice() else {
            return Err("invalidRule");
        };
        if hit.slot != "14" {
            return Err("invalidRule");
        }
        // The imported dash already contains a 350 ms freeze. Use the
        // uninterrupted empty-room path, adding the freeze on contact only.
        dash.travel = [
            (0., 0.),
            (37., 30.),
            (89., 66.),
            (138., 98.),
            (188., 127.),
            (238., 152.),
            (288., 172.),
            (338., 190.),
            (387., 203.),
            (462., 216.),
        ]
        .map(|(time, dx)| (time, [dx, 0., 0.]))
        .into();
        dash.ms = Some(462.);
        hit.pause = 350.;
        hit.end = Some(347.);
    }
    if skill == 49 {
        let [attempt, hold, cannon] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        if attempt.attacks.len() != 1 || attempt.attacks[0].slot != "3" || cannon.objects.len() != 2
        {
            return Err("invalidRule");
        }
        // The whiff route is also needed with a bag behind the actor.
        // A failed attempt ends before Hold. An early follow-up reuses
        // the same Grab Cannon phase and the original target.
        attempt.attacks.clear();
        attempt.ms = Some(329.);
        hold.ms = Some(3002.);
        cast.empty = None;
    }
    if skill == 9 {
        let [reach, cannon] = cast.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        if reach.attacks.len() != 1 || reach.attacks[0].slot != "3" || cannon.objects.len() != 4 {
            return Err("invalidRule");
        }
        // A successful reach merely selects the victim. The two 30582
        // objects in Grab Cannon, not the attempt, settle direct hits.
        reach.attacks.clear();
        reach.ms = Some(302.);
    }
    Ok(())
}

fn victim(w: &World, t: &Track, area: [f64; 6]) -> Option<usize> {
    victim_at(w, t.pose, area)
}

fn victim_at(w: &World, p: Pose, area: [f64; 6]) -> Option<usize> {
    let hand = bounds(area, VolumeOrigin::new(p.x, p.y, p.z, p.dir));
    w.targets().iter().position(|b| {
        let q = b.pose;
        b.hp > 0
            && dnf_sim::control::overlaps(
                hand,
                bounds(b.hurt(), VolumeOrigin::new(q.x, q.y, q.z, 1)),
            )
    })
}

pub(super) fn prepare(w: &World, plan: &mut Plan, cast: &Cast) -> Result<(), &'static str> {
    if plan.request.key.id == 117 {
        return queenly_finale::prepare(w, plan);
    }
    if plan.request.key.id == 105 {
        return death_cradle::prepare(w, plan);
    }
    if plan.request.key.id == 96 {
        hurricane::prepare(w, plan);
    }
    if plan.request.key.id == 95 {
        return torbellino::prepare(w, plan);
    }
    if matches!(plan.request.key.id, 88 | 101) {
        // Two paid VP1 casts in the same room. A spare charge must
        // not bypass the single-cast forms' cooldown after switching.
        let id = plan.request.key.id;
        if plan.request.variant == 1 {
            plan.cost.charges = 2;
        } else if w.ready_at(id) == Some(0.)
            && w.last_cast_start(id)
                .is_some_and(|s| w.now() - s < plan.cost.cooldown)
        {
            return Err("cooldown");
        }
    }
    let airborne_follow = w.active().is_some_and(|t| {
        t.pose.z > 0.
            && (t.stage.name == "airWalkJump"
                || t.skill() == 89
                    && t.stage
                        .motion
                        .ends_with("/suplexcyclonegrabcannonfinish_body.ani")
                || t.skill() == 105
                    && t.stage
                        .motion
                        .ends_with("/suplexcycloneexturnheelatk_body.ani"))
    });
    if plan.request.key.id == 116 {
        return wing_driver::prepare(w, plan, cast, airborne_follow);
    }
    if plan.request.key.id == 101 && airborne_follow {
        plan.air = true;
        plan.interrupt = true;
        plan.stages.remove(0);
        for stage in &mut plan.stages {
            stage.name = "airSplash".into();
        }
        return Ok(());
    }
    if plan.request.key.id == 88 {
        // Heights 87, 100 and 158 give roughly 140, 158 and 232 ms.
        // The down input switches to the short, near-vertical route.
        let z = w.actor().pose.z;
        let down = w.held("down");
        let flight = &mut plan.stages[1];
        let (distance, ms) = if down {
            (z * 1.04, z / 0.88)
        } else {
            (
                z * 3.06,
                2. * z / (0.54 + (0.54_f64.powi(2) + 0.0024 * z).sqrt()),
            )
        };
        flight.travel = Travel::Linear(distance.round());
        flight.duration = Some(ms);
        flight.arc = Some((0., 0.));
        plan.keep_facing = false;
    }
    if plan.request.key.id == 62 {
        return leg_suplex::prepare(w, plan);
    }
    if plan.request.key.id == 115 {
        let area = plan.stages[1]
            .cues
            .iter()
            .find_map(|(_, cmd)| match cmd {
                Command::Install(strike) => strike.box6,
                _ => None,
            })
            .ok_or("invalidRule")?;
        if victim_at(w, w.actor().pose, area).is_none() {
            return Err("noTarget");
        }
    }
    if matches!(plan.request.key.id, 54 | 86 | 89 | 101 | 115) {
        if plan.request.key.id == 54 && w.actor().pose.z > 0. {
            return air_tackle(w, plan);
        }
        plan.interrupt = w
            .active()
            .is_some_and(|t| t.stage.name == "grapplerBasic" && t.frame == 1);
    }
    // The skill reads its effect values on return to idle, including
    // when there was no target. No expiration was seen in the samples.
    if plan.request.key.id == 50 {
        plan.stages[0]
            .cues
            .push((When::Exit, Command::Buff("definiteGrab", -1.)));
    }
    if plan.request.key.id == 18 && w.actor().gait == dnf_sim::world::Gait::Run {
        // Dash entry sets speed 640, acceleration -444. The sampled
        // movement multiplier is 1.4, independent of animation speed.
        plan.stages[0].travel = Travel::Slide {
            speed: 640. * 1.4 / plan.rate,
            duration: 640000. / 444.,
        };
    }
    Ok(())
}

fn air_tackle(w: &World, plan: &mut Plan) -> Result<(), &'static str> {
    const READY: &str = "character/fighter/animation/stabletheultimateshouldertackleready_body.ani";
    const DIVE: &str = "character/fighter/animation/stabletheultimateshouldertackleattack_body.ani";
    const FX: &str = "character/fighter/effect/animation/shouldertackle/95lvstabletheultimate/stabletheultimateshouldertackle";
    let z = w.actor().pose.z;
    // Both observed takeoff heights use the same slope and vertical speed.
    let duration = z / 0.61;
    for (motion, ms) in [(READY, 191.), (DIVE, duration)] {
        w.library()
            .timed_motion(plan.request.key, motion, 1.521, Some(ms))
            .ok_or("missingMotion")?;
    }
    let ready = Stage::new(READY)
        .named("airTackle")
        .rate(1.521)
        .ms(191.)
        .manual_media();
    let mut hit = Strike::new(124, "").pause(350.);
    // The initial burst also accepts the fixed bag on the reverse side.
    hit.box6 = Some([-120., -25., -100., 240., 50., 180.]);
    hit.on_hit
        .push(Effect::new("character/fighter/effect/animation/shouldertacklehit.ani").into());
    let mut dive = Stage::new(DIVE)
        .named("airTackle")
        .rate(1.521)
        .manual_media()
        .ms(duration)
        .arc(0., 0.)
        .strike(hit);
    dive.travel = Travel::Linear((z * 7. / 3.).round());
    for suffix in ["effect_00.ani", "attackeffect_00.ani"] {
        dive = dive.enter(Effect::new(format!("{FX}{suffix}")).rate(1.));
    }
    plan.stages = vec![ready, dive];
    plan.interrupt = w.active().is_some_and(|t| t.stage.name == "airWalkJump");
    plan.air = true;
    Ok(())
}

pub(crate) fn attack(w: &World) -> Option<dnf_sim::rule::InputAction> {
    if w.active().is_some()
        || w.actor().gait != dnf_sim::world::Gait::Idle
        || w.actor().pose.z != 0.
    {
        return None;
    }
    let mut r = w
        .buffs()
        .get("definiteGrab")
        .map(|b| b.origin.request)
        .or_else(|| {
            matches!(w.selection().key.id, 54 | 86 | 89 | 101 | 105 | 115 | 117)
                .then_some(w.selection())
        })?;
    r.key.id = 0;
    r.level = 0;
    r.variant = 0;
    let stage = Stage::new("character/fighter/animation/attack1.ani")
        .manual_media()
        .rate(1.521)
        .strike(Strike::new("attackInfo1", "").pause(120.));
    let mut plan = Plan::new(r, "grapplerBasic", 1.521, vec![stage]);
    plan.free = true;
    Some(dnf_sim::rule::InputAction::Play(plan))
}

fn catch_spin(w: &World, t: &Track, out: &mut Vec<Command>) {
    if t.value("caught") != 0. || !(2..=5).contains(&t.frame) {
        return;
    }
    let width = if t.frame == 5 { 200. } else { 270. };
    let area = [-width / 2., -35., 20., width, 70., 70.].map(|d| d * 1.15);
    if let Some(i) = victim(w, t, area) {
        let mut spark =
            Effect::new("character/fighter/effect/animation/jumpsuplex/hit.ani").depth(6);
        spark.target = Some(i);
        spark.offset[2] = 63.;
        out.extend([
            Command::Local("grabVictim", i as f64),
            Command::Local("caught", 1.),
            Command::Effect(spark),
            Command::Pause(120.),
        ]);
    }
}

fn direct_hits(t: &Track, out: &mut [Command]) {
    for op in out {
        if let Command::Spawn(spawn) = op
            && spawn.id == 30582
        {
            let mut hit = Strike::new("", "").pause(0.);
            hit.direct = Some(t.value("grabVictim") as usize);
            spawn.stage.cues.push((When::Enter, Command::Install(hit)));
        }
    }
}

fn typhoon(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match (t.index, s) {
        (0, Signal::Update) if t.elapsed >= 99. && t.elapsed < t.limit => {
            if let Some(i) = victim(w, t, [-20., -35., 20., 140., 70., 70.]) {
                out.extend([Command::Local("grabVictim", i as f64), Command::Next]);
            }
        }
        (0, Signal::Exit) if t.elapsed >= t.limit => out.push(Command::StopAfter),
        (1, Signal::Button("X")) => {
            let old = t.value("typhoonSpeed").max(1.);
            let rate = if old == 1. {
                1.36
            } else {
                (old + 0.12).min(1.60)
            };
            // Re-evaluate only the pending rotation. The elapsed portion
            // of a completed turn must never trigger another settlement.
            let phase = t.elapsed % 500.;
            out.extend([
                Command::Local("typhoonSpeed", rate),
                Command::ClockAt(t.elapsed + phase * (rate / old - 1.)),
            ]);
        }
        (1, Signal::Clock) if t.value("typhoonSpeed") > 1. => {
            out.push(Command::ClockAt(
                t.elapsed + w.dt() * (t.value("typhoonSpeed") - 1.),
            ));
        }
        (1, Signal::Button("A")) => {
            // The 1080 ms follow-up begins the jump immediately, while
            // the already queued 1102 ms strike still belongs to the spin.
            for (when, op) in &t.stage.cues {
                if let When::Time(at) = when
                    && *at > t.elapsed
                    && *at - t.elapsed <= 25.
                    && matches!(op,Command::Spawn(o) if o.id==30582)
                {
                    let mut pulse = vec![op.clone()];
                    direct_hits(t, &mut pulse);
                    out.push(Command::Schedule(w.now() + (*at - t.elapsed), pulse));
                }
            }
            out.push(Command::Next);
        }
        (1 | 3, Signal::Update) => direct_hits(t, out),
        _ => {}
    }
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match (t.skill(), t.index, s) {
        (116, _, Signal::Travel) => wing_driver::travel(w, t, out),
        (117, 0, _) => queenly_finale::event(w, t, s, out),
        (89, 2, Signal::Interrupt)
            if t.variant() == 1 && matches!(t.conclusion, Some("chain" | "follow")) =>
        {
            // An early aerial follow-up releases the pending cannon at
            // the caster's position. Its second frame replaces the later
            // direct pulse. A late follow-up must never fire it again.
            for (when, op) in &t.stage.cues {
                if let (When::Time(at), Command::Spawn(obj)) = (when, op)
                    && obj.id == 109122976
                    && t.elapsed < *at
                {
                    let mut cannon = obj.clone();
                    cannon.offset = [2., 0., 40.];
                    let hit = Strike::new(
                        "passiveobject/character/fighter/attackinfo/suplexcyclonegrabcannon.atk",
                        "",
                    )
                    .pause(50.);
                    cannon
                        .stage
                        .cues
                        .push((When::Time(50.), Command::Install(hit)));
                    cannon.origin = Some(t.pose);
                    out.push(Command::Schedule(
                        w.now() + 7.,
                        vec![Command::Spawn(cannon)],
                    ));
                }
            }
        }
        (105, _, _) => death_cradle::event(w, t, s, out),
        (101, 0, Signal::Travel) if t.stage.name == "airSplash" => {
            if let Some(Command::Position(p)) = out.last_mut() {
                // Airborne entries begin 50 px above the incoming
                // height and converge before the ground impact.
                let start = t.from.z + 50.;
                let apex = 188. + t.from.z * 0.30;
                p[2] = start + (apex - start) * (1. - (1. - t.fraction()).powi(2));
            }
        }
        (101, 1, Signal::Travel) if t.stage.name == "airSplash" => {
            if let Some(Command::Position(p)) = out.last_mut() {
                let descent = t.from.z - p[2];
                p[2] = t.from.z * (1. - descent / 203.).max(0.);
            }
        }
        (101, _, Signal::Update) => {
            for c in out {
                if let Command::Spawn(wave) = c
                    && wave.id == 109120855
                {
                    wave.offset[2] = -t.pose.z;
                }
            }
        }
        (96, _, _) => hurricane::event(w, t, s, out),
        (95, _, _) => torbellino::event(t, s, out),
        (94, 0, Signal::Update)
            if t.variant() == 1
                && t.elapsed >= 115.
                && t.elapsed < 273.
                && t.value("swingStop") == 0. =>
        {
            let x = if t.elapsed < 196. { -100. } else { -130. };
            if victim(w, t, [x, -55., 10., 269., 110., 83.]).is_some() {
                out.extend([Command::Pause(50.), Command::Local("swingStop", 1.)]);
            }
        }
        (94, 1, Signal::Update) if t.variant() != 1 && t.value("impactStop") == 0. => {
            if w.objects().iter().any(|o| {
                o.track.origin.cast == t.origin.cast
                    && o.track.object == Some(109122968)
                    && o.track.count > 0
            }) {
                out.extend([Command::Pause(100.), Command::Local("impactStop", 1.)]);
            }
        }
        (88, 2, Signal::Update) if t.value("impactStop") == 0. => {
            if w.objects().iter().any(|o| {
                o.track.origin.cast == t.origin.cast
                    && o.track.object == Some(109122970)
                    && o.track.count > 0
            }) {
                out.extend([Command::Pause(50.), Command::Local("impactStop", 1.)]);
            }
        }
        (86, 0, Signal::Travel) => {
            // Depth follows the jump's horizontal displacement. The
            // ground path has already resolved X and Z on this update.
            if let Some(Command::Position(p)) = out.last_mut() {
                p[1] = t.from.y + ((p[0] - t.from.x).abs() / 3.).round() * t.value("depthDir");
            }
        }
        (86, 0, Signal::Enter) => out.push(Command::Local("depthDir", w.y_axis() as f64)),
        (63, _, _) => typhoon(w, t, s, out),
        (9 | 49 | 87 | 89, 0, Signal::Update)
            if t.elapsed >= 7. && t.elapsed < t.limit && (t.skill() != 9 || t.elapsed < 197.) =>
        {
            let area = match t.skill() {
                87 => [-46., -25., 0., 126., 50., 70.],
                49 | 89 => [10., -25., 25., 95., 50., 70.],
                _ => [10., -25., 25., 75., 50., 70.],
            };
            if let Some(i) = victim(w, t, area) {
                out.push(Command::Local("grabVictim", i as f64));
                out.push(Command::Next);
            }
        }
        (9 | 49 | 87 | 89, 0, Signal::Exit) if t.elapsed >= t.limit => out.push(Command::StopAfter),
        (49, 1, Signal::Button("A")) => out.push(Command::Next),
        (9 | 62, 1, Signal::Update) | (49 | 89, 2, Signal::Update) => direct_hits(t, out),
        (18, 0, Signal::Update) => catch_spin(w, t, out),
        (18, 0, Signal::Exit) if t.value("caught") == 0. => out.push(Command::StopAfter),
        (18 | 87, 1, Signal::Update) => {
            direct_hits(t, out);
            if out
                .iter()
                .any(|op| matches!(op,Command::Spawn(obj) if obj.id==30582))
            {
                out.push(Command::Pause(50.));
            }
        }
        _ => {}
    }
}
