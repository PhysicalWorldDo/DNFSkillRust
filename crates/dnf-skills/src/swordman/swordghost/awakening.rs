use super::*;
use crate::common::group::multi;
const SPIRIT: u32 = 109061808;
const DOUBLE: u32 = 109061931;

fn dyad(w: &World, r: Request, solo: bool) -> Spawn {
    let m = record(r.key);
    let mut o = Spawn::new(SPIRIT, "")
        .at(field(m, 0), field(m, 1), 0.)
        .rate(rate(w, r.key) * 1.6815 / 1.605);
    if solo {
        return spirit::spirit(o);
    }
    o.stage.order = 1;
    o.stage.previous_interval = true;
    let ready = if w.custom_steps() {
        w.next_world_update() - w.now() + 1e-7
    } else {
        46.
    };
    o.delay((ready - w.dt()).max(0.))
}
pub(super) fn input(w: &World, key: &str) -> Option<InputAction> {
    let mut r = w.selection();
    if key == "linked" && spirit::active(w).is_some_and(|t| t.skill() == 337) {
        return Some(InputAction::Cast(linked(w, 285, None)?));
    }
    if key == "A"
        && w.active()
            .is_some_and(|a| a.skill() == 174 || spirit::is_sword(a))
    {
        r.variant = 1;
        return Some(InputAction::Apply(vec![Command::Parallel(
            r,
            vec![dyad(w, r, true).into()],
        )]));
    }
    None
}
pub(super) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    if r.variant != 0 {
        return if r.variant == 1 && w.active().is_some() {
            Ok(vec![])
        } else {
            Err("stance")
        };
    }
    let speed = rate(w, r.key) * 1.681 / 1.605;
    let ghost = dyad(w, r, false);
    let mut a = spirit::recall(w, Stage::new(283).rate(speed).manual_voice().invincible());
    if let Some(m) = w
        .library()
        .object_motion(SPIRIT, 0)
        .and_then(|p| w.library().motion(r.key, p, ghost.stage.rate.unwrap()))
    {
        a.contact_interval = m
            .clock
            .frames
            .iter()
            .filter(|f| !f.attack_boxes.is_empty())
            .map(|f| f.end_ms - f.start_ms)
            .fold(f64::INFINITY, f64::min);
    }
    let mut b = Stage::new(284).rate(speed).hit(187, "bsfinish").frame(
        6,
        Effect::new("ultimatespeedslashfinishbs_29").at(280., 1., 55.),
    );
    b.contact_on_pose = true;
    if let Some(m) = w.library().motion(r.key, "284", speed)
        && let Some(f) = m.clock.frames.get(6)
    {
        b.contact_interval = f.end_ms - f.start_ms;
    }
    Ok(vec![a.enter(ghost), b])
}

fn ghost_frame(w: &World, t: &Track, f: i32, out: &mut Vec<Command>) {
    let solo = t.stage.name == "spirit";
    if t.value("stage") > 0. {
        if f == 0
            && let Some(at) = marker(t, 0, "finish effect")
        {
            out.push(
                Effect::new("untimatespeedslashfinishvs_00")
                    .at(at[0], at[1] + 1., at[2])
                    .into(),
            );
        }
        return;
    }
    for i in 1..=5 {
        if let Some(at) = marker(t, f, &format!("effect{i}")) {
            let suffix = if i == 1 || i == 5 { "04" } else { "03" };
            out.push(
                Effect::new(format!("ultimatespeedslashvss{i}_{suffix}"))
                    .at(at[0], at[1], at[2])
                    .into(),
            );
            out.push(Command::Install(spirit::strike(
                w,
                t,
                if i == 1 { 0 } else { i },
                if solo { "vsattack_vs" } else { "vsattack" },
            )));
            if !solo && i > 1 {
                out.push(Command::Defer);
            }
        }
    }
}
fn ghost_update(w: &World, t: &Track, out: &mut Vec<Command>) {
    let solo = t.stage.name == "spirit";
    if t.value("stage") > 0. {
        if t.value("moved") == 0. && (!solo || t.elapsed >= 19.5) {
            let dx = field(record(t.request().key), 10);
            out.extend([
                Command::Local("moved", 1.),
                Command::Move([dx, 0., 0.]),
                Command::Rebase,
            ]);
        }
    } else if t.elapsed >= t.limit {
        spirit::phase(w, t, 1, 1., out);
        out.push(Command::Install(spirit::strike(
            w,
            t,
            1,
            if solo { "vsfinish_vs" } else { "vsfinish" },
        )));
        if !solo {
            out.push(Command::Defer);
        }
    }
}

fn paired(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let m = record(t.request().key);
    match (t.object, t.index, s) {
        (None, 0, Signal::Frame(f)) => {
            for i in 1..=5 {
                if marker(t, f, &format!("slash{i}")).is_none() {
                    continue;
                }
                let id = 109061810 + i;
                let path = w.library().object_attack(id, 0).unwrap_or_default();
                let mut blade = Spawn::new(id, "")
                    .strike(Strike::new(path, "bsattack"))
                    .at(0., 1., 0.)
                    .rate(t.rate)
                    .next_update();
                blade.stage.previous_interval = true;
                out.push(blade.into());
            }
        }
        (None, 1, Signal::Update) if t.frame >= 6 => {
            let (v, a) = (field(m, 8), field(m, 9));
            let ms = t.value("lunge") + w.dt();
            let sec = ms / 1000.;
            let u = sec.min((-1000. * v / a).trunc() / 1000.);
            let dx = u * (v + a * u / 2.) + (sec - u) * (v + a * u);
            out.extend([
                Command::Local("lunge", ms),
                Command::Position([
                    t.from.x + t.pose.dir as f64 * dx.round(),
                    t.pose.y,
                    t.pose.z,
                ]),
            ]);
        }
        (Some(109061811..=109061815), _, Signal::Contact(_)) => out.push(Command::PauseCaster),
        (Some(SPIRIT), _, Signal::Enter) if t.stage.name == "spirit" => {
            out.push(Command::Set("lastSpirit", t.origin.entity as f64))
        }
        (Some(SPIRIT), _, Signal::Frame(f)) => ghost_frame(w, t, f, out),
        (Some(SPIRIT), _, Signal::Update) => ghost_update(w, t, out),
        (Some(SPIRIT), _, Signal::Clock)
            if t.stage.name != "spirit" && t.value("stage") > 0. && t.value("moved") == 0. =>
        {
            out.push(Command::ClockAt(-w.dt()))
        }
        _ => {}
    }
}

pub(super) fn infinity(w: &World, r: Request) -> Vec<Stage> {
    let m = record(r.key);
    vec![
        spirit::recall(w, Stage::new(300).rate(1.).invincible()).enter(
            Spawn::new(DOUBLE, "")
                .at(field(m, 0), field(m, 1), 0.)
                .life(f64::INFINITY),
        ),
        Stage::new(301)
            .rate(1.)
            .invincible()
            .frame(0, Effect::new("infinitykillingattack_00")),
        Stage::new(302).rate(1.).frame(
            1,
            Effect::new("infinitykillingendscreen_01")
                .depth(2)
                .draw_scale(1.25529408, 1.)
                .at(24., -179., 0.),
        ),
    ]
}
fn cleave(w: &World, t: &Track, f: i32, out: &mut Vec<Command>) {
    let r = t.request();
    for event in t.motion.markers.iter().filter(|m| m.frame == f) {
        let (id, key, index) = match event.tag.as_str() {
            "hit 1" => (109061932, "crash", 0),
            "multi hit 1" => (109061933, "bsattack", 0),
            "hit 2" => (109061932, "vsattack", 1),
            "multi hit 2" => (109061934, "bvsattack", 0),
            "hit 3" => (109061932, "finish_crash", 2),
            "hit finish" => (109061932, "finish_slash", 3),
            "hit finish 2" => (109061932, "finish_exp", 4),
            _ => continue,
        };
        let path = w.library().object_attack(id, index).unwrap_or_default();
        let Some(m) = w
            .library()
            .object_motion(id, 0)
            .and_then(|path| w.library().motion(r.key, path, 1.))
        else {
            continue;
        };
        let n = multi(w, r, key).0;
        let interval = m.clock.frames[0].end_ms / n as f64;
        out.push(
            Spawn::new(id, "")
                .strike(Strike::new(path, key))
                .pulses(n, interval)
                .frame_boxes()
                .into(),
        );
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.skill() == 337 {
        return paired(w, t, s, out);
    }
    match (t.object, t.index, s) {
        (None, 1, Signal::Frame(f)) => cleave(w, t, f, out),
        (Some(DOUBLE), _, Signal::Update) if t.value("stage") == 0. => {
            if let Some(a) = w.active().filter(|a| a.origin.cast == t.origin.cast) {
                if a.index == 2 {
                    out.push(Command::Show);
                    spirit::phase(w, t, 1, 1., out);
                } else if t.elapsed >= t.motion.clock.duration_ms {
                    out.push(Command::Hide);
                }
            } else {
                out.push(Command::Next);
            }
        }
        (Some(DOUBLE), _, Signal::Frame(f)) if marker(t, f, "BusyEnd").is_some() => out.extend([
            Effect::new("infinitykillingendvs_white").attach().into(),
            Effect::new("vengeancespirit_auraloop").attach().into(),
        ]),
        _ => {}
    }
}
