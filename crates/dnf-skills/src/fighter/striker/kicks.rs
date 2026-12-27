//! Strongest Low Kick and Beat Drive.
use super::*;

fn effect(name: &str, d: i32) -> Effect {
    Effect::new(format!(
        "character/fighter/effect/animation/strongestlowkick/strongestlowkicknew{name}_00.ani"
    ))
    .depth(d)
}
fn beat(name: &str, d: i32) -> Effect {
    let mut e = Effect::new(format!(
        "character/fighter/effect/animation/randomkick/{name}.ani"
    ))
    .depth(d);
    e.follow = true;
    e
}
pub(super) fn plan(w: &World, r: Request) -> Vec<Stage> {
    let m = record(r.key);
    if r.key.id == 71 {
        let v = |i| row(m, r.level, i);
        let wave = Spawn::new(21022, "")
            .at(v(8), 1., 0.)
            .scale((v(1) / 2.).trunc() / 248.)
            .strike(Strike::new("", "").pause(0.));
        let a = Stage::new(35)
            .whole()
            .armor()
            .named("stamp")
            .on(When::Marker("createShockWave"), wave);
        let b = Stage::new(36)
            .whole()
            .armor()
            .named("draw")
            .ms(v(5))
            .enter(effect("loopeffectbacka", -1).rate(1.).attach())
            .enter(effect("loopeffectfront", 1).rate(1.).attach());
        let c = Stage::new(37).whole().armor().named("kick").hit(20, 1);
        let mut stages = vec![a, b, c];
        if w.selection().key.id == 124 && w.actor().speed == 100. {
            for stage in &mut stages {
                stage.rate = Some(m.controls().speed / 100.);
            }
        }
        return stages;
    }
    let vp = r.variant;
    let a = Stage::new(63)
        .whole()
        .armor()
        .named("ready")
        .enter(beat("beatdrivestartback_02", -1))
        .enter(beat("beatdrivestartfront_07", 1))
        .on(
            When::Marker("StartMoveAtReadyAni"),
            Command::Local("movable", 1.),
        )
        .on(
            When::Marker("loopFrontEffectOnce"),
            beat("beatdriveloopfront_00", 1),
        );
    let mut b = Stage::new(if vp == 2 { 348 } else { 64 })
        .whole()
        .named("barrage")
        .armor()
        .rate(speed(w, 0.) * [1., 1.5, 1.3][vp as usize])
        .hit(26, 1)
        .on(
            When::Marker("LoopEffect"),
            beat("beatdriveloopback_00", -1).attach(),
        )
        .on(
            When::Marker("LoopEffect"),
            beat("beatdriveloopfront_00", 1).attach(),
        );
    if vp == 2 {
        b = b
            .enter(voice("FT_VO_RANDOM_KICK_VP2_01"))
            .enter(beat("vp/randomkickvploopbottom_00", -2).attach());
    }
    if vp == 1 {
        if w.active()
            .is_some_and(|t| matches!(t.stage.name.as_str(), "barrage" | "basic"))
        {
            return vec![b];
        }
        return vec![a, b];
    }
    let c = Stage::new(65)
        .whole()
        .named("whip")
        .armor()
        .hit(27, 2)
        .enter(voice("R_FT_VO_RANDOM_KICK_02"))
        .on(
            When::Marker("createFinish"),
            Spawn::new(109121918, 2)
                .at(field(m, 18), 2., field(m, 19))
                .scale(if vp == 2 { 1.3 } else { 1. }),
        );
    vec![a, b, c]
}

fn strong(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let r = t.request();
    let m = record(r.key);
    let v = |i| row(m, r.level, i);
    if t.object.is_some() {
        if let Signal::Contact(i) = s {
            out.push(Command::Status(i, "immobilized", v(10) * 10.));
        }
        return;
    }
    match (t.stage.name.as_str(), s) {
        ("stamp", Signal::Update) if t.value("again") == 0. => {
            out.extend([Command::Local("again", 1.), effect("readyeffect", 1).into()])
        }
        ("draw", Signal::Button("A")) => out.push(Command::Next),
        ("draw", Signal::Button("linked"))
            if w.selection().key.id == 124 && awakening::link(w, w.held("down")).key.id == 71 =>
        {
            out.push(Command::Next)
        }
        ("draw", Signal::Button("X")) => out.push(Command::Local(
            "boost",
            (t.value("boost") + 1.).min(field(m, 0)),
        )),
        ("draw", Signal::Update) if t.elapsed < t.limit => {
            let aim = t.pose.x + t.pose.dir as f64 * v(8);
            let vx = (v(2) + t.value("boost") * v(10)) * w.dt() / 1000.;
            let vy = v(3) * w.dt() / 1000.;
            for (i, target) in w.targets().iter().enumerate() {
                let p = target.pose;
                let (dx, dy) = (aim - p.x, t.pose.y - p.y);
                let distance = dx.hypot(dy);
                if target.control_immune || distance > (v(1) / 2.).trunc() || p.z > field(m, 1) {
                    continue;
                }
                if distance <= v(4) / 2. {
                    out.push(Command::Status(i, "attackSlow", v(6)));
                }
                if !target.fixed {
                    out.push(Command::PullTarget(
                        i,
                        [p.x + dx.clamp(-vx, vx), p.y + dy.clamp(-vy, vy), p.z],
                    ));
                }
            }
            if t.elapsed >= t.value("windAt") {
                let n = t.value("wind") as usize;
                let layer = ["loopeffectbackb", "loopeffectbackc", "loopeffectbackd"][n % 3];
                let base = if n == 0 { t.elapsed } else { t.value("windAt") };
                out.extend([
                    effect(layer, -1).rate(1.).into(),
                    Command::Local("wind", (n + 1) as f64),
                    Command::Local("windAt", base + field(m, 11) + 5.),
                ]);
            }
        }
        ("kick", Signal::Contact(_)) if t.count == 1 => out.extend([
            effect("kickeffectfrontb", 1)
                .at(0., 1., 0.)
                .rate(1.055)
                .into(),
            effect("kickeffectbackb", -1)
                .at(0., 1., 0.)
                .rate(1.055)
                .draw_scale(1067. / 850., 1.)
                .into(),
        ]),
        _ => {}
    }
}
fn gusts(t: &Track, f: i32, out: &mut Vec<Command>) {
    for marker in t.motion.markers.iter().filter(|m| m.frame == f) {
        let key = &marker.tag;
        if let Some(letter) = key.strip_prefix("create wind effect") {
            let ch = letter.trim();
            out.push(beat(&format!("vp/randomkickvploopfrontwind{ch}_00"), 1).into());
            let mut e = beat(
                if ch == "a" {
                    "vp/randomkickvploopsmokea01_00"
                } else {
                    "vp/randomkickvploopsmokea02_00"
                },
                1,
            );
            e.follow = false;
            out.push(e.into());
            out.push(beat(&format!("vp/randomkickvploopbackwind{ch}_00"), -1).into());
        } else if key.starts_with("create smoke effect") {
            let n = if key.ends_with('a') {
                1
            } else if key.ends_with('b') {
                2
            } else {
                3
            };
            let mut e = beat(&format!("vp/randomkickvploopsmokeb0{n}_00"), 1);
            e.follow = false;
            out.push(e.into());
        }
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.skill() == 71 {
        return strong(w, t, s, out);
    }
    if t.object.is_some() {
        return;
    }
    let m = record(t.request().key);
    let vp = t.variant();
    let looped = t.stage.name == "barrage";
    match s {
        Signal::Enter if looped => {
            let count = m.manifest["groups"][vp as usize]["multi"][0][2]
                .as_f64()
                .unwrap_or(1.);
            let span = t.limit * if vp == 0 { field(m, 5) } else { 1. };
            out.extend([
                Command::Local("span", span),
                Command::Local("period", span / count),
                Command::Interval(span / count),
            ]);
        }
        Signal::Frame(f) if vp == 2 => gusts(t, f, out),
        Signal::Contact(i) if looped => {
            if vp == 2 {
                let [x, y, z] = t.impact;
                let mut impact = beat("vp/randomkickvphiteffect_00", 1).at(
                    (x - t.pose.x) * t.pose.dir as f64,
                    y - t.pose.y,
                    z,
                );
                impact.follow = false;
                out.push(impact.into());
            }
            if !w.targets()[i].fixed && w.targets()[i].mode != "armor" {
                out.push(Command::Status(i, "stun", t.value("period") + w.dt()));
            }
        }
        Signal::Enter if t.stage.name == "whip" && w.x_axis() == t.pose.dir => {
            out.push(Command::Local("rush", 1.))
        }
        Signal::Update if t.stage.name == "whip" && t.value("rush") > 0. => {
            let (v, a) = (field(m, 12), field(m, 14));
            let sec = (t.elapsed / 1000.).min(-v / a);
            out.push(Command::Position([
                t.from.x
                    + t.pose.dir as f64
                        * ((v * t.rate).trunc() * sec + 0.5 * (a * t.rate).trunc() * sec * sec)
                            .round(),
                t.pose.y,
                t.pose.z,
            ]));
        }
        Signal::Update if looped || t.stage.name == "ready" && t.value("movable") > 0. => {
            let speed = field(m, 1) * if vp == 2 { 0.5 } else { 1. } * w.dt() / 1000.;
            out.push(Command::Move([
                (w.x_axis() * t.pose.dir) as f64 * speed,
                w.y_axis() as f64 * speed * 0.5,
                0.,
            ]));
            if !looped {
                return;
            }
            let total = t.elapsed + t.value("past");
            if total >= t.value("span") {
                out.push(Command::Next);
                return;
            }
            if t.elapsed >= t.limit {
                out.extend([
                    Command::Local("past", t.value("past") + t.limit),
                    Command::Seek(0),
                    Command::ClockAt(t.elapsed - t.limit),
                ]);
            }
            if total >= t.value("pulse") * t.value("period") {
                out.extend([
                    Command::Local("pulse", t.value("pulse") + 1.),
                    Command::Clear,
                ]);
            }
        }
        _ => {}
    }
}
