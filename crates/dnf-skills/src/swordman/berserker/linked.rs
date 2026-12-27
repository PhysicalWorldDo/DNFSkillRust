//! Snatch and Crusher resolve the queued expenditure only at the explosion marker.
use super::advanced::{blood_rate, pull};
use super::*;
use crate::{common::area::strongest_in_reach, profile::*, registry::linked};

const RAVE_ATTRACTION: u32 = 109130143;
const RAVE_VP2_SCALE: f64 = 1.3;

fn bloody_rave(r: Request, rate: f64) -> Vec<Stage> {
    // The attraction makes contact, but the 20041 slash owns the attack.
    let mut pull = Strike::new(51, "").pause(0.);
    pull.sound = Some(String::new());
    if r.variant == 1 {
        let body = |motion: u32| {
            Stage::new(motion)
                .rate(rate)
                .at(0., Command::Trigger("raveStart"))
        };
        return vec![
            body(385)
                .frame(0, Effect::new("bloodyravevpstartbottom_00").depth(-3))
                .frame(0, Effect::new("bloodyravevpstartfront_02")),
            body(386).strike(pull),
        ];
    }

    // 7142 reports 148.6% for the body and 100% for the floor and impact.
    let floor = Effect::new("bloodyravebottom_00").depth(-3).rate(1.);
    let back = Effect::new("bloodyraveback_01").behind();
    let stage = |motion: u32| Stage::new(motion).whole().rate(rate);
    if r.variant != 2 {
        return vec![
            stage(363)
                .strike(pull)
                .on(
                    When::Marker("Create Front Effect"),
                    Effect::new("bloodyravefront_17").attach(),
                )
                .on(When::Marker("Create Bottom Effect"), floor)
                .on(When::Marker("Create Back Effect"), back.attach()),
        ];
    }

    let mut front = Effect::new("bloodyravefrontstartcp_13");
    front.group = Some(RAVE_ATTRACTION);
    front.hold_last = true;
    let mut attraction = Strike::new("", "").pause(0.);
    attraction.sound = Some(String::new());
    let vortex = Spawn::new(RAVE_ATTRACTION, "")
        .strike(attraction)
        .at(0., 0., 100.)
        .rate(rate)
        .scale(RAVE_VP2_SCALE)
        .life(f64::INFINITY)
        .next_update();
    let mut stages = vec![
        stage(374)
            .on(When::Marker("Create Front Effect"), front)
            .on(When::Marker("Create Front Effect"), vortex)
            .on(When::Marker("Create Bottom Effect"), floor),
        stage(375).hold(1., field(record(r.key), 14)),
        stage(376)
            .on(
                When::Marker("Create Front Effect"),
                Effect::new("bloodyravefrontendcp_00"),
            )
            .on(When::Marker("Create Back Effect"), back),
    ];
    for stage in &mut stages {
        stage.reduction = 0.8;
    }
    stages
}

fn stop_attraction(out: &mut Vec<Command>) {
    out.push(Command::RemoveObjects(RAVE_ATTRACTION));
    out.push(Command::ClearLayers(Some(RAVE_ATTRACTION)));
}

pub(super) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    let v = r.variant;
    let speed = rate(w, r.key);
    Ok(match r.key.id {
        79 => bloody_rave(r, blood_rate(w, r)),
        279 => {
            let rate = if v == 2 { 1. } else { speed };
            let mut start = Stage::new(194).rate(rate);
            let mut dash = if v == 2 {
                let reach = 700.;
                let i = strongest_in_reach(w, reach, reach).ok_or("范围内没有可锁定的目标")?;
                let p = w.actor().pose;
                let relative = (w.targets()[i].pose.x - p.x) * p.dir as f64;
                // A rear lock preserves Cast facing and turns only for Catch.
                // The approach stops short on the caster's side of the target.
                let gap = field(record(r.key), 2);
                let dx = if relative < 0. {
                    start = start.exit(Command::Face(-p.dir));
                    relative + gap
                } else {
                    relative - gap
                };
                start = start.dx(dx).enter(Command::Local("lock", i as f64));
                Stage::new(196).strike(Strike::new(112, "attack").pause(0.))
            } else {
                Stage::new(195).hit(111, "attack").dx(80.)
            };
            dash = dash
                .rate(rate)
                .frame(0, Effect::new("bloodsnatchdash_dust").behind());
            if v == 2 {
                dash = dash
                    .frame(0, Effect::new("bloodsnatchdash_01").at(-40., 0., 0.))
                    .frame(0, Effect::new("vpbloodsnatchtrail_00").behind());
            }
            let finish = w
                .library()
                .motion(r.key, "199", rate)
                .ok_or("missingMotion")?;
            let spin = w
                .library()
                .motion(r.key, "198", rate)
                .ok_or("missingMotion")?;
            let fire = finish
                .markers
                .iter()
                .find(|m| m.tag == "fire")
                .map_or(finish.clock.duration_ms, |m| {
                    finish.frame_start(m.frame as usize)
                });
            start = start
                .enter(Command::Local(
                    "spinTime",
                    spin.clock.duration_ms - spin.frame_start(2),
                ))
                .enter(Command::Local("landing", finish.frame_start(4)))
                .enter(Command::Local(
                    "gripTime",
                    spin.clock.duration_ms + fire + 3. * 19.5,
                ));
            vec![
                start,
                dash,
                Stage::new(198).rate(rate),
                Stage::new(199).rate(rate),
            ]
        }
        348 => vec![
            Stage::new(349)
                .strike(Strike::new(203, "").pause(10.))
                .frame(3, Effect::new("brutalcrusherreadybottom_00").depth(-3)),
        ],
        _ => return Err("unknown"),
    })
}

const CRUSHER_MAIN: u32 = 109128443;
const CRUSHER_A: u32 = 109128444;
const CRUSHER_B: u32 = 109128445;

fn crusher_blast(id: u32, path: &str, scale: f64, start: f64) -> Spawn {
    Spawn::new(id, "attack")
        .path(path)
        .scale(scale)
        .frame_boxes()
        .map_hit(|s| s.pause(10.))
        .on(When::Enter, Command::Local("crusherStart", start))
}

fn crusher_vp1(w: &World, r: Request, x: f64) -> Vec<Command> {
    let m = record(r.key);
    let scale = field(m, 6) / 100.;
    let mut center = w.actor().pose;
    center.x += center.dir as f64 * x;
    center.z = 0.;
    // Only the main blast has separate back and floor layers, at the
    // caster's rate before the speed buff.
    let speed = rate(w, r.key);
    let layer = |path: &str, depth| {
        Command::EffectAt(
            center,
            Effect::new(path).depth(depth).scale(scale).rate(speed),
        )
    };
    vec![
        crusher_blast(CRUSHER_MAIN, "brutalcrusherattackfront_01", scale, w.now())
            .from(center)
            .into(),
        layer("brutalcrusherattackback_00", -1),
        layer("brutalcrusherattackbottom_00", -3),
        Command::Buff("crusher", field(m, 15)),
    ]
}

fn crusher_children(w: &World, t: &Track, out: &mut Vec<Command>) {
    let m = record(t.request().key);
    let step = field(m, 10) / field(m, 8);
    let lane = field(m, 11) / 2.;
    let interval = field(m, 9);
    // Both timers run from the main object's first update. B is in the far
    // lane, drawn between the floor and back layers, behind the main blast.
    for (id, path, index, dy, depth) in [
        (
            CRUSHER_A,
            "brutalcrushertalismanattackafront_01",
            1,
            lane,
            1,
        ),
        (
            CRUSHER_B,
            "brutalcrushertalismanattackbfront_01",
            2,
            -lane,
            -2,
        ),
    ] {
        let mut child = crusher_blast(id, path, t.scale, t.start)
            .from(t.pose)
            .at(step * f64::from(index), dy, 0.)
            .depth(depth);
        // With overlapping boxes the latest blast takes the hit stop.
        child.stage.order = -index;
        out.push(Command::Schedule(
            w.now() + interval * f64::from(index),
            vec![child.into()],
        ));
    }
}

// The three ANI boxes advance independently, but 7142 records targets on
// the main object's nine 70 ms pulses, including hits delivered by A or B.
fn crusher_pulse(w: &World, t: &Track, out: &mut Vec<Command>) {
    if t.motion
        .clock
        .frames
        .get(t.frame as usize)
        .is_none_or(|f| f.attack_boxes.is_empty())
    {
        return;
    }
    let m = record(t.request().key);
    let pulse = ((w.now() - t.value("crusherStart")) / field(m, 13))
        .floor()
        .min(field(m, 12) - 1.);
    let reset = t.value("crusherPulse") != pulse;
    if reset {
        out.extend([Command::Clear, Command::Local("crusherPulse", pulse)]);
    }
    for sibling in w.objects().iter().map(|o| &o.track) {
        if sibling.origin.cast == t.origin.cast
            && matches!(sibling.object, Some(CRUSHER_MAIN | CRUSHER_A | CRUSHER_B))
            && sibling.value("crusherPulse") == pulse
        {
            for &i in &sibling.targets {
                if reset || !t.targets.contains(&i) {
                    out.push(Command::Remember(i));
                }
            }
        }
    }
}

fn explosion(w: &World, r: Request, x: f64) -> Vec<Command> {
    let v = r.variant;
    let m = record(r.key);
    let ground = -w.actor().pose.z;
    match r.key.id {
        81 => super::outrage::crater(w, r, x),
        279 => vec![
            Spawn::new(26725, "finish")
                .at(x, 0., ground)
                .scale(if v == 1 { 1.2 } else { 1. })
                .map_hit(|s| s.pause(30.))
                .into(),
        ],
        348 if v == 1 => crusher_vp1(w, r, x),
        348 => {
            let mut obj = Spawn::new(109107002, "attack")
                .path("brutalcrusherattackfront_01")
                .at(x, 0., ground)
                .strike(Strike::new(203, "attack").pause(10.))
                .scale(if v == 2 { 1.15 } else { 1. })
                .pulses(field(m, 3) as u32, field(m, 4));
            if v == 0 {
                // 7142 resets the ordinary blast every 70 ms from registration.
                // Each impact freezes its animation for 10 ms, but not this timer.
                obj = obj.frame_boxes().scene_clock();
            }
            vec![obj.into()]
        }
        _ => vec![],
    }
}
fn queue(w: &World, t: &Track, out: &mut Vec<Command>) {
    let snatch = t.skill() == 279;
    if t.variant() != if snatch { 1 } else { 2 } || t.value("fired") != 0. || t.value("burst") != 0.
    {
        out.push(Command::Refuse("window"));
        return;
    }
    let id = match (snatch, w.held("down")) {
        (true, false) => 348,
        (false, true) => 279,
        _ => 81,
    };
    out.push(if w.cooldown(id) > 0. {
        Command::Refuse("cooldown")
    } else if id == 81 && !w.has("frenzy") {
        Command::Refuse("需要血之狂暴")
    } else {
        Command::Local("burst", id as f64)
    });
}
fn fire(w: &World, t: &Track, f: i32, out: &mut Vec<Command>) {
    let snatch = t.skill() == 279;
    if t.value("fired") != 0. {
        return;
    }
    let Some(a) = t.marker(f, if snatch { "fire" } else { "create boom" }) else {
        return;
    };
    out.push(Command::Local("fired", 1.));
    out.extend(explosion(
        w,
        t.request(),
        a.first()
            .copied()
            .unwrap_or(if snatch { 70. } else { 144. }),
    ));
    let id = t.value("burst") as u32;
    let tag = match id {
        81 => "createOutRageBreak",
        279 => "createBloodSnatch",
        348 => "createBrutalCrusher",
        _ => return,
    };
    if let Some(offset) = t.marker(f, tag)
        && let Some(r) = linked(w, id, Some(0))
    {
        out.push(Command::Parallel(
            r,
            explosion(w, r, offset.first().copied().unwrap_or(0.)),
        ));
    }
}
fn release(w: &World, t: &Track, out: &mut Vec<Command>) {
    for (i, tgt) in w.targets().iter().enumerate() {
        if tgt.statuses.contains_key("grab") && t.value("caught") > 0. {
            out.push(Command::Release(i));
        }
    }
}
fn snatch(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let v = t.variant();
    match s {
        Signal::Contact(i) if t.index == 1 => {
            let tgt = &w.targets()[i];
            if tgt.mode == "ungrabbable"
                || tgt.control_immune
                || v == 2 && i != t.value("lock") as usize
            {
                return;
            }
            out.extend([
                Command::Local("caught", 1.),
                Command::Status(
                    i,
                    "grab",
                    t.limit - t.elapsed + t.freeze + t.value("gripTime"),
                ),
            ]);
        }
        Signal::Exit if t.index == 1 && v != 1 && t.value("caught") == 0. => {
            out.push(Command::StopAfter)
        }
        Signal::Enter if t.index == 2 => out.push(Command::Local("hopFrom", t.from.x)),
        Signal::Travel if t.index >= 2 => {
            let start = if t.index == 2 { t.frame_start(2) } else { 0. };
            if t.elapsed < start {
                return;
            }
            let duration = t.value("spinTime");
            let ms = (if t.index == 3 { duration } else { 0. }) + t.elapsed - start;
            let u = (ms / (duration + t.value("landing"))).min(1.);
            let step = field(record(t.request().key), 12);
            out.push(Command::Position([
                t.value("hopFrom") + t.pose.dir as f64 * (step * u).round(),
                t.pose.y,
                (step * 4. * u * (1. - u)).round(),
            ]));
        }
        Signal::Frame(f) => {
            if t.index == 1 && v == 2 && t.marker(f, "AttackStart").is_some() {
                out.push(Command::Limit(t.elapsed));
            }
            for m in t.motion.markers.iter().filter(|m| m.frame == f) {
                if m.tag == "fire" {
                    release(w, t, out);
                }
                if (m.tag == "hold" || m.tag.starts_with("tell pos "))
                    && let [x, y, z, ..] = m.values[..]
                {
                    for (i, target) in w.targets().iter().enumerate() {
                        if target.statuses.contains_key("grab") {
                            out.push(Command::MoveTarget(
                                i,
                                [t.pose.x + t.pose.dir as f64 * x, t.pose.y + y, t.pose.z + z],
                            ));
                        }
                    }
                }
            }
            if t.index == 3 {
                fire(w, t, f, out);
            }
        }
        Signal::Interrupt => release(w, t, out),
        _ => {}
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match (t.skill(), t.object, s) {
        (79, None, Signal::Button("linked")) if t.variant() == 1 && t.index == 0 => {
            if t.value("queued") == 0.
                && let Some(r) = linked(w, 237, Some(0))
            {
                out.extend([
                    Command::Local("queued", 1.),
                    Command::Parallel(r, vec![Spawn::new(38002, "attack").radius(205.).into()]),
                ]);
            } else {
                out.push(Command::Refuse("window"));
            }
        }
        (79, Some(RAVE_ATTRACTION), Signal::Update) => pull(w, out),
        (79, None, Signal::Interrupt) if t.variant() == 2 => stop_attraction(out),
        (79, None, Signal::Update) if t.index == 0 && t.variant() != 2 => {
            if if t.variant() == 1 {
                t.frame < 6
            } else {
                t.fraction() < 0.65
            } {
                pull(w, out);
            }
        }
        (79, None, Signal::Frame(_) | Signal::Trigger("raveStart")) => {
            let f = match s {
                Signal::Frame(0) if t.variant() == 1 => return,
                Signal::Frame(f) => f,
                _ => {
                    // 7142 registers the opening ANI layers at entry and
                    // again on the first update. Only the latter fires 20041.
                    out.extend(
                        w.library()
                            .draws(&t.motion.clock.path, 0)
                            .into_iter()
                            .map(Command::Effect),
                    );
                    0
                }
            };
            if let Some([x, y, z, ..]) = t.marker(f, "Create Slash") {
                let slash = Spawn::new(20041, "attack")
                    .at(*x, *y, *z)
                    .map_hit(|s| s.pause(60.));
                let slash = match t.variant() {
                    1 => slash.motion(1),
                    2 => {
                        stop_attraction(out);
                        slash.next_update().scale(RAVE_VP2_SCALE)
                    }
                    _ => slash.next_update(),
                };
                out.push(slash.into());
            }
        }
        (279 | 348, None, Signal::Button("linked")) => queue(w, t, out),
        (279, None, _) => snatch(w, t, s, out),
        (348, None, Signal::Frame(f)) => fire(w, t, f, out),
        (279, Some(26725), Signal::Enter) => out.push(
            Effect::new("bloodsnatchboomb_02")
                .behind()
                .scale(t.scale)
                .into(),
        ),
        (348, Some(CRUSHER_MAIN), Signal::Enter) => crusher_children(w, t, out),
        (348, Some(CRUSHER_MAIN | CRUSHER_A | CRUSHER_B), Signal::Update) => {
            crusher_pulse(w, t, out)
        }
        (348, Some(109107002), Signal::Enter) => {
            for (suffix, d) in [("back", -1), ("bottom", -3)] {
                out.push(
                    Effect::new(format!("brutalcrushertalismanattacka{suffix}_00"))
                        .depth(d)
                        .rate(rate(w, t.request().key))
                        .scale(t.scale)
                        .into(),
                );
            }
        }
        _ => {}
    }
}
