//! Tiger Strike. Each pass polls five times. The first timer uses its
//! original deadline, later passes use the time of the last successful poll.
use super::*;

fn smoke(name: &str, depth: i32) -> Effect {
    Effect::new(format!(
        "character/fighter/effect/animation/tigerstrike/tigerstrike{name}_00.ani"
    ))
    .depth(depth)
    .attach()
}
fn prop(r: Request, index: usize) -> f64 {
    let m = record(r.key);
    let mut v = field(m, index);
    let key = if r.variant == 1 {
        "vp1"
    } else if r.variant == 2 {
        "vp2"
    } else {
        return v;
    };
    for op in m.manifest["variants"][key].as_array().into_iter().flatten() {
        if op[1] == "[static]" && op[2].as_u64() == Some(index as u64) {
            let n = op[4].as_f64().unwrap_or_default();
            v = if op[3] == "%" {
                (v * (100. + n) / 100.).trunc()
            } else {
                v + n
            };
        }
    }
    v
}
pub(super) fn plan(w: &World, r: Request) -> Vec<Stage> {
    let base = (w.actor().speed
        + if w.has("afterimage") {
            w.var("afterSpeed")
        } else {
            0.
        })
        / 100.;
    let rate = ((base * 100.) as f32 * (field(record(r.key), 2) as f32 / 100.)) as f64 / 100.;
    let a = Stage::new(125)
        .rate(base)
        .named("ready")
        .strike({
            let mut s = Strike::new(87, "").pause(0.);
            s.sound = Some(String::new());
            s
        })
        .enter(Command::Local("base", base));
    let mut b = Stage::new(126)
        .rate(rate)
        .named("punch")
        .hit([88, 143, 152][r.variant as usize], 1)
        .on(
            When::Marker("createLoopEffect"),
            Command::Local("pending", 1.),
        )
        .enter(smoke("startsmoke", -1))
        .enter(smoke("loopsmokefront", 2))
        .enter(smoke("loopsmokeback", -3));
    // The loop's three hit stops are 6, 1 and 15 ms. A full world tick
    // would round every one up to 19.5 ms and delay the finish.
    b.contact_interval = 4.;
    let c = Stage::new(127).rate(base).named("kick").hit(89, 2);
    vec![a, b, c]
}
fn loop_fx(t: &Track, out: &mut Vec<Command>) {
    if t.variant() == 1 {
        let root = "character/fighter/effect/animation/tigerstrike/talisman/tigerstriketalisman";
        out.extend([
            Effect::new(format!("{root}_00.ani"))
                .depth(2)
                .rate((t.rate - 0.5).max(0.1))
                .into(),
            Effect::new(format!("{root}bottom_00.ani")).depth(-4).into(),
        ]);
    }
    for (part, depth) in [("loopeffecta", 3), ("loopeffectb", 4), ("loopeffectc", -1)] {
        out.push(smoke(part, depth).into());
    }
    out.push(Command::Local("pending", 0.));
}
fn drift(w: &World, t: &Track, out: &mut Vec<Command>) {
    let v = |i| prop(t.request(), i);
    let steer = t.variant() == 1;
    let speed = match w.x_axis() * t.pose.dir {
        -1 => 0.,
        1 => v(if steer { 23 } else { 2 }),
        _ => v(4),
    };
    let dx = t.value("travel") + speed * t.value("base") * w.dt() / 1000.;
    let x = t.from.x + t.pose.dir as f64 * dx.trunc();
    let y = t.pose.y
        + if steer {
            w.y_axis() as f64 * v(31) * w.dt() / 1000.
        } else {
            0.
        };
    out.extend([Command::Local("travel", dx), Command::Position([x, y, 0.])]);
    if !steer {
        return;
    }
    for (i, target) in w.targets().iter().enumerate() {
        let p = target.pose;
        let dx = x + t.pose.dir as f64 * v(30) - p.x;
        let dy = y - p.y;
        if target.fixed || dx.abs() > v(23) || dy.abs() > v(31) {
            continue;
        }
        let a = v(24) * w.dt() / 1000.;
        let b = v(25) * w.dt() / 1000.;
        out.push(Command::PullTarget(
            i,
            [p.x + dx.clamp(-a, a), p.y + dy.clamp(-b, b), p.z],
        ));
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let r = t.request();
    let m = record(r.key);
    let v = |i| prop(r, i);
    if let Signal::Frame(f) = s
        && (t.stage.name == "kick" || t.object == Some(109128458))
        && (t.marker(f, "createFinish").is_some() || t.marker(f, "create finish").is_some())
    {
        let base = if t.object.is_some() {
            t.rate
        } else {
            t.value("base")
        };
        let mut blast = Spawn::new(25643, "")
            .strike(Strike::new("", 3).pause(50.))
            .from(t.pose)
            .at(0., 1., 0.)
            .rate(base * 123.7 / 167.8);
        blast.stage.substep_while_idle = true;
        out.push(blast.into());
        if t.variant() == 2 && t.value("landed") > 0. {
            out.extend([
                Command::Buff("afterimage", v(39)),
                Command::Set("afterSpeed", t.value("landed") * v(40)),
            ]);
        }
    }
    if t.object.is_some() {
        return;
    }
    if t.stage.name == "ready" && s == Signal::Update && t.elapsed < t.limit {
        let u = (t.elapsed / v(1)).min(1.);
        let d = v(0) * u * (2. - u);
        out.extend([
            Command::Local("travel", d - d.round()),
            Command::Position([t.from.x + t.pose.dir as f64 * d.round(), t.pose.y, 0.]),
        ]);
    }
    if t.stage.name == "kick" && s == Signal::Enter && t.value("accelerated") > 0. {
        out.push(Command::Retime(0, t.value("accelerated")));
    }
    if t.stage.name != "punch" {
        return;
    }
    let per = row(m, r.level, 2);
    let total = m.manifest["groups"][r.variant as usize]["n"]
        .as_f64()
        .unwrap_or(per);
    match s {
        Signal::Clock
            if t.freeze > 0.
                && t.elapsed >= t.motion.clock.duration_ms
                && t.value("pulse") >= per =>
        {
            out.extend([Command::Pause(0.), Command::Local("stalled", 1.)])
        }
        Signal::Update => {
            let length = t.motion.clock.duration_ms;
            if t.elapsed >= length && t.value("pulse") < per {
                out.push(Command::Limit(t.elapsed + w.dt()));
            }
            if t.elapsed >= length && t.value("pulse") >= per {
                out.push(Command::Limit(length));
                if (t.value("cycle") + 1.) * per >= total {
                    return;
                }
                if t.value("stalled") == 0. {
                    drift(w, t, out);
                }
                out.extend([
                    Command::Local("stalled", 0.),
                    Command::Local("cycle", t.value("cycle") + 1.),
                    Command::Local("deadline", 0.),
                    Command::Local("pulse", 0.),
                    Command::Seek(0),
                    Command::Defer,
                ]);
                return;
            }
            if t.value("pending") > 0. {
                loop_fx(t, out);
            }
            drift(w, t, out);
            if t.value("pulse") < per && t.elapsed >= t.value("deadline") {
                let next = if t.value("cycle") == 0. {
                    t.value("deadline")
                } else {
                    t.elapsed
                };
                out.extend([
                    Command::Local("pulse", t.value("pulse") + 1.),
                    Command::Local("deadline", next + (length / per).trunc().max(1.)),
                    Command::Clear,
                ]);
            }
        }
        Signal::Contact(_) if t.targets.len() == 1 => {
            out.push(Command::Local("landed", t.value("landed") + 1.))
        }
        Signal::Button("X" | "jump") if r.variant != 1 => out.push(Command::Refuse("variant")),
        Signal::Button("jump") => out.push(Command::Next),
        Signal::Button("X") => {
            if t.value("accelerated") > 0. {
                // Consume repeats at the cap without restarting the timer.
                out.push(Command::Retime(0, t.value("accelerated")));
                return;
            }
            let rate = t.value("base") * v(2) / 100.;
            if let Some(next) = w.library().motion(r.key, "126", rate) {
                let scale = next.clock.duration_ms / t.limit;
                out.extend([
                    Command::Local("accelerated", rate),
                    Command::Local("deadline", (t.value("deadline") * scale).trunc()),
                    Command::Retime(0, rate),
                    Command::ClockAt((t.elapsed * scale).trunc()),
                ]);
            }
        }
        _ => {}
    }
}
