//! Hurricane Roll's continuous attraction and steering are independent of
//! the hand-authored contact windows. VP2 has three independent punches.
use super::{Command, Plan, Signal, Stage, Track, World};
use crate::profile::{field, record};

const ACCELERATION: &str = "hurricaneAcceleration";
const WIND: u32 = 302;
const OFFSET: &str = "hurricaneWindOffset";
pub(in crate::live) const FADE: &str = "infighterHurricaneFade";

pub(super) fn prepare(plan: &mut Plan) {
    if plan.request.variant == 1 {
        plan.cost.charges = 2;
        plan.cost.cooldown = 6000.;
    }
    // WindFront, WindBack and WindBottom all carry LOOP=1. The wave
    // and smoke at the same marker are one-shots with their own tails.
    for (_, op) in &mut plan.stages[0].cues {
        if let Command::Effect(e) = op
            && let Some((_, name)) = e.name.rsplit_once("/athurricanerollarea")
            && matches!(name, "front_00.ani" | "back_00.ani" | "bottom_00.ani")
        {
            e.hold_last = true;
            e.group = Some(WIND);
        }
    }
}

pub(in crate::live) fn fade(t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if s == Signal::Update {
        let alpha = (255. * (t.limit - t.elapsed) / t.limit) as u8;
        out.push(Command::LayerAlpha(WIND, alpha));
    }
}

fn end_area(t: &Track, out: &mut Vec<Command>) {
    if t.value(OFFSET) == 0. {
        return;
    }
    // C13, MISS35, C03/C19, MISS37 and K94: the vortex fades over
    // about 300 world ms from the uppercut, including on an early C.
    // Keep the last world anchor after an interrupt. Each charge has
    // its own cast, so an old tail cannot clear the next vortex.
    out.extend([
        Command::Local(OFFSET, 0.),
        Stage::timer(FADE, 300.)
            .exit(Command::ClearLayers(Some(WIND)))
            .timeline(),
    ]);
}

pub(super) fn speed_bonus(t: &Track) -> f64 {
    if t.skill() == 302 && t.variant() != 2 && t.index == 1 {
        t.value(ACCELERATION)
    } else {
        0.
    }
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.variant() == 2 {
        if let Signal::Contact(i) = s {
            // The close punch shares one ATK stop with its caster. The
            // detached wind cannot stop a later pose or a different cast.
            if matches!(t.object, Some(109137758..=109137760)) && t.pose.x == t.from.x {
                out.push(Command::PauseCaster);
            }
            if w.targets()[i].grabbable() {
                out.push(Command::Status(i, "overpower", 1000.));
            }
        }
        return;
    }
    match (t.index, s) {
        (0, Signal::Frame(frame)) => {
            if let Some(&[dx, _, _]) = t.marker(frame, "create area effect") {
                out.push(Command::Local(OFFSET, dx));
            }
        }
        (2, Signal::Frame(frame)) if t.marker(frame, "end area effect").is_some() => {
            end_area(t, out)
        }
        (_, Signal::Interrupt) | (2, Signal::Exit) => end_area(t, out),
        // K05/K06 at +615 ms: plain C goes to the uppercut. Leave ↓+C
        // to the independent BackStep cost and eligibility checks.
        (0 | 1, Signal::Button("jump")) if !w.held("down") => out.push(Command::Goto(2)),
        // K47 Gpress2 at +134 ms ends at the regular time. The first
        // extra press in the loop is enough for Gpress3 and multiG.
        // Store a rate, not an end timestamp. A later tap cannot stack
        // another bonus or extend the effect into the uppercut.
        (1, Signal::Button("A" | "X")) => {
            let rate = repeated_rate(t);
            out.push(Command::Local(
                ACCELERATION,
                rate.max(t.value(ACCELERATION)),
            ));
        }
        (1, Signal::Travel) => {
            // The first sample establishes direction.
            let steering = w.x_axis() != 0 || w.y_axis() != 0;
            if steering != (t.value("hurricaneSteering") != 0.) {
                out.push(Command::Local(
                    "hurricaneSteering",
                    if steering { 1. } else { 0. },
                ));
                return;
            }
            // K95/96 and K149/150 keep steering on the held last cel.
            // Stop when the next full step would enter the uppercut.
            let next = t.elapsed + w.dt() * (1. + super::clock_bonus(w, t));
            if !steering || next >= t.limit {
                return;
            }
            // K96/K97: the title moves relative to the same pillar at
            // 185.43 and 84.15 units/s. K95 enters released at 194.45.
            // The 110:50 direction weights share the walking bonus. A
            // faster barrage shortens the time available for steering.
            let pace = super::passive::walk_speed(w) * (1.684 / 190.);
            let seconds = pace * w.dt() / 1000.;
            out.extend([
                Command::Move([
                    f64::from(w.x_axis() * t.pose.dir) * 110. * seconds,
                    f64::from(w.y_axis()) * 50. * seconds,
                    0.,
                ]),
                Command::Rebase,
            ]);
        }
        // start attraction on frame 4, end attraction on finish frame 3.
        (0, Signal::Update) if t.frame >= 4 => attract(w, t, out),
        (1, Signal::Update) => {
            let mut p = t.pose;
            p.x += t.value(OFFSET) * f64::from(p.dir);
            out.push(Command::PlaceLayers(WIND, p));
            attract(w, t, out);
        }
        (2, Signal::Update) if t.frame < 3 => attract(w, t, out),
        _ => {}
    }
}

fn repeated_rate(t: &Track) -> f64 {
    let limit = field(record(t.request().key), 1) / 100.;
    // K40/K41 and K47: the regular and released 30-cel loops have
    // different early speeds. K48/K50 late presses narrow the remaining
    // rates to ~42% around cel 12 and ~20% from cel 15. The precise
    // edges are estimates between sampled cels. VP1 has only ten cels.
    let measured = match t.frame {
        0..=9 if t.value(super::tension::ON_ENTRY) == 0. => 0.65,
        0..=9 => limit,
        10..=14 => 0.42,
        _ => 0.21,
    };
    measured.min(limit)
}

fn attract(w: &World, t: &Track, out: &mut Vec<Command>) {
    // The start ANI places the vortex 80 px ahead of the caster. VP1
    // changes static[2] by +50% and static[3] by +100%.
    let x = t.pose.x + 80. * f64::from(t.pose.dir);
    let (radius, speed) = if t.variant() == 1 {
        (480., 700.)
    } else {
        (320., 350.)
    };
    for (i, target) in w.targets().iter().enumerate() {
        if !target.grabbable() {
            continue;
        }
        let p = target.pose;
        let dx = x - p.x;
        let dy = t.pose.y - p.y;
        let distance = dx.hypot(dy);
        if distance > 0. && distance <= radius {
            let f = (speed * w.dt() / 1000. / distance).min(1.);
            out.push(Command::PullTarget(i, [p.x + f * dx, p.y + f * dy, p.z]));
        }
    }
}
