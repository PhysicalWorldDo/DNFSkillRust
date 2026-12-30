//! Junk Spin releases four pieces at a time. A batch can touch a given
//! target twice even if the scaled boxes behind the caster also overlap.
use super::*;

pub(in crate::live) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.object == Some(21029) {
        if s != Signal::Update {
            return;
        }
        // All four spawns are in the same actor phase. The last projectile
        // of a set can never be grouped with the next cycle's first one.
        let group = |a: &Track| {
            (
                a.value("livePhase") as usize,
                a.value("liveObject") as usize / 4,
            )
        };
        for i in 0..w.targets().len() {
            let taken = w
                .objects()
                .iter()
                .map(|o| &o.track)
                .filter(|a| {
                    a.origin.cast == t.origin.cast
                        && a.object == t.object
                        && group(a) == group(t)
                        && a.contacts(i) > 0
                })
                .take(2)
                .count();
            if taken == 2 {
                out.push(Command::Remember(i));
            }
        }
        return;
    }
    if t.origin.entity != 0 {
        return;
    }
    let fast = t.variant() == 1;
    let finish = if fast { 5 } else { 8 };
    match s {
        Signal::Button("jump") if t.index < finish => out.push(Command::Goto(finish)),
        Signal::Button("X") if t.index < finish => {
            if !fast {
                out.push(Command::Local("spinBoost", 1.));
            } else {
                out.push(Command::Local("spinBoost", 0.));
            }
        }
        Signal::Clock if t.value("spinBoost") > 0. => {
            // Advance objects and animation on one clock. Independent pieces
            // already in the air retain their own unaccelerated trajectory.
            out.push(Command::ClockAt(t.elapsed + w.dt() * 0.36));
        }
        _ => {}
    }
}
