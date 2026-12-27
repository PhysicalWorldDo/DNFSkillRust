//! The motion clock truncates each cel. The flight clock truncates the raw
//! duration only once. Horizontal travel stops at the last displayed pose.
use crate::profile::*;
use dnf_sim::{
    rule::*,
    world::{Track, World},
};

// These two loadouts update both release and aerial contacts between
// animation frames. Keep the previous sampling for the other weapon routes.
fn substeps(w: &World, r: Request) -> bool {
    match (r.key.branch, w.actor().weapon.as_str()) {
        (1, "light") => true,
        (3, "heavy") => learned(w, 63) > 0,
        _ => false,
    }
}

pub(super) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    let k = r.key;
    let m = record(k);
    let d = |i| field(m, i);
    let rate = ((rate(w, k) * 1000.).round() * d(6) / 100.).trunc() / 1000.;
    let raw = w.library().motion(k, "28", 1.).ok_or("missingMotion")?;
    let marker = |tag: &str| {
        raw.markers
            .iter()
            .find(|m| m.tag == tag)
            .map(|m| m.frame as usize)
            .ok_or("missingMarker")
    };
    let flight = (raw.frame_start(marker("create shockwave")?) / rate).trunc();
    let up = (raw.frame_start(marker("weapon sound")?) / rate).trunc();
    let swing = marker("start attack")?;
    let ready = Stage::new(27).rate(1.).ms(d(1));
    let mut slash = Stage::new(28)
        .rate(rate)
        .enter(Command::Local("flight", flight))
        .enter(Command::Local("up", up));
    if substeps(w, r) {
        return Ok(vec![ready, slash]);
    }
    let clock = w
        .library()
        .motion(k, "28", rate)
        .ok_or("missingMotion")?
        .clock;
    slash.contact_interval = clock.frames[swing].duration_ms() + 1e-7;
    Ok(vec![ready.whole(), slash])
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, ops: &mut Vec<Command>) {
    if t.object.is_some() {
        return;
    }
    let k = t.request().key;
    let data = |i| field(record(k), i);
    if t.index == 0 {
        if s == Signal::Update {
            if w.held("A") {
                ops.push(Command::Local("held", t.elapsed));
            } else {
                ops.push(Command::Next);
            }
        }
        return;
    }
    let held = ((t.value("held") - data(2)) / (data(1) - data(2))).clamp(0., 1.);
    let vigor = learned(w, 63) > 0;
    let fine = substeps(w, t.request());
    let pause = weapon_pause(&w.actor().weapon) * if vigor { data(13) / 100. } else { 1. };
    match s {
        Signal::Travel if t.value("landed") == 0. => {
            let total = t.value("flight");
            let up = t.value("up");
            let down = total - up;
            let ms = total.min(t.elapsed);
            let distance = (data(2) + (data(5) - data(2)) * held).round();
            let first = (distance * 0.8).trunc();
            let advance = if ms < up {
                (ms * first / up).trunc()
            } else {
                first + ((ms - up) * (distance - first) / down).trunc()
            };
            let v = (ms - up) / if ms < up { up } else { down };
            let end = t.frame_start(10);
            let (step_end, previous_x) = if fine {
                (t.elapsed, t.previous.x)
            } else {
                (w.tick_end(), w.tick_origin().x)
            };
            let x = if step_end >= end {
                previous_x
            } else {
                t.from.x + advance * t.from.dir as f64
            };
            let z = if t.elapsed >= end {
                0.
            } else {
                (data(4) * (1. - v * v)).trunc().max(0.)
            };
            ops.push(Command::Position([x, t.pose.y, z]));
        }
        Signal::Frame(f) => {
            if f == 6 {
                ops.push(Command::Swung);
                if let Some(key) = w.weapon_cue(k, 1) {
                    ops.push(Command::Voice(key.into()));
                }
            }
            if f == 7 {
                // HopSmashAttack_Body marks cels 7 through 14 as SUPERARMOR.
                // Keep takeoff vulnerable and let the stage own the flag.
                if k.branch == 1 && w.actor().weapon == "light" {
                    ops.push(Command::Armor(true));
                }
                ops.extend([
                    Command::Local("start", t.elapsed),
                    Command::Local("swings", 1.),
                    Command::Install(Strike::new(24, "attack").pause(pause)),
                ]);
            }
            if f == 10 {
                ops.push(Command::Local("landed", 1.));
                let scale = (data(11) + (data(12) - data(11)) * held) / 100.;
                let layer = |s: &str| Effect::new(s).at(120., 1., 0.).scale(scale).rate(1.);
                if vigor {
                    ops.push(layer("hopsmashbottoma_03").behind().into());
                    ops.push(layer("hopsmashbacka_00").at(120., 0., 0.).behind().into());
                    let wave = Spawn::new(20050, "finish_bs")
                        .at(120., 1., 0.)
                        .scale(scale)
                        .draw_first();
                    if fine {
                        ops.push(wave.into());
                    } else {
                        ops.push(Command::Interval(0.));
                        ops.push(wave.next_update().into());
                        ops.push(Command::Close);
                    }
                } else if fine {
                    ops.push(layer("hopsmashfrontb_00").into());
                    ops.push(layer("hopsmashbottomb_02").behind().into());
                } else {
                    ops.push(layer("hopsmashbottomb_02").behind().into());
                    ops.push(layer("hopsmashfrontb_00").into());
                }
            }
            let silent_frame = if fine { 10 } else { 11 };
            if f == silent_frame && vigor {
                if fine {
                    // On the next substep the wave hits first, then an actor
                    // contact applies only the 25 ms pause, still on frame 10.
                    ops.push(Command::Defer);
                }
                let mut silent = Strike::new(-1, "").pause(25.);
                silent.sound = Some(String::new());
                ops.push(Command::Install(silent));
            }
        }
        Signal::Update if t.value("landed") == 0. => {
            let n = t.value("swings");
            if n > 0.
                && n < data(8)
                && t.elapsed - t.value("start") + 1e-7 >= n * (50. / t.rate).trunc()
            {
                ops.push(Command::Local("swings", n + 1.));
                ops.push(if n + 1. == data(8) {
                    Command::Install(Strike::new(25, "attack").pause(pause))
                } else {
                    Command::Clear
                });
            }
        }
        _ => {}
    }
}
