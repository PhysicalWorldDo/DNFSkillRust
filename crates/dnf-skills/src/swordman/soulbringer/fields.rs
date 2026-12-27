use super::*;
use crate::common::area::gather;

fn locked(i: usize, key: &str) -> Spawn {
    Spawn::new(30582, "")
        .strike(Strike::new(-1, key).pause(0.))
        .hide()
        .lock(i)
        .life(65.)
}
fn in_range(w: &World, t: &Track, radius: f64) -> Vec<usize> {
    w.targets()
        .iter()
        .enumerate()
        .filter(|(_, a)| {
            a.hp > 0
                && a.mode != "immune"
                && (a.statuses.contains_key("ghostMark")
                    || (a.pose.x - t.pose.x).abs() <= radius
                        && (a.pose.y - t.pose.y).abs() <= radius / 3.)
        })
        .map(|(i, _)| i)
        .collect()
}
fn cutters(w: &World, r: Request) -> Vec<usize> {
    let p = w.actor().pose;
    let dist = field(record(r.key), 16);
    w.targets()
        .iter()
        .enumerate()
        .filter(|(_, a)| {
            a.hp > 0
                && a.mode != "immune"
                && (a.statuses.contains_key("darkFlame")
                    || (a.pose.x - p.x).abs() <= dist && (a.pose.y - p.y).abs() <= dist / 3.)
        })
        .map(|(i, _)| i)
        .collect()
}
const RASA_CIRCLE: &str = "newsummoncirclerasastart_00";
// Group 0 belongs to the body. Attachments use the target index plus one.
const RASA_CIRCLE_GROUP: u32 = u32::MAX;
const RASA_BODY: &str = "newsummonghostrasabodystart_00";
const RASA_END: &str = "newsummonghostrasabodyend_00";
const RASA_MINI: &str = "newsummonghostminirasabodystart_00";
// The stationary attachment is in the job library, outside the skill's clip list.
const RASA_MINI_LOOP: &str = "passiveobject/character/swordman/animation/summonghost/rasa/newsummonghostminirasabodyloop_00.ani";

fn rasa_loop(name: &str) -> Effect {
    let mut e = Effect::new(name);
    e.hold_last = true;
    e.bound = true;
    e
}

fn rasa_field(w: &World, r: Request, n: u32, period: f64) -> Stage {
    let active = n as f64 * period;
    let scale = if r.variant == 1 { 1.4 } else { 1. };
    let clip = |name: &str| w.library().motion(r.key, name, 1.);
    let duration = |name: &str| clip(name).map_or(0., |m| m.clock.duration_ms);
    let circle = clip(RASA_CIRCLE);
    // Flag 1 on frame 3 starts the figure while the floor is still appearing.
    let body_at = circle.as_ref().map_or(0., |m| m.frame_start(3));
    let loop_at = circle.map_or(0., |m| m.clock.duration_ms);
    let mut floor = rasa_loop("newsummoncirclerasaloop_00");
    floor.group = Some(RASA_CIRCLE_GROUP);
    let mut body = rasa_loop("newsummonghostrasabodyloop_00");
    body.group = Some(0);
    let fade = duration(RASA_END);
    Stage::timer("rasa", active + fade)
        .enter(Command::Move([field(record(r.key), 10), 0., 0.]))
        .enter(Command::Local("rasaFade", fade))
        .enter(Command::Local("rasaAttachEnd", active + period))
        .enter(Effect::new(RASA_CIRCLE).depth(-3).scale(scale))
        .at(loop_at, floor.depth(-3).scale(scale))
        .at(body_at, Effect::new(RASA_BODY))
        .at(body_at + duration(RASA_BODY), body)
        .pulses("plague", period, period, n)
        .at(active, Command::ClearLayers(Some(0)))
        .at(active, Effect::new(RASA_END))
}

// An attachment has its own entry clock, even for a target that walks in late.
// Its exit is a new, unbound draw that outlives both the loop and the floor.
fn rasa_attachment(w: &World, t: &Track, i: usize) -> Command {
    let r = t.request();
    let data = |k| field(record(r.key), k);
    let start = w.library().motion(r.key, RASA_MINI, 1.);
    let follow = start.as_ref().map_or(0., |m| m.frame_start(1));
    let idle = start.map_or(0., |m| m.clock.duration_ms);
    let mut entry = Effect::new(RASA_MINI);
    let mut attached = rasa_loop(RASA_MINI_LOOP);
    for fx in [&mut entry, &mut attached] {
        fx.group = Some(i as u32 + 1);
        fx.bound = true;
        fx.target = Some(i);
    }
    let mut exit =
        Effect::new("newsummonghostminirasabodyend_00").at(-data(14), data(15), data(16));
    exit.target = Some(i);
    Stage::timer("rasaMini", t.value("rasaAttachEnd") - t.elapsed)
        .enter(Command::Remember(i))
        .enter(Command::Local("followAt", follow))
        .enter(entry)
        .at(idle, attached)
        .exit(exit)
        .timeline()
}

// The twelve VP1 units leave in world-space directions. Facing changes only
// the field center. The early 7142 samples give these approximate slopes.
const RASA_RAYS: [(f64, f64); 12] = [
    (1., 0.),
    (2., 1.),
    (4., 5.),
    (0., 1.),
    (-4., 5.),
    (-2., 1.),
    (-1., 0.),
    (-2., -1.),
    (-4., -5.),
    (0., -1.),
    (4., -5.),
    (2., -1.),
];

fn rasa_spread(t: &Track, speed: f64, out: &mut Vec<Command>) {
    use dnf_sim::world::{edge, lane};

    let (dx, dy) = RASA_RAYS[t.value("rasaRay") as usize];
    // The unobstructed horizontal unit travels 550 from either origin.
    // Stop the whole ray on a room limit instead of sliding along the wall.
    let step = (speed * t.active_ms / 1000.).min(550.) / dx.hypot(dy);
    let x = t.from.x + step * dx;
    let y = t.from.y + step * dy;
    let pos = if edge(x) == x && lane(y) == y {
        [x, y, t.from.z]
    } else {
        [t.previous.x, t.previous.y, t.from.z]
    };
    out.extend([
        Command::Face(if dx < 0. { -1 } else { 1 }),
        Command::Position(pos),
    ]);
}

fn rasa(w: &World, r: Request) -> Vec<Stage> {
    let data = |i| field(record(r.key), i);
    let mut stage = Stage::new(184)
        .rate((rate(w, r.key) * 100.).floor() / 100.)
        .enter(Command::Recall(vec![75]))
        .enter(Command::Set("lastGhost", 75.));
    if r.variant == 2 {
        stage = stage.enter(Spawn::new(109128985, "").x(data(19)).follow());
    } else {
        let (n, period) = multi(w, r, "attack");
        if r.variant == 1 {
            for i in 0..RASA_RAYS.len() {
                stage = stage.enter(
                    Spawn::new(109128981, "")
                        .x(data(10))
                        .life(n as f64 * period)
                        .on(When::Enter, Command::Local("rasaRay", i as f64)),
                );
            }
        }
        stage = stage.enter(rasa_field(w, r, n, period).timeline());
    }
    vec![Stage::new(183).rate(cast_rate(w, r, 183)), stage]
}
fn slash(w: &World, r: Request) -> Vec<Stage> {
    let data = |i| field(record(r.key), i);
    if r.variant == 1 {
        return vec![
            Stage::new(413),
            Stage::new(414)
                .hit(209, "slash4")
                .dx(if w.x_axis() != 0 { 155. } else { 30. })
                .scale(1.3),
        ];
    }
    if r.variant == 0 {
        let mut stages = vec![Stage::new(166)];
        for i in 0..4 {
            stages.push(
                Stage::new(167 + i).strike(
                    Strike::new(103 + i, format!("slash{}", i + 1))
                        .pulses(if i < 3 { 2 } else { 1 }, 55.),
                ),
            );
        }
        return stages;
    }
    let mut start = Stage::new(391).rate(cast_rate(w, r, 391));
    if w.has("keiga") {
        start = start.enter(Command::Buff("kallaGuard", data(4))).enter(
            Stage::timer("kallaGuard", data(4))
                .enter(
                    Effect::new("newghoststepdashbackeffect_00")
                        .rate(1.)
                        .behind()
                        .attach(),
                )
                .exit(Effect::new("newghoststepdashendeffect_00").rate(1.))
                .timeline(),
        );
    }
    let (n, period) = multi(w, r, "kalla_floor");
    let area = Stage::timer("kallaFloor", data(1) * 1000.)
        .enter(Command::Move([data(2), 0., 0.]))
        .enter(Effect::new("kallavpstart_00"))
        .enter(Effect::new("kallavpcirclestart_00").depth(-3))
        .pulses("floor", w.base_step(), period, n)
        .exit(Effect::new("kallavpend_00"));
    vec![
        start,
        Stage::new(392)
            .rate((rate(w, r.key) * 100.).floor() / 100.)
            .enter(Command::Recall(vec![262]))
            .enter(area.timeline()),
    ]
}
pub(super) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    let data = |i| field(record(r.key), i);
    Ok(match r.key.id {
        75 => rasa(w, r),
        262 if !w.has("kalla") => return Err("需要冥炎之卡洛"),
        262 => slash(w, r),
        263 if r.variant == 2 => {
            if cutters(w, r).is_empty() {
                return Err("附近没有可斩击目标");
            }
            vec![Stage::new(390)]
        }
        263 => {
            let mut start = Stage::new(176);
            if r.variant == 1 {
                start = start.hold(0.6, data(14));
            }
            vec![start, Stage::new(177)]
        }
        _ => return Err("unknown"),
    })
}
fn chase(w: &World, t: &Track, i: usize, out: &mut Vec<Command>) {
    let Some(pet) = w
        .objects()
        .iter()
        .find(|o| o.track.object == Some(109128985))
    else {
        return;
    };
    if w.var("rasaCast") == t.origin.cast as f64 {
        return;
    }
    let r = pet.track.request();
    let (n, dt) = multi(w, r, "attack");
    out.extend([
        Command::Set("rasaCast", t.origin.cast as f64),
        Command::Object(
            pet.track.origin.entity,
            vec![
                Spawn::new(109128986, "attack")
                    .from(w.targets()[i].pose)
                    .radius(155.)
                    .pulses(n, dt)
                    .on(
                        When::Enter,
                        Effect::new("epidemicrasavpattackeffectback_00").behind(),
                    )
                    .on(
                        When::Enter,
                        Effect::new("epidemicrasavpattackbottom_00").depth(-3),
                    )
                    .into(),
            ],
        ),
    ]);
}
fn cutter(w: &World, t: &Track, f: i32, out: &mut Vec<Command>) {
    let r = t.request();
    let data = |i| field(record(r.key), i);
    for e in t.motion.markers.iter().filter(|e| e.frame == f) {
        let mut at = [0.; 3];
        for (a, b) in at.iter_mut().zip(&e.values) {
            *a = *b;
        }
        let [x, y, z] = at;
        match e.tag.as_str() {
            "create boom" => out.push(Spawn::new(25791, "attack").at(x, y, z).into()),
            "create ghost wind" if t.variant() == 1 => {
                let (count, fallback) = multi(w, r, "attack_tal");
                let rate = data(8) / 100.;
                let scale = if t.value("held") > data(12) {
                    data(13) / 100.
                } else {
                    data(2) / 100.
                };
                // GhostWind_1 clears its targets across the active frames.
                // The five empty frames at the end only keep the draw alive.
                let interval = w
                    .library()
                    .object_motion(109049306, 0)
                    .and_then(|path| w.library().motion(r.key, path, rate))
                    .and_then(|m| {
                        m.clock
                            .frames
                            .iter()
                            .rfind(|f| !f.attack_boxes.is_empty())
                            .map(|f| (f.end_ms / f64::from(count)).trunc())
                    })
                    .unwrap_or(fallback);
                let mut wind = Spawn::new(109049306, "attack_tal")
                    .at(x, y, 0.)
                    .rate(rate)
                    .scale(scale)
                    .pulses(count, interval)
                    .frame_boxes()
                    .scene_clock();
                wind.stage.substep_while_idle = !w.custom_steps();
                out.push(wind.into());
            }
            "CreateSoulCutterData" => {
                let (n, ms) = multi(w, r, "attack");
                // The delay starts at the ANI marker, including the part of
                // this update that has already elapsed past the frame edge.
                let mark = (data(17) - (t.elapsed - t.frame_start(f as usize))).max(0.);
                // Timers run after objects. Register each cut on the update
                // preceding its first direct contact, never before the mark.
                let first = mark + (ms - w.base_step()).max(0.);
                let mut timer = Stage::timer("cutter", mark + (n + 1) as f64 * ms);
                for i in cutters(w, r) {
                    timer = timer.enter(Command::Remember(i));
                }
                out.push(
                    timer
                        .at(mark, Command::Trigger("mark"))
                        .pulses("cut", first, ms, n)
                        .timeline(),
                );
            }
            _ => {}
        }
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let data = |i| field(record(t.request().key), i);
    match (t.skill(), t.object, s) {
        (240, None, Signal::Trigger("bladePhantomSummon")) if t.variant() == 2 => {
            if let Some(r) = phantoms::available(w, 75) {
                let (n, period) = multi(w, r, "attack");
                let field = rasa_field(w, r, n, period)
                    .enter(Command::Local("bladeRasa", 1.))
                    .timeline();
                out.push(Command::Parallel(
                    r,
                    vec![
                        Command::Recall(vec![75]),
                        Command::Set("lastGhost", 75.),
                        field,
                    ],
                ));
            }
        }
        (5 | 77 | 111 | 263 | 96, _, Signal::Contact(i)) => chase(w, t, i, out),
        (75, Some(30582 | 109128986), Signal::Contact(i)) => {
            out.push(Command::Status(i, "plague", 1000.))
        }
        (75, Some(109128986), Signal::Update) => gather(w, out, t.pose.x, t.pose.y, 200., 700.),
        (75, Some(id @ (109128981 | 109128985)), Signal::Update) => {
            // Object age continues across ANI loops and the VP2 start clip.
            // Keep the same entity for its exit, including the last VP1 pose.
            let motion = |slot| w.library().object_motion(id, slot);
            if t.motion.clock.looped {
                let (duration, end) = if id == 109128981 {
                    rasa_spread(t, data(12), out);
                    (t.limit, 1)
                } else {
                    (data(17), 4)
                };
                if t.active_ms >= duration {
                    if let Some(path) = motion(end) {
                        out.extend([Command::Rebase, Command::ObjectMotion(path.into(), 1.)]);
                    }
                } else if t.elapsed >= t.motion.clock.duration_ms {
                    out.push(Command::LoopClip);
                }
            } else if id == 109128985
                && t.elapsed >= t.limit
                && motion(0) == Some(t.motion.clock.path.as_str())
                && let Some(path) = motion(2)
            {
                out.push(Command::ObjectMotion(path.into(), 1.));
            }
        }
        (75, None, Signal::Update)
            if t.stage.name == "rasaMini" && t.elapsed >= t.value("followAt") =>
        {
            for &i in &t.targets {
                let mut p = w.targets()[i].pose;
                p.dir = t.pose.dir;
                p.x -= data(14) * f64::from(p.dir);
                p.y += data(15);
                p.z += data(16);
                out.push(Command::PlaceLayers(i as u32 + 1, p));
            }
        }
        (75, None, Signal::Update | Signal::Trigger("plague")) if t.stage.name == "rasa" => {
            // The floor fades through the body's exit, past the attachment cutoff.
            let fade = t.value("rasaFade");
            let remaining = t.limit - t.elapsed;
            if s == Signal::Update && fade > 0. && remaining <= fade {
                let alpha = (255. * remaining / fade) as u8;
                out.push(Command::LayerAlpha(RASA_CIRCLE_GROUP, alpha));
            }
            if t.elapsed >= t.value("rasaAttachEnd") {
                return;
            }
            for i in in_range(w, t, data(6) * if t.variant() == 1 { 1.4 } else { 1. }) {
                if s == Signal::Update {
                    if !t.targets.contains(&i) {
                        out.extend([Command::Remember(i), rasa_attachment(w, t, i)]);
                    }
                } else if t.value("bladeRasa") != 0. {
                    out.push(phantoms::relay(t, i).into());
                } else {
                    // Check before the first exit pass. A lost lock still times out.
                    out.push(
                        locked(i, "attack")
                            .on(When::Time(0.), Command::Recheck)
                            .on(When::Contact, Command::Finish)
                            .into(),
                    );
                }
            }
        }
        (262, None, Signal::Trigger("floor")) => {
            for i in in_range(w, t, data(3)) {
                out.push(locked(i, "kalla_floor").into());
            }
        }
        (262, Some(30582), Signal::Contact(i)) => flame::shadow(w, t, i, 1, out),
        (263, None, Signal::Exit) if t.index == 0 => out.push(Command::Local("held", t.held)),
        (263, None, Signal::Frame(f)) => cutter(w, t, f, out),
        (263, Some(109049306), Signal::Update) => gather(w, out, t.pose.x, t.pose.y, 250., 700.),
        (263, None, Signal::Trigger(tag)) => {
            for &i in &t.targets {
                let target = &w.targets()[i];
                if target.hp <= 0 {
                    continue;
                }
                if tag == "mark" {
                    let mut e = Effect::new("soulcutter_normal").at(
                        0.,
                        0.,
                        (target.hurt()[5] * 0.7).trunc(),
                    );
                    e.target = Some(i);
                    // On the right-hand bag, both caster facings drew the same unflipped mark.
                    e.face = Some(1);
                    out.push(e.into());
                } else {
                    // 30582 stays at the caster. Only its direct strike and
                    // the visible mark refer to the remembered target.
                    let mut hit = Strike::new(-1, "attack").pause(0.);
                    hit.direct = Some(i);
                    out.push(
                        Spawn::new(30582, "")
                            .strike(hit)
                            .hide()
                            .life(65.)
                            .on(When::Time(0.), Command::Recheck)
                            .on(When::Contact, Command::Finish)
                            .into(),
                    );
                    if t.value("cut") == 0. {
                        for obj in w
                            .objects()
                            .iter()
                            .filter(|o| o.track.object == Some(109137648) && o.anchor == Some(i))
                        {
                            let id = obj.track.origin.entity;
                            out.extend([
                                Command::Object(id, vec![flame::hit(i)]),
                                Command::RemoveEntity(id),
                                Command::Dispel(i, "darkFlame"),
                            ]);
                        }
                    }
                }
            }
            if tag == "cut" {
                out.push(Command::Local("cut", 1.));
            }
        }
        _ => {}
    }
}
