use crate::{common::group::select, profile::*};
use dnf_sim::{
    rule::*,
    world::{Track, World},
};

fn substeps(w: &World, r: Request) -> bool {
    matches!(
        (r.key.branch, w.actor().weapon.as_str()),
        (1, "light") | (3, "heavy")
    )
}

pub(super) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    let k = r.key;
    let mut detect = Strike::new(if k.id == 31 { 11 } else { 15 }, "").once();
    if k.id == 31 {
        detect.sound = Some(String::new());
        let neo =
            select(w, record(k), r.variant).is_some_and(|g| g["weights"].get("grab2").is_some());
        let motion = if neo { 320 } else { 11 };
        let mut grab = Stage::new(motion).named("抓取").strike(detect);
        grab.start_frame = 3;
        if k.branch == 1 {
            grab = grab.rate(1.521);
        }
        let mut hold = Stage::new(motion).named("血气喷发").rate(1.);
        hold.start_frame = 16;
        if k.branch == 1 && !substeps(w, r) {
            hold = hold.whole();
        }
        return Ok(vec![grab, hold]);
    }
    detect.grab = !w.has("brand");
    let mut first = Stage::new(15).strike(detect);
    let mut second = Stage::new(16).rate(1.).invincible();
    if k.branch == 4 {
        second.carry_layers = true;
    } else {
        second = second.whole();
    }
    if !matches!(k.branch, 4 | 5) && !substeps(w, r) {
        first = first.whole();
    }
    if k.branch == 1 {
        first = first.rate(1.055);
    }
    Ok(vec![first, second])
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.skill() == 31 {
        if t.object.is_none() {
            grab(w, t, s, out);
        }
    } else if t.object.is_some() {
        wheel(t, s, out);
    } else {
        vane(w, t, s, out);
    }
}
fn victim(t: &Track) -> Option<usize> {
    (t.value("captive") as usize).checked_sub(1)
}
fn grab(w: &World, t: &Track, s: Signal<'_>, ops: &mut Vec<Command>) {
    let neo = t.stage.motion == "320";
    let m = record(t.request().key);
    let target = victim(t);
    let caught = target.filter(|i| w.targets()[*i].grabbable());
    let fixed_bag = t.request().key.branch == 1 && target.is_some_and(|i| w.targets()[i].fixed);
    let hand = || {
        t.motion
            .markers
            .iter()
            .find(|m| m.tag == "set grab effect pos" && m.values.len() >= 3)
            .map(|m| &m.values)
    };
    match (t.index, s) {
        (0, Signal::Enter) if neo => ops.push(Command::Limit(t.frame_start(10))),
        (0, Signal::Contact(i)) => {
            // The capture check releases its pause and changes state on the
            // next actor update, even when the target cannot be lifted.
            let next = if substeps(w, t.request()) && (t.request().key.branch == 1 || neo) {
                w.dt()
            } else {
                19.5
            };
            ops.extend([
                Command::Local("captive", (i + 1) as f64),
                Command::Pause(0.),
                Command::Limit(t.elapsed + next),
            ]);
        }
        (0, Signal::Exit) if target.is_none() && !neo => ops.push(Command::StopAfter),
        (1, Signal::Enter) => {
            ops.push(Command::Limit(t.elapsed + field(m, 0)));
            if let Some(i) = caught {
                let a = w.actor().pose;
                let mut hit = Strike::new(12, if neo { "grab2" } else { "grab1" }).pause(0.);
                if t.request().key.branch == 1 {
                    // The direct grab uses its raw ATK, without a fallback sword impact.
                    hit.sound = Some(
                        w.library()
                            .table(t.request().key, "12")
                            .and_then(|a| a.sound)
                            .unwrap_or_default(),
                    );
                }
                ops.extend([
                    Command::Targeted(i, hit),
                    Command::Status(i, "grab", field(m, 1)),
                    Command::MoveTarget(i, [a.x + a.dir as f64 * 60., a.y, 0.]),
                ]);
            } else if fixed_bag && let Some(v) = hand() {
                // Frame 16 repeats the hand marker. The ANI owns the ribbons
                // and the palm orb, which starts four frames (128 ms) later.
                ops.push(
                    Effect::new("bloodlustgrabcannon_00")
                        .at(v[0], v[1], v[2])
                        .attach()
                        .into(),
                );
            }
        }
        (1, Signal::Update)
            if t.value("fired") == 0. && t.elapsed - t.frame_start(16) >= field(m, 1) =>
        {
            if t.value("armed") == 0. {
                ops.push(Command::Local("armed", 1.));
                return;
            }
            let Some(v) = hand() else {
                return;
            };
            let id = if neo {
                109061693
            } else if caught.is_some() {
                20017
            } else {
                20049
            };
            let key = format!(
                "boom{}{}",
                if neo { 2 } else { 1 },
                if caught.is_some() { "" } else { "fail" }
            );
            ops.push(Command::Local("fired", 1.));
            let mut burst = Spawn::new(id, key)
                .at(v[0], v[1], v[2])
                .map_hit(|h| h.pause(50.));
            if fixed_bag && id == 20049 {
                // 7142 fixed bag: the actor shakes on submission. Big1 is the
                // attack track; Big2–6 share its origin and 50 ms hit stop.
                ops.push(Command::Shake {
                    duration: 400.,
                    power: 2.,
                });
                for layer in 1..=5 {
                    if let Some(path) = w.library().object_motion(id, layer) {
                        burst =
                            burst.on(When::Enter, Effect::new(path).attach().depth(layer as i32));
                    }
                }
            }
            ops.push(burst.into());
        }
        _ => {}
    }
}

fn vane(w: &World, t: &Track, s: Signal<'_>, ops: &mut Vec<Command>) {
    let brand = w.has("brand");
    let m = record(t.request().key);
    let target = victim(t);
    match (t.index, s) {
        (0, Signal::Contact(i)) if t.strike().is_some_and(|s| s.slot == "15") => {
            if !brand && !w.targets()[i].grabbable() {
                return;
            }
            ops.extend([
                Command::Local("captive", (i + 1) as f64),
                Command::Invincible(true),
                Command::Pause(0.),
                Command::Status(i, "grab", field(m, 3)),
            ]);
            if brand {
                ops.push(Command::Set("brands", (w.var("brands") + 1.).min(5.)));
            }
        }
        (0, Signal::Update) if t.strike().is_some_and(|s| s.slot == "15") => {
            if let Some(i) = target {
                ops.push(Command::Targeted(i, Strike::new(16, 1).pause(w.dt())));
                // Only the attached uppercut and dust stop for the full hit
                // pause. The actor finishes the attempt during those 90 ms.
                if t.request().key.branch == 4 {
                    ops.push(Command::PauseLayers(90.));
                }
            }
        }
        (0, Signal::Exit) if target.is_none() => ops.push(Command::StopAfter),
        (1, Signal::Update) if t.value("wheel") == 0. => {
            let id = if !brand {
                20022
            } else if learned(w, 230) > 0 {
                109137243
            } else {
                109137242
            };
            ops.push(Command::Local("wheel", 1.));
            ops.push(Spawn::new(id, "finish").at(121., 1., 80.).into());
        }
        (1, Signal::Frame(n)) => {
            if let Some(i) = target
                && t.motion
                    .markers
                    .iter()
                    .any(|q| q.frame == n && q.tag == "Slash Attack")
            {
                ops.push(Command::Targeted(i, Strike::new(17, 2)));
            }
        }
        (_, Signal::Interrupt) => {
            if let Some(i) = target {
                ops.push(Command::Release(i));
            }
        }
        _ => {}
    }
}
fn wheel(t: &Track, s: Signal<'_>, ops: &mut Vec<Command>) {
    if s != Signal::Update {
        return;
    }
    let first = t.frame_start(5);
    let interval = t.frame_start(7) - first;
    let n = t.value("pulse");
    if t.elapsed >= first + (n + 1.) * interval && n < 4. {
        ops.push(Command::Clear);
        ops.push(Command::Local("pulse", n + 1.));
    }
    if t.frame == 13 && t.value("rewind") == 0. {
        ops.extend([Command::Local("rewind", 1.), Command::Seek(10)]);
    } else if t.value("rewind") > 0. && t.frame == 12 {
        ops.push(Command::Seek(14));
    }
}
