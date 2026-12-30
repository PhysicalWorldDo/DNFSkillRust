//! Dark Lunacy. The normal and protective options change Louise's
//! attacks. The independent sky only belongs to the meteor option.
use super::*;

const FX: &str = "character/mage/effect/animation/blacklunatic/";
const SKY: &str = "passiveobject/character/mage/animation/blacklunatic/blacklunatic";

// Accumulate fractional HP across ticks even at full health. The two
// independent traces cover the first 12 seconds, including an empty room.
pub(super) fn recover(w: &World, t: &Track, out: &mut Vec<Command>) {
    let start = t.value("lunacyRecovery");
    if start <= 0. {
        return;
    }
    let age = (w.now() - start).clamp(0., 12000.);
    let due = (w.actor().max_hp as f64 * age / 50000.).floor();
    let paid = t.value("lunacyPaid");
    if due > paid {
        out.push(Command::Local("lunacyPaid", due));
        if w.actor().hp > 0 {
            out.push(Command::Hp((due - paid) as i64));
        }
    }
    if age >= 12000. {
        out.push(Command::Local("lunacyRecovery", 0.));
    }
}

fn layer(name: String, life: f64) -> Effect {
    let mut fx = Effect::new(name).rate(1.).attach();
    fx.life = Some(life);
    fx
}

fn place(stage: &mut Stage, at: f64, object: Spawn) {
    stage
        .cues
        .push((When::Enter, Command::Schedule(at, vec![object.into()])));
}

pub(super) fn prepare(w: &World, plan: &mut Plan) -> Result<(), &'static str> {
    let unit = ring::ready_member(w, 46)?;
    let stage = plan.stages.first_mut().ok_or("invalidRule")?;
    let actor = w.actor().pose;
    let target = w
        .targets()
        .iter()
        .find(|b| b.hp > 0 && b.mode != "immune")
        .map(|b| Pose {
            dir: 1,
            z: 0.,
            ..b.pose
        });
    if plan.request.variant == 1 {
        let end = w
            .library()
            .motion(
                plan.request.key,
                &format!("{SKY}cpbackgroundend_00.ani"),
                1.,
            )
            .ok_or("missingMotion")?;
        sky(stage, w.now(), actor, target, end.clock.duration_ms);
        return Ok(());
    }
    // Terminate the outstanding ordinary volley on this one summon.
    let mut ops = vec![Command::Local("action", 6.), Command::Local("lunacy", 1.)];
    if plan.request.variant == 2 {
        ops.push(Command::Local("lunacyRecovery", w.now()));
        ops.push(Command::Local("lunacyPaid", 0.));
    }
    stage
        .cues
        .push((When::Enter, Command::Object(unit.origin.entity, ops)));
    let moon = Pose {
        x: actor.x + if target.is_some() { -100. } else { 100. },
        dir: 1,
        z: 0.,
        ..actor
    };
    place(
        stage,
        w.now() + 11.,
        Spawn::new(109086982, "")
            .from(moon)
            .path(
                "passiveobject/monster/soceress/animation/luis_blacklunatic/darkmoonattack_00.ani",
            )
            .life(1505.)
            .on(
                When::Enter,
                layer(format!("{FX}darkmoonattackbottom_00.ani"), 1505.).depth(2),
            )
            .strike(
                Strike::contact_only()
                    .area([-400., -75., -10., 800., 150., 300.])
                    .window(508., 758.),
            ),
    );
    // Observed first twelve seconds in the stationary room. The different
    // walks and waits are sample rhythms, not a VP speed multiplier.
    let (bursts, breaks, lights): ([(f64, f64); 8], &[f64], _) = if plan.request.variant == 2 {
        (
            [
                (675., 10.),
                (2088., 42.),
                (3497., 74.),
                (5102., 137.),
                (6510., 168.),
                (7926., 200.),
                (9532., 200.),
                (10751., 200.),
            ],
            &[1280., 2890., 5902., 7315., 10143., 11551.],
            [4307., 8735.],
        )
    } else {
        (
            [
                (709., 15.),
                (2315., 80.),
                (3924., 144.),
                (5536., 207.),
                (6949., 176.),
                (8561., 175.),
                (10167., 176.),
                (11774., 176.),
            ],
            &[1509., 3120., 6145., 7752., 10970.],
            [4732., 9369.],
        )
    };
    let rise = if plan.request.variant == 2 { 11. } else { 14. };
    for i in 1..=5 {
        let crack = 3000. * f64::from(i);
        let mut wing = Spawn::new(109086983, "")
            .hide()
            .from(moon)
            .at(0., -10., 0.)
            .life(crack + 1108.)
            .on(
                When::Enter,
                layer(format!("{FX}blacklunaticwing{i}loop_00.ani"), crack),
            )
            .on(
                When::Time(crack),
                layer(format!("{FX}blacklunaticwing{i}crack_00.ani"), 1108.),
            );
        if target.is_some() {
            wing.waypoints.push((0., [0.; 3]));
            for (n, (at, x)) in bursts.iter().enumerate() {
                wing.waypoints
                    .push((at - 459., [*x, 0., if n == 0 { rise } else { 20. }]));
            }
        }
        place(stage, w.now() + 459., wing);
    }
    let Some(q) = target else { return Ok(()) };
    for (n, (at, x)) in bursts.into_iter().enumerate() {
        let p = Pose {
            x: moon.x + x,
            z: if n == 0 { rise } else { 20. },
            ..moon
        };
        spears(stage, w.now() + at, p, q);
    }
    for at in breaks {
        place(
            stage,
            w.now() + at,
            Spawn::new(109086979, "")
                .hide()
                .from(q)
                .life(1420.)
                .on(
                    When::Enter,
                    layer(format!("{FX}moonbrakeattackbottom_00.ani"), 1420.).depth(2),
                )
                .strike(
                    Strike::contact_only()
                        .area([-175., -50., -10., 350., 100., 220.])
                        .window(0., 425.),
                ),
        );
    }
    for at in lights {
        for (j, (dx, dy)) in [(0., 0.), (-29., -29.), (28., -29.), (28., 28.), (-29., 28.)]
            .into_iter()
            .enumerate()
        {
            let delay = (j as f64 * 100.).max(4.);
            let p = Pose {
                x: q.x + dx,
                y: q.y + dy,
                ..q
            };
            place(
                stage,
                w.now() + at,
                Spawn::new(48012, "")
                    .from(p)
                    .path("passiveobject/common/animation/magictargetwarningterrible.ani")
                    .life(delay),
            );
            place(
                stage,
                w.now() + at + delay,
                Spawn::new(109086980, "")
                    .hide()
                    .from(p)
                    .life(1307.)
                    .on(
                        When::Enter,
                        layer(format!("{FX}moonlightattackbottom_00.ani"), 1307.).depth(2),
                    )
                    .strike(
                        Strike::contact_only()
                            .area([-100., -30., -10., 200., 60., 300.])
                            .window(0., 1200.),
                    ),
            );
        }
    }
    Ok(())
}

fn spears(stage: &mut Stage, at: f64, p: Pose, q: Pose) {
    let dir = if q.x < p.x { -1 } else { 1 };
    let side = f64::from(dir);
    let expanded = bounds(
        [-168., -25., -104., 200., 50., 210.],
        VolumeOrigin::new(q.x, q.y + 10., 0., dir),
    );
    for (dx, z) in [(-15., 185.), (-86., 185.), (-86., 114.)] {
        let from = Pose {
            x: p.x + dx * side,
            z: p.z + z,
            dir,
            ..p
        };
        let mut spear = Spawn::new(109083760, "")
            .from(from)
            .hide()
            .life(1840.)
            .strike(
                Strike::contact_only()
                    .area([-136., -25., -104., 170., 50., 210.])
                    .window(935., 1335.),
            )
            .on(When::Time(1035.), Command::Fields(vec![expanded]));
        for j in 0..=5 {
            let f = f64::from(j) / 5.;
            let s = f * f;
            spear.waypoints.push((
                730. + 205. * f,
                [
                    (q.x - from.x) * s * side,
                    (q.y + 10. - from.y) * s,
                    -from.z * s,
                ],
            ));
        }
        place(stage, at, spear);
    }
}

fn sky(stage: &mut Stage, now: f64, actor: Pose, target: Option<Pose>, end: f64) {
    let p = Pose {
        y: actor.y - 5.,
        dir: 1,
        ..actor
    };
    let mut sky = Spawn::new(109117408, "")
        .from(p)
        .hide()
        .life(9345. + end)
        .on(
            When::Enter,
            layer(format!("{SKY}cpbackgroundstart_00.ani"), 1755.).behind(),
        )
        .on(
            When::Time(9345.),
            layer(format!("{SKY}cpbackgroundend_00.ani"), end).behind(),
        );
    for n in 0..6 {
        let at = 1755. + f64::from(n) * 1265.;
        sky = sky.on(
            When::Time(at),
            layer(format!("{SKY}cpbackgroundloop_00.ani"), 1265.).behind(),
        );
        let Some(q) = target else { continue };
        for (j, (dx, dy)) in [(0., 43.), (129., -21.), (-129., -21.)]
            .into_iter()
            .enumerate()
        {
            let delay = j as f64 * 100.;
            let impact = delay + 356.;
            let start = Pose {
                x: q.x - 100. + dx * f64::from(actor.dir),
                y: q.y + dy,
                z: 400.,
                ..q
            };
            let mut rock = Spawn::new(109127721, "")
                .from(start)
                .hide()
                .life(impact + 978.)
                .on(When::Time(delay), layer(format!("{SKY}cp01_00.ani"), 356.))
                .on(
                    When::Time(impact),
                    layer(format!("{SKY}cp02effect_00.ani"), 978.),
                )
                .on(
                    When::Time(impact),
                    layer(format!("{SKY}cp02bottom_00.ani"), 788.).depth(2),
                )
                .strike(
                    Strike::contact_only()
                        .area([-121., -38., -49., 226., 71., 173.])
                        .window(impact, impact + 395.),
                );
            rock.waypoints = vec![(delay, [0.; 3]), (impact, [99., 0., -398.])];
            place(stage, now + 9. + at, rock);
        }
    }
    place(stage, now + 9., sky);
}
