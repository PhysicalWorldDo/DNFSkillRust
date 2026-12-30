//! The Tempester, not the gunner, owns its gun and missile cues.
use super::*;

pub(in crate::live) fn deploy(
    w: &World,
    r: Request,
    shots: Vec<Command>,
) -> Result<Vec<Command>, &'static str> {
    let crash = r.variant == 2;
    let actor = w.actor().pose;
    let dir = f64::from(actor.dir);
    let distance = |q: Pose| (q.x - actor.x).hypot(q.y - actor.y);
    let target = w
        .targets()
        .iter()
        .filter(|b| b.hp > 0 && b.mode != "immune" && distance(b.pose) < 1200.)
        .min_by(|a, b| distance(a.pose).total_cmp(&distance(b.pose)))
        .map(|b| b.pose);
    let rear = target.is_some_and(|b| (b.x - actor.x) * dir < 0.);
    let (x, y) = target.map_or((80., -10.), |b| ((b.x - actor.x) * dir, b.y - actor.y));
    let at = if crash { 440. } else { 680. };
    let delay = if !crash {
        0.
    } else if rear {
        103.
    } else if target.is_none() {
        50.
    } else {
        0.
    };
    let life = if crash {
        9046. + delay + 405. - at
    } else {
        10600. - at
    };
    let mut unit = deployment(w, r, 60018, life)?.at(100., 10., 0.);
    unit.stage.name = "mechanicTempester".into();
    let z = if !crash {
        110.
    } else if target.is_none() {
        30.
    } else {
        108.
    };
    unit.waypoints = vec![
        (0., [0.; 3]),
        (250., [0., 0., 110.]),
        (if crash { 8400. } else { 300. }, [x - 100., y - 10., z]),
    ];
    let mut gun = 0;
    let mut missile = 0;
    for shot in shots {
        let Command::Schedule(time, mut ops) = shot else {
            return Err("invalidRule");
        };
        let Some(Command::Spawn(mut child)) = ops.pop() else {
            return Err("invalidRule");
        };
        if !ops.is_empty() {
            return Err("invalidRule");
        }
        let mut clock = time - w.now() + delay;
        match child.id {
            22226 if crash => {}
            28000 if !crash => {
                if rear && gun < 7 {
                    clock = if r.variant == 0 { 1930. } else { 987. } + 100. * f64::from(gun);
                }
                gun += 1;
            }
            22225 if !crash => {
                if rear {
                    // A rear shot launches on the original side of the
                    // caster and arcs away before crossing back to the bag.
                    let muzzle = 115. - x;
                    let flight = if missile % 2 == 0 { 670. } else { 650. };
                    child.offset = [muzzle, 10., 102.];
                    child.waypoints = vec![
                        (0., [0.; 3]),
                        (210., [84., -3., 65.]),
                        (465., [65., -7., 99.]),
                        (flight, [58. - muzzle, -10., -78.]),
                    ];
                    if missile < 4 {
                        clock = if r.variant == 0 {
                            [1086., 1236., 3136., 3287.]
                        } else {
                            [2195., 2345., 4550., 4700.]
                        }[missile];
                    }
                    for (when, cmd) in &mut child.stage.cues {
                        if let When::Time(ms) = when {
                            *ms += 20.;
                        }
                        if let Command::Install(hit) = cmd {
                            hit.open += 20.;
                            hit.close += 20.;
                        }
                    }
                }
                missile += 1;
            }
            _ => return Err("invalidRule"),
        }
        if crash || target.is_some() {
            child.origin = None;
            unit = unit.on(When::Time(clock - at), Command::Spawn(child));
        }
    }
    Ok(vec![Command::Schedule(w.now() + at, vec![unit.into()])])
}
