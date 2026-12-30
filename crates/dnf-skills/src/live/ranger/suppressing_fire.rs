//! Suppressing Fire. The body barrage, its final strike and the VP2
//! projectiles use separate contact clocks.
use super::*;

fn step(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    // Sample each direction once. Even a key released before the
    // muzzle flash completes the short decelerating step.
    match s {
        Signal::Enter => out.extend([
            Command::Local("stepX", w.x_axis().into()),
            Command::Local("stepY", w.y_axis().into()),
        ]),
        // The offset must be in place before the projectile samples its origin.
        Signal::Travel => {
            let ms = t.elapsed.min(if t.index == 2 { 71. } else { 95. });
            let x = ms * (0.886 - 0.00251 * ms);
            let y = ms * (0.330 - 0.000246 * ms);
            out.push(Command::Position([
                t.from.x + x * t.value("stepX"),
                t.from.y + y * t.value("stepY"),
                t.from.z,
            ]));
        }
        _ => {}
    }
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let mobile = t.variant() == 2;
    if s == Signal::Button("jump") && (mobile || t.index == 1) {
        out.push(Command::Finish);
        return;
    }
    if matches!(s, Signal::Button("jump" | "linked" | "Z" | "X")) {
        if !mobile && t.index == 1 && s == Signal::Button("X") && t.rate < 1.704 {
            out.push(Command::Retime(t.frame.max(0) as usize, 1.704));
        } else {
            // A key pressed during the wind-up isn't queued for the loop.
            out.push(Command::Local("suppressRound", t.value("suppressRound")));
        }
        return;
    }
    if mobile {
        step(w, t, s, out);
        return;
    }
    if t.index != 1 || s != Signal::Update {
        return;
    }
    let age = w.now() - t.start;
    let (duration, interval) = if t.rate >= 1.704 {
        (882., 44.)
    } else if t.variant() == 1 {
        (970., 48.)
    } else {
        (1260., 62.)
    };
    if age >= duration {
        out.push(Command::Next);
        return;
    }
    // Slot 28 remains installed across the animation loop. Count
    // scheduled shots, including misses, independently of the ANI.
    out.push(Command::LoopClip);
    let round = t.value("suppressRound") + 1.;
    if round < 20. && age >= round * interval {
        out.extend([Command::Clear, Command::Local("suppressRound", round)]);
    }
}
