//! Quantum Bomb VP1. One controller settles ten area hits independently
//! of the nine visible missiles. Moving after release must not drag them.
use super::*;
const DIR: &str = "passiveobject/character/gunner/animation/uraniumbomb/minibomb";

pub(super) fn lock(w: &World, plan: &mut Plan) -> Result<(), &'static str> {
    let actor = w.actor().pose;
    let target = w
        .targets()
        .iter()
        .filter(|b| {
            b.hp > 0 && b.mode != "immune" && (b.pose.x - actor.x) * f64::from(actor.dir) >= 0.
        })
        .min_by(|a, b| {
            let distance = |p: Pose| (p.x - actor.x).hypot(p.y - actor.y);
            distance(a.pose).total_cmp(&distance(b.pose))
        })
        .ok_or("noTarget")?;
    let center = Pose {
        x: target.pose.x,
        y: target.pose.y,
        z: 0.,
        ..actor
    };
    let [_, fire] = plan.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    let mut attached = false;
    for (_, op) in &mut fire.cues {
        let Command::Spawn(b) = op else { continue };
        if !matches!(b.id, 48012 | 109049302) {
            continue;
        }
        b.origin = Some(center);
        b.offset = [0.; 3];
        if b.id == 109049302 {
            // Reproduce one observed scatter pattern about the acquired point.
            for (i, (x, y)) in [
                (-37., 1.),
                (-48., -15.),
                (-59., -24.),
                (-11., -19.),
                (17., 16.),
                (-74., -19.),
                (-112., 14.),
                (-22., -26.),
                (31., -19.),
            ]
            .into_iter()
            .enumerate()
            {
                b.stage.cues.push((
                    When::Time(6. + 75. * i as f64),
                    missile(center, x, y).into(),
                ));
            }
            attached = true;
        }
    }
    attached.then_some(()).ok_or("invalidRule")
}

fn missile(center: Pose, x: f64, y: f64) -> Spawn {
    let mut b = Spawn::new(109049303, "")
        .from(center)
        .at(x - 343., y, 700.)
        .path(format!("{DIR}/missile.ani"))
        .life(2240.)
        .scale(0.5)
        .on(When::Time(840.), Command::Hide)
        .on(
            When::Time(840.),
            Effect::new(format!("{DIR}/middle_exp.ani"))
                .scale(0.75)
                .rate(1.),
        )
        .on(
            When::Time(1040.),
            Effect::new(format!("{DIR}/cloud_dodge.ani"))
                .scale(0.75)
                .rate(1.),
        );
    b.waypoints = vec![
        (0., [0.; 3]),
        (105., [29., 0., -21.]),
        (210., [61., 0., -60.]),
        (315., [98., 0., -120.]),
        (425., [141., 0., -203.]),
        (530., [186., 0., -301.]),
        (635., [235., 0., -418.]),
        (740., [288., 0., -555.]),
        (840., [343., 0., -700.]),
    ];
    b
}
