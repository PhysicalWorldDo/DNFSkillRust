//! Frosty Snow Cone. Each part keeps its own attack cycle after the
//! rider has left. A jump while riding changes both parts to the ending.
use super::*;

const MACHINE: u32 = 26507;
const ICE: u32 = 26508;
const BASE: &str = "passiveobject/character/mage/animation/jackfrosticewater";
const ATK: &str = "passiveobject/character/mage/attackinfo/jackfrosticewater";
const BODY: [f64; 6] = [-251., -75., -69., 496., 150., 374.];

pub(super) fn prepare(p: &mut Plan) -> Result<(), &'static str> {
    if p.stages.len() != if p.request.variant == 2 { 3 } else { 5 } {
        return Err("invalidRule");
    }
    for stage in &mut p.stages[..2] {
        for (_, cmd) in &mut stage.cues {
            if let Command::Spawn(o) = cmd {
                o.stage.duration = Some(f64::INFINITY);
                o.stage.contact_interval = 4.;
                if p.request.variant == 2 && o.id == ICE {
                    o.stage.scale = 1.15;
                }
            }
        }
    }
    // The extra stage is entered only from the mounted phases.
    let mut jump = Stage::new("character/mage/animation/jump.ani")
        .named("coneEscape")
        .manual_media();
    jump.start_frame = 7;
    p.stages.push(jump);
    Ok(())
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if let Some(id) = t.object {
        if id == ICE && t.variant() == 2 && matches!(s, Signal::Contact(_)) {
            // Several shard contacts fit inside one 50 ms visual stop.
            // They still run on the world clock, including the last one.
            out.push(Command::Local("iceStopUntil", w.now() + 50.));
        }
        if id == MACHINE
            && t.value("ending") != 0.
            && let Signal::Frame(frame) = s
        {
            explosion(t, frame, out);
        }
        if matches!(id, MACHINE | ICE) && s == Signal::Update {
            machine(w, t, id == ICE, out);
        }
        return;
    }
    let last = if t.variant() == 2 { 2 } else { 4 };
    if t.stage.name == "coneEscape" {
        let high = t.value("coneHeight");
        if s == Signal::Enter {
            // A pulse already due on the dismount tick is resolved before
            // the rider changes state. End the machines on jump entry,
            // not on the preceding key press.
            for o in w.objects().iter().filter(|o| {
                o.track.origin.cast == t.origin.cast
                    && matches!(o.track.object, Some(MACHINE | ICE))
            }) {
                out.push(Command::Object(
                    o.track.origin.entity,
                    vec![Command::Local("eject", w.now())],
                ));
            }
            let delta = if high > 250. {
                [-95., 0., high]
            } else {
                [-18., -4., high]
            };
            out.extend([Command::Move(delta), Command::Rebase]);
        }
        let air = if high > 250. { 834. } else { 755. };
        let age = w.now() - t.start;
        if s == Signal::Travel {
            let p = t.from;
            let z = high * (1. - (age / air).powi(2)).max(0.);
            out.push(Command::Position([p.x, p.y, z]));
            if age >= air && t.frame < 14 {
                out.push(Command::Seek(14));
            }
        }
        return;
    }
    match s {
        Signal::Button("jump") if (1..=2).contains(&t.index) && t.value("coneHeight") == 0. => {
            out.extend([
                Command::Local("coneHeight", if t.index == 1 { 224. } else { 275. }),
                Command::Goto(last + 1),
            ]);
        }
        Signal::Exit if t.index == last && t.value("coneHeight") == 0. => {
            out.push(Command::StopAfter)
        }
        _ => {}
    }
}

// EndBack's expanding sweep is a single strike. Changing the rectangle
// must not clear the set of targets already hit by an earlier frame.
fn explosion(t: &Track, frame: i32, out: &mut Vec<Command>) {
    if frame == 3 {
        out.push(Command::Scale(if t.variant() == 2 { 1.72 } else { 1.5 }));
    }
    let (x, width) = match frame {
        4 => (-195., 353.),
        5 => (-200., 400.),
        6 => (-241., 486.),
        7 => (-250., 486.),
        8 => {
            out.push(Command::Close);
            return;
        }
        _ => return,
    };
    if frame == 4 {
        out.push(Command::Install(
            Strike::new(format!("{ATK}exp.atk"), "").pause(0.),
        ));
    }
    let p = t.pose;
    out.push(Command::Fields(vec![bounds(
        scale_box([x, -100., 0., width, 150., 400.], t.scale),
        VolumeOrigin::new(p.x, p.y, p.z, p.dir),
    )]));
}

// Replacing a motion resets its ANI clock. Use registration time for the
// phase boundaries so a looping layer cannot restart the hit sequence.
fn motion(phase: &str, part: &str, out: &mut Vec<Command>) {
    let path = format!("{BASE}/{phase}/talisman/jackfrosticewater{phase}{part}.ani");
    let speed = if phase == "loop" && part == "back_01" {
        2.
    } else {
        1.
    };
    out.extend([
        Command::ObjectMotion(path, speed),
        Command::Limit(f64::INFINITY),
    ]);
}
fn machine(w: &World, t: &Track, ice: bool, out: &mut Vec<Command>) {
    let v = t.variant() as usize;
    let age = w.now() - t.start + if ice { 1032. } else { 40. };
    let eject = t.value("eject");
    let tail = if eject > 0. {
        w.now() - eject
    } else if ice && v == 2 {
        age - 1170.
    } else {
        age - [3643., 3093., 1159.][v]
    };
    if tail >= 0. {
        if t.value("ending") == 0. {
            out.extend([Command::Local("ending", 1.), Command::Close]);
            motion("end", if ice { "particle_12" } else { "back_03" }, out);
            if ice && t.value("iceStopUntil") > w.now() {
                out.push(Command::Pause(t.value("iceStopUntil") - w.now()));
            }
            return;
        }
        if ice {
            if t.elapsed >= 242. {
                out.push(Command::Finish);
            }
            return;
        }
        if tail >= 1385. {
            out.push(Command::Finish);
        }
        return;
    }
    if t.value("started") == 0. && age >= if ice { 1036. } else { 46. } {
        out.push(Command::Local("started", 1.));
        motion("start", if ice { "particle_08" } else { "back_03" }, out);
    }
    if ice && age >= 1155. && t.value("fastIce") == 0. {
        out.extend([Command::Local("fastIce", 1.), Command::Recover(2.)]);
    }
    let loop_at = match (ice, t.count) {
        (false, _) => 1153.,
        (true, 0) => 1344.,
        (true, _) => 1418.,
    };
    if t.value("spinning") == 0. && age >= loop_at {
        out.push(Command::Local("spinning", 1.));
        motion("loop", if ice { "particle_01" } else { "back_01" }, out);
    } else if t.value("spinning") != 0. && t.elapsed >= t.motion.clock.duration_ms {
        out.push(Command::LoopClip);
    }
    let index = t.value("conePulse") as usize;
    let at = if ice && v == 2 {
        // Five pulses were common to all runs. The final collision can
        // be preempted by EndParticle on the same update.
        let Some(&at) = [1036., 1074., 1099., 1111., 1148., 1168.].get(index) else {
            return;
        };
        at
    } else if ice {
        if index >= 11 {
            return;
        }
        1040. + index as f64 * if v == 0 { 206.4 } else { 201.5 }
    } else if index == 0 {
        948.
    } else {
        if index > 20 || v == 2 {
            return;
        }
        let (first, period) = if v == 0 {
            (1180., 129.2)
        } else {
            (1162., 101.25)
        };
        first + (index - 1) as f64 * period
    };
    if age >= at {
        let part = if ice { "shard" } else { "" };
        let mut hit = Strike::new(format!("{ATK}{part}.atk"), "")
            .area(BODY)
            .pause(0.);
        hit.stagger = Some(if ice { 2. } else { 1. });
        if ice && v != 2 {
            hit.pause = Some(50.);
        }
        if v == 2 && !ice {
            hit.contact_only = true;
            hit.scale = 1.15;
        }
        out.extend([
            Command::Local("conePulse", (index + 1) as f64),
            Command::Install(hit),
        ]);
    }
}
