//! Seventh Flow keeps the original facing even when a direction is held.
//! Only the five crossing runs use the faster firing clock.
use super::*;

// Shoot 1, then dash/shoot pairs 2 through 5. The third dash showed
// the largest spread between the two sustained-X samples.
const FAST: [f64; 9] = [255.6, 229., 255.6, 240., 244., 241.9, 236.8, 236.8, 232.5];

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match s {
        Signal::Button("X") => {
            let count = if w.now() - t.value("flowPress") <= 170. {
                t.value("flowCount") + 1.
            } else {
                1.
            };
            out.extend([
                Command::Local("flowPress", w.now()),
                Command::Local("flowCount", count),
            ]);
        }
        Signal::Button("linked" | "Z") => {
            out.push(Command::Local("flowCount", t.value("flowCount")))
        }
        Signal::Enter if (2..=10).contains(&t.index) => {
            let accelerated = t.value("flowCount") >= 2. && w.now() - t.value("flowPress") <= 170.;
            let speed = if accelerated {
                FAST[t.index - 2] / 170.4
            } else {
                1.
            };
            out.push(Command::Local("flowSpeed", speed));
        }
        Signal::Clock if (2..=10).contains(&t.index) && t.value("flowSpeed") > 1. => {
            // Advance motion, displacement and spawn cues together. Already
            // registered bullets continue to run at their own speed.
            out.push(Command::ClockAt(
                t.elapsed + w.dt() * (t.value("flowSpeed") - 1.),
            ));
        }
        Signal::Travel if t.index >= 11 && t.from.dir < 0 && t.from.x <= 225. => {
            // At the left boundary the final run stays where the fifth
            // crossing ended, including the height of the firing lane.
            out.retain(|op| !matches!(op, Command::Position(_)));
            out.push(Command::Position([t.from.x, t.from.y, t.from.z]));
        }
        _ => {}
    }
}
