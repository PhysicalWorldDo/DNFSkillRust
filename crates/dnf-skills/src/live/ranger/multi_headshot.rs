//! Multi Headshot. Aiming behind the actor does not change their facing.
use super::*;

fn motion(direction: i32) -> String {
    format!("character/gunner/animation/multiheadshotshoot{direction}.ani")
}
pub(super) fn aim(w: &World, p: &mut Plan) {
    let actor = w.actor().pose;
    if let Some(target) = w.targets().iter().min_by(|a, b| {
        (a.pose.x - actor.x)
            .abs()
            .total_cmp(&(b.pose.x - actor.x).abs())
    }) && (target.pose.x - actor.x) * f64::from(actor.dir) < 0.
    {
        p.stages[0].motion = motion(1);
    }
}

fn direction(w: &World, t: &Track) -> i32 {
    match (w.x_axis() * t.pose.dir, w.y_axis()) {
        (-1, _) => 1,
        (1, _) => 2,
        (_, -1) => 3,
        (_, 1) => 4,
        _ => 0,
    }
}

fn fire(t: &Track, out: &mut Vec<Command>) {
    let last = t.variant() == 1;
    // Directional lines and the last attack are distinct. Only the
    // occupied lane at 100 px and its reverse are measured so far.
    let area = if last {
        [-600., -180., -100., 1200., 360., 200.]
    } else if t.stage.motion.ends_with("shoot1.ani") {
        [-600., -36., -100., 600., 72., 200.]
    } else if t.stage.motion.ends_with("shoot3.ani") {
        [-36., -300., -100., 72., 300., 200.]
    } else if t.stage.motion.ends_with("shoot4.ani") {
        [-36., 0., -100., 72., 300., 200.]
    } else {
        [0., -36., -100., 600., 72., 200.]
    };
    out.push(
        Spawn::new(if last { 22004 } else { 22001 }, "")
            .hide()
            .at(0., 0., 100.)
            .life(8.)
            .strike(Strike::new(-1, "").area(area).pause(0.))
            .into(),
    );
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if matches!(s, Signal::Button("linked" | "Z" | "jump")) {
        out.push(Command::Local("multiAxis", t.value("multiAxis")));
    }
    if s == Signal::Frame(2) && matches!((t.variant(), t.index), (0, 1) | (1, 6) | (2, 0)) {
        fire(t, out);
    }
    if t.variant() != 0 || t.index > 1 {
        return;
    }
    let axis = direction(w, t);
    match s {
        Signal::Enter if t.index == 0 => out.push(Command::Local("multiAxis", axis.into())),
        Signal::Enter => {
            let first = t.value("multiFirst") as i32;
            if first != 0 && first != 2 {
                out.extend([
                    Command::ObjectMotion(motion(first), 1.704),
                    Command::Limit(340.),
                ]);
            }
            out.push(Command::Local("multiCount", 1.));
        }
        Signal::Update if t.value("multiAxis") != f64::from(axis) => {
            out.push(Command::Local("multiAxis", axis.into()));
            // A direction held through the opening pose isn't a new input.
            if axis == 0 || t.elapsed < 125. || t.value("multiCount") >= 5. {
                return;
            }
            if t.index == 0 {
                out.extend([Command::Local("multiFirst", axis.into()), Command::Next]);
            } else {
                out.extend([
                    Command::ObjectMotion(motion(axis), 1.704),
                    Command::Limit(340.),
                    Command::Local("multiCount", t.value("multiCount") + 1.),
                ]);
            }
        }
        _ => {}
    }
}
