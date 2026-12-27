//! Handling Sword. Five visible escorts share the reserve owned by the
//! summoning cast. Their finishing attack continues during later actions.
use super::*;
use crate::common::group::multi;
use dnf_sim::{Pose, world::Target};

const ESCORT: &str = "swordEscort";
const RELEASE: &str = "swordRelease";
const START: &str = "handlingsword_finish_start_sword_normal_a";

pub(super) fn plan() -> Stage {
    Stage::new(157).rate(1.).manual_media().invincible().enter(
        Effect::new("handlingswordstartbottom_00")
            .rate(1.)
            .depth(-3),
    )
}

fn shot(delay: f64, y: f64) -> Spawn {
    Spawn::new(25576, "")
        .path("handlingsword_flyingsword_eff_b")
        .at(20., y, 0.)
        .speed(430.)
        .delay(delay)
        .strike(Strike::new("", 1))
}

const PENDING: &str = "swordRegroup";
const LAUNCH: &str = "handlingsword_launch_eff_g";
const FLIGHT: &str = "handlingsword_flyingsword_eff_b";
const RETURN: &str = "handlingsword_returning_sword_normal_e";
// World currently models the fixed 7142 training room only. Its two prop
// contact points are not damageable targets or finisher candidates.
const PROPS: [[f64; 3]; 2] = [[1400., 200., 33.], [140., 290., 33.]];

// The 245 attack1 multi table permits up to 30 shots. Clamp the reserve
// to the timer's local storage even if future tables raise that limit.
// Positive values select a combat target, negative ones a room prop.
const AIMS: [&str; 30] = [
    "aim0", "aim1", "aim2", "aim3", "aim4", "aim5", "aim6", "aim7", "aim8", "aim9", "aim10",
    "aim11", "aim12", "aim13", "aim14", "aim15", "aim16", "aim17", "aim18", "aim19", "aim20",
    "aim21", "aim22", "aim23", "aim24", "aim25", "aim26", "aim27", "aim28", "aim29",
];

fn motion(kind: &str, slot: usize) -> String {
    let suffix = (b'a' + slot as u8 - 1) as char;
    format!("handlingsword_{kind}_sword_normal_{suffix}")
}

fn guard(slot: usize, life: f64, y: f64) -> Spawn {
    let mut blade = Spawn::new(25576, "")
        .path(motion("stand", slot))
        .follow()
        .at(0., y, 0.)
        .life(life)
        .depth(-1)
        .on(When::Enter, Command::Local("slot", slot as f64));
    blade.stage.substep_while_idle = true;
    blade.stage.contact_interval = 4.2;
    blade
}

fn summon(t: &Track, w: &World, out: &mut Vec<Command>) {
    let r = t.request();
    let m = record(r.key);
    let life = row(m, r.level, 0);
    for o in w.objects() {
        if o.track.object == Some(25576) && o.track.value("restored") != 0. {
            out.push(Command::RemoveEntity(o.track.origin.entity));
        }
    }
    out.push(Command::Buff("swords", life));
    out.push(Command::Set("swordFinish", 0.));
    out.push(
        Stage::timer(ESCORT, life)
            .enter(Command::Local(
                "remaining",
                (multi(w, r, "attack1").0 as usize).min(AIMS.len()) as f64,
            ))
            .timeline(),
    );
    for slot in 1..=5 {
        out.push(guard(slot, life, field(m, 20)).into());
    }
}

fn guards<'a>(w: &'a World, cast: u64) -> impl Iterator<Item = &'a Track> {
    w.objects()
        .iter()
        .map(|o| &o.track)
        .filter(move |b| b.origin.cast == cast && b.object == Some(25576) && b.value("slot") != 0.)
}

fn covers(t: &Track, point: [f64; 3]) -> bool {
    dnf_sim::world::attack_bounds(t)
        .into_iter()
        .any(|b| (0..3).all(|i| (b[i]..=b[i + 3]).contains(&point[i])))
}

fn victim_at(w: &World, id: f64) -> Option<&Target> {
    w.targets()
        .get((id as usize).checked_sub(1)?)
        .filter(|a| a.hp > 0 && a.mode != "immune")
}

fn aim(w: &World, id: f64) -> Option<[f64; 3]> {
    if id < 0. {
        return PROPS.get(((-id) as usize).checked_sub(1)?).copied();
    }
    let a = victim_at(w, id)?;
    Some([a.pose.x, a.pose.y, a.pose.z + (a.hurt()[5] * 0.7).trunc()])
}

fn change(path: String, rate: f64) -> [Command; 2] {
    // ObjectMotion normally ends a passive at the last frame. Here the
    // escort timer owns it across several independent clips.
    [
        Command::ObjectMotion(path, rate),
        Command::Limit(f64::INFINITY),
    ]
}

fn flying(w: &World, t: &Track, out: &mut Vec<Command>) {
    let m = record(t.request().key);
    let done = t.elapsed >= t.motion.clock.duration_ms;
    let slot = t.value("slot") as usize;
    match t.stage.motion.as_str() {
        LAUNCH if done => {
            let Some([x, y, z]) = aim(w, t.value("aim")) else {
                if t.value("recall") != 0. {
                    out.push(Command::Finish);
                } else {
                    out.push(Command::Local("slot", 5.));
                    out.extend(change(RETURN.into(), 1.));
                }
                return;
            };
            let path = w.library().object_attack(25576, 0).unwrap_or("");
            out.extend([
                Command::Local("x", x),
                Command::Local("y", y),
                Command::Local("z", z),
                Command::Position([x, y, z]),
                Command::Local("propHit", 0.),
            ]);
            out.extend(change(FLIGHT.into(), 1.));
            out.push(Command::Install(Strike::new(path, 1)));
        }
        FLIGHT if t.hidden => {
            if w.now() >= t.value("returnAt") {
                out.extend([Command::Show, Command::Local("slot", 5.)]);
                out.extend(change(RETURN.into(), 1.));
            }
        }
        FLIGHT if done => {
            if t.value("recall") != 0. {
                out.push(Command::Finish);
            } else {
                out.extend([
                    Command::Close,
                    Command::Hide,
                    Command::Local("returnAt", w.now() + row(m, t.request().level, 3)),
                ]);
            }
        }
        FLIGHT => {
            out.push(Command::Position([
                t.value("x"),
                t.value("y"),
                t.value("z"),
            ]));
            if t.value("aim") < 0. && t.value("propHit") == 0. && t.frame >= 1 {
                out.extend([Command::Local("propHit", w.now()), Command::Pause(50.)]);
            }
        }
        RETURN if done => out.extend(change(motion("stand", 5), 1.)),
        path if done && path.starts_with("handlingsword_lifting_") => {
            out.push(Command::Local("slot", (slot - 1) as f64));
            out.extend(change(motion("stand", slot - 1), 1.));
        }
        _ => out.push(Command::Face(w.actor().pose.dir)),
    }
}

// Pentastrike rechecks the same attack object several times. Only collect
// prop contacts once per actual pulse, when its attack volume is live.
fn collect(w: &World, t: &Track, out: &mut Vec<Command>) {
    let mut tail = t.value("queued") as usize;
    let head = t.value("fired") as usize;
    let limit = head
        .saturating_add(t.value("remaining") as usize)
        .min(AIMS.len());
    if tail >= limit {
        return;
    }
    let mut push = |id: f64, out: &mut Vec<Command>| {
        if tail < limit {
            out.push(Command::Local(AIMS[tail], id));
            tail += 1;
        }
    };
    let area = w.active().is_some_and(|a| a.skill() == 114);
    for (i, target) in w.targets().iter().enumerate() {
        let Some((at, hit)) = target.last_contact else {
            continue;
        };
        if at != w.now()
            || hit.key.job != t.request().key.job
            || hit.key.branch != t.request().key.branch
        {
            continue;
        }
        match hit.key.id {
            67 => {
                // The follow-up 20029 shares the skill number, but only
                // the first accepted body hit of the swing releases a sword.
                if let Some(a) = w.active().filter(|a| a.skill() == 67 && a.count != 0)
                    && (a.origin.cast as f64 != t.value("lastCast")
                        || a.index as f64 != t.value("lastStage"))
                {
                    out.extend([
                        Command::Local("lastCast", a.origin.cast as f64),
                        Command::Local("lastStage", a.index as f64),
                    ]);
                    push((i + 1) as f64, out);
                    break;
                }
            }
            114 | 245 if area => push((i + 1) as f64, out),
            _ => {}
        }
    }
    if area {
        for o in w.objects() {
            let a = &o.track;
            if a.origin.cast == t.origin.cast && a.value("propHit") == w.now() {
                push(a.value("aim"), out);
            }
            if a.object != Some(109062055)
                || a.skill() != 114
                || a.frame < 0
                || (t.value("pulseOwner") == a.origin.entity as f64
                    && t.value("pulse") == a.value("pulses"))
            {
                continue;
            }
            for (i, p) in PROPS.into_iter().enumerate() {
                if covers(a, p) {
                    push(-((i + 1) as f64), out);
                }
            }
            out.extend([
                Command::Local("pulseOwner", a.origin.entity as f64),
                Command::Local("pulse", a.value("pulses")),
            ]);
        }
    }
    if tail != t.value("queued") as usize {
        out.push(Command::Local("queued", tail as f64));
    }
}

fn volley(w: &World, t: &Track, out: &mut Vec<Command>) {
    collect(w, t, out);
    let head = t.value("fired") as usize;
    if head == 0 && t.value("queued") == 0. {
        return;
    }
    let ready = head < (t.value("queued") as usize).min(AIMS.len()) && t.value("remaining") > 0.;
    let m = record(t.request().key);
    let rate = if head >= row(m, t.request().level, 1) as usize {
        row(m, t.request().level, 2) / 100.
    } else {
        1.
    };
    let mut rack: Vec<_> = guards(w, t.origin.cast)
        .filter(|b| !matches!(b.stage.motion.as_str(), LAUNCH | FLIGHT))
        .collect();
    rack.sort_unstable_by_key(|b| b.value("slot") as usize);
    let mut next = 1;
    for b in rack {
        let slot = b.value("slot") as usize;
        if b.stage.motion.starts_with("handlingsword_stand_") {
            if slot == 1 && ready {
                let mut commands = vec![Command::Local("aim", t.value(AIMS[head]))];
                commands.extend(change(LAUNCH.into(), 1.));
                out.extend([
                    Command::Object(b.origin.entity, commands),
                    Command::Local("fired", head as f64 + 1.),
                    Command::Local("remaining", t.value("remaining") - 1.),
                ]);
                continue;
            }
            if slot > next {
                out.push(Command::Object(
                    b.origin.entity,
                    change(motion("lifting", slot), rate).into(),
                ));
            }
        }
        next += 1;
    }
}

fn escort(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match s {
        Signal::Update => {
            let due = w.var("swordFinish");
            if due > 0. {
                if w.now() >= due {
                    out.push(Command::Finish);
                }
                return;
            }
            volley(w, t, out);
            if let Some(a) = w.active()
                && a.skill() == 174
                && a.has_swung()
                && t.value("remaining") > 0.
                && (a.origin.cast as f64 != t.value("lastCast")
                    || a.index as f64 != t.value("lastStage"))
            {
                out.extend([
                    Command::Local("lastCast", a.origin.cast as f64),
                    Command::Local("lastStage", a.index as f64),
                    Command::Local("remaining", t.value("remaining") - 1.),
                    shot(0., 0.).into(),
                ]);
            }
        }
        Signal::Exit => {
            out.push(Command::RemoveBuff("swords"));
            let expires = t.start + t.limit;
            let flying: Vec<_> = guards(w, t.origin.cast)
                .filter(|o| matches!(o.stage.motion.as_str(), LAUNCH | FLIGHT))
                .collect();
            if !flying.is_empty() && w.actor().hp > 0 && t.elapsed < t.limit {
                for blade in flying {
                    out.push(Command::Object(
                        blade.origin.entity,
                        vec![Command::Local("recall", 1.)],
                    ));
                }
                out.push(
                    Stage::timer(PENDING, expires - w.now())
                        .enter(Command::Local("expires", expires))
                        .timeline(),
                );
            } else {
                begin_finish(w, t, expires, out);
            }
        }
        _ => {}
    }
}

fn regroup(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let expires = t.value("expires");
    if s == Signal::Exit {
        begin_finish(w, t, expires, out);
    } else if s == Signal::Update && t.value("ready") == 0. {
        let m = record(t.request().key);
        if t.elapsed < field(m, 23) {
            return;
        }
        let mut blades = guards(w, t.origin.cast);
        if blades.any(|b| matches!(b.stage.motion.as_str(), LAUNCH | FLIGHT)) {
            return;
        }
        for slot in guards(w, t.origin.cast).count() + 1..=5 {
            out.push(guard(slot, expires - w.now(), 0.).into());
        }
        out.extend([
            Command::Local("ready", 1.),
            Command::Limit((t.elapsed + field(m, 8)).min(t.limit)),
        ]);
    }
}

fn begin_finish(w: &World, t: &Track, expires: f64, out: &mut Vec<Command>) {
    for o in w.objects().iter().filter(|o| {
        o.track.origin.cast == t.origin.cast
            && o.track.object == Some(25576)
            && (o.track.strike().is_none() || o.track.value("slot") != 0.)
    }) {
        out.push(Command::RemoveEntity(o.track.origin.entity));
    }
    if w.actor().hp == 0 {
        return;
    }
    let p = w.actor().pose;
    let distance = |a: Pose| (a.x - p.x).hypot(a.y - p.y);
    let target = w
        .targets()
        .iter()
        .enumerate()
        .filter(|(_, a)| a.hp > 0 && a.mode != "immune")
        .min_by(|(_, a), (_, b)| {
            b.start_hp
                .cmp(&a.start_hp)
                .then_with(|| distance(a.pose).total_cmp(&distance(b.pose)))
        })
        .map_or(0, |(i, _)| i + 1);
    let delay = field(record(t.request().key), 23);
    let mut effect = Effect::new(START).rate(1.).at(
        (p.x - t.pose.x) * t.pose.dir as f64,
        p.y - t.pose.y,
        p.z - t.pose.z,
    );
    effect.face = Some(p.dir);
    out.push(effect.into());
    out.push(
        Stage::timer(RELEASE, delay)
            .enter(Command::Local("pursuit", target as f64))
            .enter(Command::Local("expires", expires))
            .enter(Command::Local("x", p.x))
            .enter(Command::Local("y", p.y))
            .enter(Command::Local("dir", p.dir as f64))
            .timeline(),
    );
}

fn blade(id: u32, name: &str, pose: Pose, victim: f64, expires: f64) -> Spawn {
    let mut hit = Strike::new("", 2);
    hit.sound = Some(String::new());
    let mut blade = Spawn::new(id, "")
        .path(name)
        .strike(hit)
        .from(pose)
        .on(When::Enter, Command::Local("pursuit", victim))
        .on(When::Enter, Command::Local("expires", expires));
    // The observed 25577 / 25578 updates are about 4.2 ms apart even
    // after the caster has returned to idle. Preserve their contact clock.
    blade.stage.substep_while_idle = true;
    blade.stage.contact_interval = 4.2;
    blade
}

fn release(w: &World, t: &Track, out: &mut Vec<Command>) {
    if w.actor().hp == 0 {
        return;
    }
    let index = t.value("pursuit");
    let m = record(t.request().key);
    let mut p = Pose {
        x: t.value("x") + field(m, 0) * t.value("dir"),
        y: t.value("y") + 2.,
        z: 0.,
        dir: t.value("dir") as i32,
    };
    if let Some(target) = victim_at(w, index).map(|a| a.pose) {
        p.dir = if target.x < t.value("x") { -1 } else { 1 };
        (p.x, p.y, p.z) = (target.x, target.y, target.z);
    }
    p.z += field(m, 22);
    out.push(
        blade(
            25577,
            "handlingswordfinisha_00",
            p,
            index,
            t.value("expires"),
        )
        .into(),
    );
}

fn finish(w: &World, t: &Track, id: u32, s: Signal<'_>, out: &mut Vec<Command>) {
    let victim = t.value("pursuit");
    let m = record(t.request().key);
    match (id, s) {
        (25577, Signal::Frame(10 | 12 | 14 | 16 | 19 | 21 | 23 | 25 | 28 | 30))
        | (25578, Signal::Frame(6 | 9 | 10 | 11 | 31)) => out.push(Command::Clear),
        (25577, Signal::Update) => {
            let mut p = t.pose;
            if victim > 0. {
                if t.value("locked") != 0. {
                    (p.x, p.y, p.z) = (t.value("x"), t.value("y"), t.value("z"));
                } else if let Some(q) = victim_at(w, victim).map(|a| a.pose) {
                    (p.x, p.y, p.z) = (q.x, q.y, q.z + field(m, 22));
                }
                out.push(Command::Position([p.x, p.y, p.z]));
            }
            if t.frame >= 31 && t.value("second") == 0. {
                let mut back = Effect::new("handlingswordfinishbback_00").behind().rate(1.);
                back.group = Some(25578);
                out.extend([
                    Command::Local("second", 1.),
                    blade(
                        25578,
                        "handlingswordfinishbfront_72",
                        p,
                        victim,
                        t.value("expires"),
                    )
                    .into(),
                    back.into(),
                ]);
            }
        }
        (25578, Signal::Frame(f @ (13 | 33))) => {
            let index = if f == 13 { 1 } else { 2 };
            let mut atk = Strike::new(w.library().object_attack(id, index).unwrap_or(""), 3);
            atk.sound = Some(String::new());
            out.extend([
                Command::Local("finishSlot", index as f64),
                Command::Install(atk),
            ]);
        }
        (25578, Signal::Frame(14)) if victim == 0. && PROPS.iter().any(|p| covers(t, *p)) => {
            out.push(Command::Pause(50.));
        }
        (25578, Signal::Exit) => {
            out.push(Command::ClearLayers(Some(25578)));
            let life = t.value("expires") - w.now();
            // In both manual windows all five objects get fresh IDs. This
            // is not another paid cast or another automatic finisher.
            if t.variant() == 0 && life > 0. && w.actor().hp > 0 && !w.has("swords") {
                for slot in 1..=5 {
                    out.push(
                        guard(slot, life, field(m, 20))
                            .from(w.actor().pose)
                            .on(When::Enter, Command::Local("restored", 1.))
                            .into(),
                    );
                }
            }
        }
        (_, Signal::Contact(i)) if victim == (i + 1) as f64 => {
            if id == 25577 && t.value("locked") == 0. {
                out.extend([
                    Command::Local("locked", 1.),
                    Command::Local("x", t.pose.x),
                    Command::Local("y", t.pose.y),
                    Command::Local("z", t.pose.z),
                ]);
            }
            if w.targets()[i].grabbable() {
                if t.value("finishSlot") == 2. {
                    out.push(Command::Dispel(i, "overpower"));
                } else if !w.targets()[i].statuses.contains_key("overpower") {
                    out.push(Command::Status(i, "overpower", field(m, 7)));
                }
            }
        }
        _ => {}
    }
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match t.object {
        Some(id @ (25577 | 25578)) => return finish(w, t, id, s, out),
        Some(25576) if s == Signal::Update && t.value("slot") != 0. => flying(w, t, out),
        Some(_) => {}
        None if t.stage.name == ESCORT => escort(w, t, s, out),
        None if t.stage.name == PENDING => regroup(w, t, s, out),
        None if t.stage.name == RELEASE => {
            if s == Signal::Exit {
                release(w, t, out);
            }
        }
        None => match s {
            Signal::Frame(f) if t.marker(f, "CreateSword").is_some() => summon(t, w, out),
            Signal::Exit if t.variant() != 0 => {
                let count = multi(w, t.request(), "attack1").0.min(30);
                for i in 0..count {
                    out.push(
                        shot((i / 5 * 160 + i % 5 * 26) as f64, (i % 5) as f64 * 9. - 18.).into(),
                    );
                }
                out.push(Command::Set("swordFinish", w.now() + 1100.));
            }
            _ => {}
        },
    }
}
