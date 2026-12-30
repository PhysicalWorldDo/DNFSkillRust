//! Male Spitfire. An ammunition cast changes the subsequent X shots.
use super::*;
use dnf_sim::rule::InputAction;
mod black_rose;
mod c4;
mod danger_close;
mod maxwell;
mod overcharge;
mod returned_sniper;
mod smart_grenade;
mod wilderness_storm;

const AMMO: &str = "spitfireAmmo";
const MUSKET: &str = "passiveobject/character/gunner/animation/bulletmusket.ani";
const WAIT: &str =
    "passiveobject/character/gunner/animation/bulletexplosive/bulletexplosive_wait.ani";

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let id = p.request.key.id;
    overcharge::apply(w, p);
    if id == 403 && p.request.variant == 2 {
        return maxwell::load(p);
    }
    if id == 402 {
        return returned_sniper::prepare(w, p);
    }
    if id == 341 {
        return wilderness_storm::prepare(p);
    }
    if id == 340 {
        // The squad's final pose survives the last dummy by another 500 ms.
        for (_, op) in p.stages.iter_mut().flat_map(|stage| &mut stage.cues) {
            if let Command::Spawn(unit) = op
                && unit.id == 109064021
            {
                unit.stage.duration = Some(2605.);
            }
        }
    }
    if id == 118 && p.request.variant != 2 {
        return smart_grenade::prepare(p);
    }
    if id == 116 {
        let Some(bomb) =
            p.stages
                .iter_mut()
                .flat_map(|s| &mut s.cues)
                .find_map(|(_, op)| match op {
                    Command::Spawn(unit) if unit.id == 25710 => Some(unit),
                    _ => None,
                })
        else {
            return Err("invalidRule");
        };
        // Spawn the scorch mark from the landed bomb, long after the
        // character has regained control and can leave the blast site.
        let dir = "passiveobject/character/gunner/animation/supernova";
        let floor = Spawn::new(25711, "")
            .path(format!("{dir}/floorloop/floorloop_floornormal.ani"))
            .rate(1.)
            .scale(0.983146071)
            .life(3890.)
            .on(
                When::Time(3000.),
                Command::ObjectMotion(format!("{dir}/floorend/floorend_floornormal.ani"), 1.),
            )
            .on(When::Time(3000.), Command::Limit(890.));
        bomb.stage.cues.push((When::Time(3196.), floor.into()));
    }
    if id == 115 && p.request.variant != 2 {
        return danger_close::prepare(w, p);
    }
    if id == 109 && p.request.variant == 1 {
        return sniper(w, p);
    }
    if id == 109 {
        p.interrupt |= w
            .active()
            .is_some_and(|t| t.stage.name == "musketWindup" && t.frame >= 1);
    }
    if id == 103 && p.request.variant == 2 {
        // The first overlap is reported but never resolves a damage event.
        for (_, op) in p.stages.iter_mut().flat_map(|s| &mut s.cues) {
            if let Command::Spawn(unit) = op
                && unit.id == 26353
            {
                for (_, cue) in &mut unit.stage.cues {
                    if let Command::Install(hit) = cue
                        && hit.slot.ends_with("/gravitygrenade.atk")
                    {
                        hit.contact_only = true;
                    }
                }
            }
        }
    }
    if id == 77 {
        c4::prepare(w, p)?;
    }
    if id == 70 {
        return black_rose::prepare(p);
    }
    if matches!(id, 56..=58) {
        ranger::grenade::prepare(w, p)?;
    }
    if id == 57 {
        // Refused at 3.29s, accepted at 7.805s despite the catalog's 8s.
        p.cost.cooldown = p.cost.cooldown.min(7800.);
    }
    if matches!(id, 56 | 77) {
        p.interrupt |= w
            .active()
            .is_some_and(|t| t.stage.name == "musketWindup" && t.frame >= 1 && t.freeze <= 0.);
    }
    if id == 48 {
        // All three 26303 objects draw. Only the central shot tests for hits.
        for (_, op) in p.stages.iter_mut().flat_map(|stage| &mut stage.cues) {
            if let Command::Spawn(shot) = op
                && shot.id == 26303
                && shot.offset[1] != 0.
            {
                shot.stage
                    .cues
                    .retain(|(_, op)| !matches!(op, Command::Install(_)));
            }
        }
    }
    if matches!(id, 1 | 2 | 52) {
        let [reload] = p.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        reload
            .cues
            .push((When::Exit, Command::Set(AMMO, id as f64)));
        reload
            .cues
            .push((When::Exit, Command::Set("spitfirePair", 0.)));
    }
    Ok(())
}

fn sniper(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let pos = w.actor().pose;
    let distance = |q: Pose| (q.x - pos.x).hypot(q.y - pos.y);
    let (target, _) = w
        .targets()
        .iter()
        .enumerate()
        .filter(|(_, q)| q.hp > 0 && q.mode != "immune")
        .min_by(|(_, a), (_, b)| distance(a.pose).total_cmp(&distance(b.pose)))
        .ok_or("noTarget")?;
    let [cast] = p.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    let Some((When::Time(at), Command::Spawn(shot))) = cast
        .cues
        .iter_mut()
        .find(|(_, op)| matches!(op,Command::Spawn(b) if b.id==109082145))
    else {
        return Err("invalidRule");
    };
    shot.anchor = Some(target);
    if w.active().is_some_and(|t| t.stage.name == "musketWindup") {
        // While the musket is firing, the target shot has no actor phase.
        p.parallel = true;
        p.autonomous.push(Command::Schedule(
            w.now() + *at,
            vec![Command::Spawn(shot.clone())],
        ));
        p.stages.clear();
    }
    Ok(())
}

pub(crate) fn musket(w: &World) -> Option<InputAction> {
    let ammo = w.var(AMMO) as u32;
    if (ammo == 0 && !matches!(w.selection().key.id, 56 | 77 | 109 | 118 | 402 | 403))
        || w.actor().pose.z > 0.
    {
        return None;
    }
    if let Some(t) = w.active() {
        return matches!(t.skill(), 0 | 77).then_some(InputAction::Ignore);
    }
    let mut r = w.selection();
    r.key.id = 0;
    r.level = 0;
    r.variant = 0;
    let windup = Stage::new("character/gunner/animation/attack1.ani")
        .named("musketWindup")
        .rate(2.31)
        .ms(200. / 2.31)
        .strike(Strike::new(-1, "").pause(70.));
    let pair = w.var("spitfirePair") as usize;
    let mut shot = Stage::new("character/gunner/animation/attack1shootup.ani")
        .rate(1.)
        .ms(298.)
        .on(When::Enter, Command::Add("spitfirePair", 1.));
    shot.first_delay = Some(59.);
    let charged = w.has("overcharge");
    for (index, at) in [59., 96.].into_iter().enumerate() {
        let (strike, velocity) = match ammo {
            1 => (
                Strike::new(-1, "").pause(0.).then(Command::Finish),
                [900., 0., 0.],
            ),
            0 | 2 => (Strike::new(-1, "").pause(50.), [1030., 0., 72.]),
            52 if charged => (Strike::new(-1, "").pause(50.), [1350., 0., 94.]),
            52 => (Strike::new(-1, "").pause(50.), [1545., 0., 108.]),
            _ => return None,
        };
        let mut bullet = Spawn::new(22007, "")
            .path(MUSKET)
            .at(108., 0., 122.)
            .life(match ammo {
                52 if charged => 500.,
                52 => 437.,
                _ => 554.,
            })
            .strike(strike.area([-20., -21., -36., 40., 42., 42.]))
            .on(
                When::Enter,
                Command::Local("scatter", ((2 * pair + index) % 4) as f64),
            );
        bullet.velocity = velocity;
        if ammo == 1 {
            bullet.stage.name = "explosiveMusket".into();
            bullet.stage.cues.push((
                When::Enter,
                Command::Local("element", w.var(overcharge::ELEMENT)),
            ));
        }
        shot = shot.on(When::Time(at), bullet);
    }
    let mut p = Plan::new(r, "spitfireMusket", 1., vec![windup, shot]);
    p.free = true;
    p.weapon_pause = 0.;
    Some(InputAction::Play(p))
}

pub(super) fn event(w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    if t.skill() == 403 {
        maxwell::field(t, signal, out);
        return;
    }
    if t.skill() == 0
        && t.object == Some(22007)
        && let Signal::Contact(i) = signal
    {
        maxwell::trigger(w, t, i, out);
    }
    if t.skill() == 402 {
        returned_sniper::event(w, t, signal, out);
        return;
    }
    if t.skill() == 341 {
        wilderness_storm::event(w, t, signal, out);
        return;
    }
    if t.skill() == 261 && t.origin.entity == 0 && signal == Signal::Update {
        overcharge::select(w, t, out);
        return;
    }
    if t.skill() == 0
        && t.stage.name == "musketWindup"
        && let Signal::Contact(i) = signal
    {
        smart_grenade::trigger(w, i, out);
    }
    if t.skill() == 118 && t.object == Some(25701) && signal == Signal::Update {
        smart_grenade::update(w, t, out);
        return;
    }
    if t.skill() == 115
        && t.object == Some(109130428)
        && let Signal::Contact(i) = signal
    {
        danger_close::repeat(w, i, out);
    }
    if t.skill() == 77 {
        c4::event(w, t, signal, out);
        return;
    }
    if t.skill() == 70 {
        black_rose::event(w, t, signal, out);
        return;
    }
    if t.skill() == 53 && t.object == Some(26306) && signal == Signal::Update {
        napalm_floor(t, out);
        return;
    }
    if t.stage.name != "explosiveMusket" {
        return;
    }
    // One leftward shot broke near x=174 with no enemy contact. A
    // rightward miss expired after 495 px without spawning any bombs.
    let edge = t.pose.dir < 0 && t.pose.x <= 175.;
    if signal == Signal::Update && edge {
        out.push(Command::Finish);
    }
    if signal != Signal::Exit || t.count == 0 && !edge {
        return;
    }
    // The two observed spreads share a central blast and are repeatable
    // for a fixed scenario seed. Each box must intersect independently.
    let offset = match (w.seed() % 2, t.value("scatter") as u32) {
        (0, 0) => [[96., 33., 6.], [146., -7., 10.]],
        (0, 1) => [[50., -25., 3.], [132., 0., 9.]],
        (0, 2) => [[89., -5., 6.], [144., 25., 10.]],
        (0, _) => [[14., -5., 1.], [134., -17., 9.]],
        (_, 0) => [[17., -10., 1.], [90., 10., 6.]],
        (_, 1) => [[81., 26., 5.], [132., -13., 9.]],
        (_, 2) => [[51., 6., 3.], [80., -20., 5.]],
        _ => [[30., -24., 2.], [97., -18., 6.]],
    };
    let mut cluster = Vec::new();
    for (i, [x, y, z]) in [[0.; 3], offset[0], offset[1]].into_iter().enumerate() {
        let at = 4. + 39. * i as f64;
        let tag = overcharge::tag(t.value("element"));
        let mut explosion = Effect::new(format!("passiveobject/character/gunner/animation/bulletexplosive/{tag}/bulletexplosive{tag}boom_00.ani")).scale(0.6).rate(1.).attach();
        explosion.life = Some(600.);
        let mut strike = Strike::new(
            "passiveobject/character/gunner/attackinfo/bulletexplosiveexplosionnew.atk",
            "",
        )
        .pause(0.);
        strike.box6 = Some([-120., -40., -71., 240., 80., 178.]);
        strike.open = at;
        strike.close = at + 70.;
        let blast = Spawn::new(109083396, "")
            .path(WAIT)
            .from(t.pose)
            .at(x, y, if t.count > 0 { z } else { 0. })
            .scale(0.6)
            .life(at + 600.)
            .on(When::Time(at), Command::Hide)
            .on(When::Time(at), explosion)
            .on(When::Time(at), Command::Install(strike));
        cluster.push(blast.into());
    }
    out.push(Command::Schedule(w.now() + 4., cluster));
}

// The animation clock restarts at each transition. The floor's active
// time includes all three clips and excludes each successful 50 ms stop.
fn napalm_floor(t: &Track, out: &mut Vec<Command>) {
    const DIR: &str = "passiveobject/character/gunner/animation/napalmbombrenewal";
    let vp = t.variant() == 2;
    let ms = t.active_ms;
    if ms >= if vp { 2500. } else { 3560. } {
        out.push(Command::Finish);
        return;
    }
    let path = &t.stage.motion;
    if !vp && ms >= 3000. {
        if path.contains("/napalm_floorb_") {
            let ending = path
                .replace("floorb_", "floorc_")
                .replace("normal02", "normal01");
            out.extend([
                Command::Close,
                Command::ObjectMotion(ending, 1.),
                Command::Limit(565.),
            ]);
        }
        return;
    }
    if ms >= if vp { 180. } else { 540. } {
        if path.contains("/napalm_floora_") || path.ends_with("napalmbombvpfloorstart_00.ani") {
            let clip = if vp {
                format!("{DIR}/vp/napalmbombvpfloorloop_21.ani")
            } else {
                path.replace("floora_", "floorb_")
                    .replace("normal01", "normal02")
            };
            out.extend([
                Command::ObjectMotion(clip, 1.),
                Command::Scale(1.2),
                Command::Limit(3560.),
            ]);
        } else if t.elapsed >= t.motion.clock.duration_ms {
            out.push(Command::LoopClip);
        }
    }
    let pulse = t.value("floorPulse");
    if pulse >= if vp { 10. } else { 15. } || ms < 5. + 200. * pulse {
        return;
    }
    // No floor rectangle was exposed. Regular misses at 352 px, VP2
    // reaches that same bag. Keep the area independent of sprite scale.
    let radius = if vp { 396. } else { 264. };
    let field = bounds(
        [-radius, -100., 0., radius * 2., 200., 160.],
        VolumeOrigin::new(t.pose.x, t.pose.y, t.pose.z, t.pose.dir),
    );
    let hit = Strike::new(
        "passiveobject/character/gunner/attackinfo/napalmbomb.atk",
        "",
    )
    .pause(50.);
    out.extend([
        Command::Local("floorPulse", pulse + 1.),
        Command::Install(hit),
        Command::Fields(vec![field]),
    ]);
}
