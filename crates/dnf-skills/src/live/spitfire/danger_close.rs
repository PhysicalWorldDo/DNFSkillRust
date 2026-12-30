//! Danger Close. The artillery continues after the caster is free to move.
use super::*;
const DIR: &str = "passiveobject/character/gunner/animation/dangerclose";

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let auto = p.request.variant == 1;
    let [cast] = p.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    let mut aim = w.actor().pose;
    if w.x_axis() != 0 {
        aim.dir = w.x_axis();
    }
    let dir = f64::from(aim.dir);
    let distance = |pos: Pose| (pos.x - aim.x).hypot(pos.y - aim.y);
    let target = w
        .targets()
        .iter()
        .filter(|q| q.hp > 0 && q.mode != "immune")
        .min_by(|a, b| distance(a.pose).total_cmp(&distance(b.pose)));
    aim.z = 0.;
    if auto && let Some(target) = target {
        aim.x = target.pose.x;
        aim.y = target.pose.y;
    } else {
        aim.x += dir * if auto { 270. } else { 50. };
        if !auto {
            aim.y += 112. * f64::from(w.y_axis());
        }
    }
    let mut queue = |at: f64, unit: Spawn| {
        cast.cues.push((
            When::Enter,
            Command::Schedule(w.now() + at, vec![unit.from(aim).into()]),
        ));
    };
    if auto {
        let marker = Effect::new("character/gunner/effect/animation/dangerclose/dangertarget.ani")
            .depth(10000)
            .rate(1.)
            .attach();
        queue(
            6.,
            Spawn::new(109072005, "")
                .hide()
                .life(2290.)
                .on(When::Enter, marker),
        );
    }
    queue(
        480.,
        Spawn::new(25675, "").at(0., 0., 700.).hide().life(1815.),
    );
    // Unlocked salvos scatter along a diagonal. A high aim only touches the
    // bag on the first, fourth and fifth shells of the measured sequence.
    let scatter = if auto {
        [0.; 10]
    } else if w.held("up") {
        [6., -22., -22., 7., 15., -16., -25., -11., -21., -13.]
    } else if w.seed() % 2 == 0 {
        [27., -1., 6., -6., 21., -10., 5., 13., -17., 6.]
    } else {
        [-9., -11., -24., -30., 7., 23., -30., 7., -18., -6.]
    };
    let offsets = if auto {
        [270., 152., 204., 110., 240., 156., 202., 134., 270., 188.]
    } else {
        [203., 117., 190., 127., 216., 180., 152., 172., 115., 196.]
    };
    let (bomb, animation, attack) = match overcharge::element(w) {
        "fire" => (25671, "fire", ""),
        "ice" => (25672, "ice", "ice"),
        "light" => (25673, "light", "light"),
        _ => (25674, "", "normal"),
    };
    for (i, offset) in scatter.into_iter().enumerate() {
        let start = 485. + i as f64 * if auto { 200.5 } else { 201.5 };
        let flight = if auto { 205. } else { 804. };
        let dx = offsets[i];
        let mut shell = Spawn::new(25670, "")
            .path(format!("{DIR}/dangershell.ani"))
            .at(dir * offset - dx, offset, 700.)
            .life(flight);
        shell.waypoints = (0..=16)
            .map(|j| {
                let u = f64::from(j) / 16.;
                (flight * u, [dx * u * u, 0., -700. * u * u])
            })
            .collect();
        queue(start, shell);
        let strike = Strike::new(
            format!("passiveobject/character/gunner/attackinfo/dangerclosebomb{attack}.atk"),
            "",
        )
        .pause(50.)
        .window(0., 400.)
        .area([-225., -100., 0., 450., 200., 330.]);
        queue(
            start + flight + 4.,
            Spawn::new(bomb, "")
                .path(format!("{DIR}/dangerboom{animation}_01.ani"))
                .at(dir * offset, offset, 0.)
                .life(960.)
                .strike(strike),
        );
    }
    Ok(())
}

pub(super) fn repeat(w: &World, target: usize, out: &mut Vec<Command>) {
    for delay in [60., 120.] {
        let relay = Spawn::new(30582, "")
            .hide()
            .life(9.)
            .strike(Strike::new(-1, "").pause(0.))
            .lock(target);
        out.push(Command::Schedule(w.now() + delay, vec![relay.into()]));
    }
}
