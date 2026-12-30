//! Scud Genocide has two independent 35-shot runs. Keep the hand and
//! muzzle cues at the end of each motion when reducing the wait to fire.
use super::*;

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let round = match t.index {
        1..=36 => t.index - 1,
        38..=73 => t.index - 38,
        _ => {
            if matches!(s, Signal::Button("X" | "Z" | "linked")) {
                // Input on the opening kick cannot pre-load the guns.
                out.push(Command::Local("scudInput", 0.));
            }
            return;
        }
    };
    match s {
        Signal::Button("linked" | "Z") => out.push(Command::Face(-t.pose.dir)),
        Signal::Button("X") => out.push(Command::Local("scudInput", t.value("scudInput") + 1.)),
        Signal::Enter if round == 0 => out.extend([
            Command::Local("scudInput", 0.),
            Command::Local("scudFast", 0.),
            Command::Local("scudDue", 0.),
        ]),
        Signal::Enter if round >= 5 && t.value("scudInput") > 0. => {
            let presses = t.value("scudInput");
            let due = t.value("scudDue");
            let fast = t.value("scudFast") > 0. || due == 0. && presses >= 2.;
            let gap = if fast {
                28.1
            } else if presses >= 4. {
                29.
            } else if presses >= 2. {
                33.25
            } else {
                36.
            };
            let next = if due == 0. {
                w.now() - 6. + gap
            } else {
                due + gap
            };
            let wait = (next - w.now()).clamp(1., t.limit);
            out.extend([
                Command::ClockAt(t.limit - wait),
                Command::Local("scudDue", next),
                Command::Local("scudFast", if fast { 1. } else { 0. }),
            ]);
        }
        Signal::Update | Signal::Exit => {
            if let Some(pos) = out.iter().find_map(|op| match op {
                Command::Spawn(b) if b.id == 22001 => Some(b.offset),
                _ => None,
            }) {
                out.push(
                    Effect::new("character/gunner/effect/animation/reducerevolverdelayup.ani")
                        .at(pos[0], pos[1], pos[2])
                        .depth(1)
                        .rate(1.)
                        .into(),
                );
            }
        }
        _ => {}
    }
}
