//! FM-92 Stinger SW. The returning booster can acquire a target
//! behind the caster. Only the locked spread uses an area controller.
use super::*;
const DIR: &str = "passiveobject/character/gunner/animation/fm92stingersw";
const ATK: &str = "passiveobject/character/gunner/attackinfo/fm92stingersw.atk";

pub(super) fn prepare(w: &World, plan: &mut Plan) -> Result<(), &'static str> {
    let [_, fire] = plan.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    let Some(main) = fire.cues.iter_mut().find_map(|(_, op)| match op {
        Command::Spawn(b) if b.id == 109115278 => Some(b),
        _ => None,
    }) else {
        return Err("invalidRule");
    };
    let vp = plan.request.variant;
    let actor = w.actor().pose;
    let dir = f64::from(actor.dir);
    let target = w
        .targets()
        .iter()
        .filter(|b| b.hp > 0 && b.mode != "immune" && (vp == 2 || (b.pose.x - actor.x) * dir >= 0.))
        .min_by(|a, b| {
            let distance = |p: Pose| (p.x - actor.x).hypot(p.y - actor.y);
            distance(a.pose).total_cmp(&distance(b.pose))
        })
        .map(|b| [(b.pose.x - actor.x) * dir, b.pose.y - actor.y]);
    if vp == 2 {
        booster(main, target.unwrap_or([253., -1.]));
        return Ok(());
    }
    let spread = vp == 1;
    let locked = target.is_some();
    let [cx, cy] = target.unwrap_or([320., -1.]);
    let offsets: &[(f64, f64)] = match (spread, locked) {
        (false, true) => &[(0., 0.); 4],
        (false, false) => &[(-64., 32.), (-112., -18.), (64., -32.), (112., 18.)],
        (true, true) => &[
            (77., 22.),
            (-28., 30.),
            (-106., 8.),
            (-77., -22.),
            (28., -30.),
            (106., -8.),
        ],
        (true, false) => &[
            (-44., 35.),
            (-127., 6.),
            (-83., -28.),
            (44., -35.),
            (127., -6.),
            (83., 28.),
        ],
    };
    let name = match (spread, locked) {
        (false, true) => "sub_homming_normal",
        (false, false) => "sub_normal",
        (true, true) => "sub_spread_homming_normal",
        (true, false) => "sub_spread_normal",
    };
    for (i, &(dx, dy)) in offsets.iter().enumerate() {
        let flight = if spread && locked {
            610.
        } else if locked {
            [850., 922., 1017., 1145.][i]
        } else {
            [762., 830., 910., 1030., 1205., 1520.][i]
        };
        let mut b = Spawn::new(109115277, "")
            .from(actor)
            .at(320., -1., 362.)
            .path(format!("{DIR}/{name}.ani"))
            .life(flight + 770.)
            .on(When::Time(flight), Command::Hide)
            .on(
                When::Time(flight),
                Effect::new(format!("{DIR}/expnormal.ani"))
                    .rate(1.)
                    .scale(if spread { 1. } else { 1.2 }),
            );
        // Homing submunitions accelerate towards the destination. The
        // locked six-round volley expands before converging at ground level.
        for j in 0..=12 {
            let u = j as f64 / 12.;
            let turn = if locked {
                if spread { u * u * u } else { u * u }
            } else {
                u
            };
            let radius = if locked {
                u + 4.4 * u * (1. - u)
            } else {
                1. - (1. - u).powi(3)
            };
            let fall = if locked { u * u } else { u * (0.5 + 0.5 * u) };
            b.waypoints.push((
                u * flight,
                [
                    (cx - 320.) * turn + dx * radius,
                    (cy + 1.) * turn + dy * radius,
                    -362. * fall,
                ],
            ));
        }
        if !spread || !locked {
            let impact = Strike::new(ATK, "")
                .area([-43.2, -21.6, 0., 85.2, 43.2, 33.6])
                .pause(0.);
            b.stage
                .cues
                .push((When::Time(flight), Command::Install(impact)));
        }
        main.stage.cues.push((When::Time(308.), b.into()));
    }
    if spread && locked {
        let strike = Strike::new(ATK, "")
            .area([-175., -60., -30., 352., 110., 200.])
            .pulses(6, 35.)
            .pause(0.);
        let area = Spawn::new(109115276, "")
            .from(actor)
            .at(cx, cy, 0.)
            .path(format!("{DIR}/attackbox.ani"))
            .life(302.)
            .strike(strike);
        main.stage.cues.push((When::Time(918.), area.into()));
    }
    Ok(())
}

fn booster(main: &mut Spawn, [x, y]: [f64; 2]) {
    // At 515 ms the same missile relocates above the return trajectory.
    let dx = x - 121.;
    let dy = y + 1.;
    main.waypoints = vec![
        (0., [0.; 3]),
        (202., [132., 0., 132.]),
        (206., [332., 0., 332.]),
        (514., [836., 0., 836.]),
        (515., [dx - 1000., dy, 837.]),
        (581., [dx - 891., dy, 728.]),
        (649., [dx - 560., dy, 397.]),
        (715., [dx, dy, -163.]),
    ];
    main.stage.cues.push((When::Time(202.), Command::Hide));
    for (start, life, name) in [
        (202., 313., "boostermissile_02"),
        (515., 200., "boostermissilereturn_02"),
        (715., 1440., "explosion_08"),
    ] {
        let mut fx = Effect::new(format!("{DIR}/stingercp/{name}.ani")).rate(1.);
        fx.life = Some(life);
        fx.follow = true;
        main.stage.cues.push((When::Time(start), fx.into()));
    }
    let strike = Strike::new("passiveobject/character/gunner/attackinfo/stinger.atk", "")
        .area([-213., -55., -50., 400., 110., 390.])
        .pause(30.);
    main.stage
        .cues
        .push((When::Time(715.), Command::Install(strike)));
}
