//! Wild Shot has a continuous firing clock. A pose change must neither
//! reset the attack nor discard the next round.
use super::*;
const FAST: f64 = 6.39;
const FIRE: &str = "character/gunner/effect/animation/shooteffect/randomshootfire.ani";
const POSES: [&str; 4] = [
    "character/gunner/animation/randomshoot_1.ani",
    "character/gunner/animation/randomshoot_2.ani",
    "character/gunner/animation/randomshoot_3.ani",
    "character/gunner/animation/randomshoot_4.ani",
];
pub(super) fn prepare(w: &World, p: &mut Plan) {
    let stage = &mut p.stages[0];
    let i = (w.effect_samples::<1>()[0] * 4.) as usize;
    stage.motion = POSES[i.min(3)].into();
    stage.duration = None;
    stage.armor = true;
    stage.cues.extend([
        (When::Enter, Command::Local("rounds", 1.)),
        (
            When::Enter,
            Command::Local("nextRound", if p.request.variant == 1 { 29. } else { 106. }),
        ),
    ]);
}
fn flash(t: &Track, frame: i32, out: &mut Vec<Command>) {
    let offsets = match POSES.iter().position(|&s| s == t.stage.motion) {
        Some(0) if frame == 2 => [(74., 120.), (80., 108.)],
        Some(1) if frame == 2 => [(105., 109.), (-89., 107.)],
        Some(2) if frame == 3 => [(15., 116.), (18., 108.)],
        Some(3) if frame == 2 => [(63., 80.), (-29., 123.)],
        _ => return,
    };
    for (x, z) in offsets {
        out.push(Effect::new(FIRE).at(x, 0., z).rate(1.).depth(1).into());
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let age = w.now() - t.start;
    match s {
        Signal::Button("jump") => out.push(Command::Finish),
        Signal::Button("X") => {
            let count = if age - t.value("pressTime") <= 170. {
                t.value("pressed") + 1.
            } else {
                1.
            };
            out.extend([
                Command::Local("pressed", count),
                Command::Local("pressTime", age),
            ]);
        }
        Signal::Frame(f) => flash(t, f, out),
        Signal::Update => {
            let rounds = t.value("rounds");
            let due = t.value("nextRound");
            let mut fire = age >= due && rounds < 30.;
            let interval = if t.rate >= FAST {
                27.1
            } else if t.rate > 2. {
                32.
            } else {
                102.7
            };
            let mut next = due + interval;
            if t.elapsed >= t.limit && rounds < 30. {
                let segment = t.value("segment") as usize + 1;
                let draw = w.effect_sequence().nth(segment).unwrap();
                let choices: Vec<_> = POSES[..3]
                    .iter()
                    .filter(|&&s| s != t.stage.motion)
                    .collect();
                let motion = choices[(draw * choices.len() as f64) as usize % choices.len()];
                let speed = if t.variant() == 1 || t.rate > 2. {
                    FAST
                } else if t.value("pressed") >= 2. {
                    // On the first accelerated change the new pose
                    // fires immediately, then the full-speed run begins.
                    fire = true;
                    if t.value("pressed") >= 3. {
                        // A long opening pose can fit the third press.
                        next = age + 20.;
                        FAST
                    } else {
                        next = age + 17.;
                        5.445
                    }
                } else {
                    1.704
                };
                out.push(Command::Local("segment", segment as f64));
                out.push(Command::ObjectMotion((*motion).into(), speed));
            }
            if fire {
                out.extend([
                    Command::Clear,
                    Command::Local("rounds", rounds + 1.),
                    Command::Local("nextRound", next),
                ]);
            }
        }
        _ => {}
    }
}
