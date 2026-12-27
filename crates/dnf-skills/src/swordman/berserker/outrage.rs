use super::*;
use crate::profile::*;
use dnf_sim::Pose;

// The ordinary heavy-sword cast has roughly 12 native updates between
// 50 ms vents. Keep the recorded update streams and the linked blast intact.
const UPDATE_MS: f64 = 1000. / 240.;

fn substeps(w: &World, r: Request) -> bool {
    r.variant == 0
        && !r.linked
        && w.actor().weapon == "heavy"
        && !w.custom_steps()
        && w.base_step() > 5.
}

pub(super) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    let speed = rate(w, r.key);
    let raw = w.library().motion(r.key, "68", 1.).ok_or("missingMotion")?;
    let frame = raw
        .markers
        .iter()
        .find(|m| m.tag == "create shockwave")
        .ok_or("missingMarker")?
        .frame as usize;
    let flight = (raw.frame_start(frame) / speed).trunc();
    let mut ready = Stage::new(67).whole();
    let mut slash = Stage::new(68)
        .whole()
        .hit(if r.variant == 1 { 207 } else { 55 }, 1)
        .enter(Command::Local("flight", flight))
        .enter(Command::Local("impact", frame as f64));
    if substeps(w, r) {
        // Keep at least one sample per unit of nominal horizontal travel.
        let distance = field(record(r.key), 0).max(1.);
        slash.contact_interval = (flight / distance).min(UPDATE_MS);
    }
    if r.variant == 2 {
        ready = ready.invincible();
        slash = slash.invincible();
    }
    Ok(vec![ready, slash])
}
fn attack(w: &World, r: Request, id: u32, key: u32, center: Pose) -> Spawn {
    let vp = r.variant == 1;
    let scale = field(record(r.key), 4) / 100. * if vp { 1.4 } else { 1. };
    let mut obj = Spawn::new(id, key).from(center).scale(scale);
    if vp && let Some(path) = w.library().object_attack(id, 1) {
        obj = obj.strike(Strike::new(path, key));
    }
    if substeps(w, r) {
        // The floor's 728 ms timer can outlast the actor on a miss.
        obj.stage.substep_while_idle = true;
        obj.stage.contact_interval = UPDATE_MS;
    }
    obj.depth = -3;
    obj
}
fn eruption(w: &World, r: Request, center: Pose) -> Command {
    let count = field(record(r.key), 3) as u32;
    let duration = w
        .library()
        .object_motion(20044, 0)
        .and_then(|path| w.library().motion(r.key, path, 1.))
        .map_or(0., |m| m.clock.duration_ms);
    let blast = attack(w, r, 20044, 3, center)
        .frame_boxes()
        .pulses(count, (duration / count as f64).trunc())
        .map_hit(|mut s| {
            s.scene_clock = true;
            s.pause(20.)
        });
    if blast.stage.substep_while_idle {
        blast.into()
    } else {
        blast.next_update().into()
    }
}
pub(super) fn crater(w: &World, r: Request, x: f64) -> Vec<Command> {
    let mut center = w.actor().pose;
    center.x += center.dir as f64 * x;
    center.z = 0.;
    let mut out = vec![
        attack(w, r, 20043, 2, center)
            .map_hit(|s| s.pause(50.))
            .into(),
    ];
    if r.variant == 1 {
        out.push(eruption(w, r, center));
    }
    out
}
const VENTS: [(f64, f64); 7] = [
    (25., -14.),
    (-135., 17.),
    (-145., 42.),
    (119., -7.),
    (-69., 66.),
    (87., 37.),
    (11., 92.),
];
fn vent(w: &World, t: &Track, out: &mut Vec<Command>) {
    if t.frame >= 0 && t.freeze <= 0. && t.elapsed + w.dt() >= t.limit {
        return;
    }
    if w.now() < t.value("nextVent") || t.elapsed >= t.limit {
        return;
    }
    let (x, y) = VENTS[t.value("vent") as usize % VENTS.len()];
    let layer = |face, name: &str| {
        let mut e = Effect::new(name)
            .rate(1.)
            .scale(t.scale)
            .at(x * t.pose.dir as f64, y, 0.)
            .depth(if y < 0. { -1 } else { 1 });
        e.face = Some(face);
        Command::from(e)
    };
    let particle = |dir| {
        Command::RandomEffect(
            vec![layer(dir, "bloodexp1_none")],
            vec![layer(dir, "bloodexp2_none")],
        )
    };
    out.extend([
        Command::Local("nextVent", w.now() + field(record(t.request().key), 7)),
        Command::Local("vent", t.value("vent") + 1.),
        Command::RandomEffect(vec![particle(-1)], vec![particle(1)]),
    ]);
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let r = t.request();
    let data = |i| field(record(r.key), i);
    let fine = substeps(w, r);
    if fine && s == Signal::Clock && t.freeze > 0. && t.freeze < w.dt() {
        // Only spend the remaining hit stop. The six blast pulses run on
        // scene time, while the animation and removal clock pause on contact.
        out.extend([Command::ClockAt(t.elapsed - t.freeze), Command::Pause(0.)]);
    }
    match (t.object, s) {
        (None, Signal::Enter) if t.index == 1 => {
            let distance = data(0) * (1. + (w.x_axis() * t.pose.dir) as f64 * data(7) / 100.);
            let limit = t.motion.clock.frames.last().map_or(0., |f| f.start_ms) + data(2);
            out.extend([Command::Limit(limit), Command::Local("distance", distance)]);
        }
        (None, Signal::Travel) if t.index == 1 && t.value("landed") == 0. => {
            let travel = t.value("flight").max(1.);
            let half = (travel / 2.).trunc().max(1.);
            let elapsed = t.elapsed.min(travel);
            let v = (elapsed - half) / half;
            let end = t.frame_start(t.value("impact") as usize);
            let (step_end, previous_x) = if fine {
                (t.elapsed, t.previous.x)
            } else {
                (w.tick_end(), w.tick_origin().x)
            };
            let x = if step_end >= end {
                previous_x
            } else {
                t.from.x + t.pose.dir as f64 * (t.value("distance") * elapsed / travel).trunc()
            };
            let height = data(1) - if r.variant == 2 { 50. } else { 0. };
            let z = if t.elapsed >= end {
                0.
            } else {
                (height * (1. - v * v)).trunc().max(0.)
            };
            out.push(Command::Position([x, t.pose.y, z]));
        }
        (None, Signal::Frame(f)) if t.marker(f, "create shockwave").is_some() => {
            out.push(Command::Local("landed", 1.));
            if fine {
                out.push(Command::Interval(UPDATE_MS));
            }
            out.extend(crater(w, r, 150.));
        }
        (Some(20043), Signal::Clock)
            if r.variant != 1 && t.value("released") == 0. && w.now() - t.start >= data(6) =>
        {
            out.extend([Command::Local("released", 1.), eruption(w, r, t.pose)]);
        }
        (Some(20044), Signal::Clock) => vent(w, t, out),
        (Some(20044), Signal::Contact(i)) if r.variant == 1 => {
            let p = w.targets()[i].pose;
            out.extend([
                Command::Status(i, "immobile", 750.),
                Command::MoveTarget(
                    i,
                    [
                        p.x + (t.pose.x - p.x) * 0.25,
                        p.y + (t.pose.y - p.y) * 0.25,
                        p.z,
                    ],
                ),
            ]);
        }
        _ => {}
    }
}
