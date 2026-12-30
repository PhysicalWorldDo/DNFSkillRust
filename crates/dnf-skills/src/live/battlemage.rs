//! Battle Mage. Chasers created by a hit are independent of the attack
//! that generated them, including damage from lingering objects.
use super::*;
use dnf_sim::{rule::InputAction, world::Gait};
mod bomb;
mod cluster;
mod dance;
pub(super) mod launcher;
mod meteor;
mod presencia;
mod twinkle;

const ORB: &str = "passiveobject/character/mage/animation/evolutionchaser/evolutionchaser";
const FORMATION: [(f64, f64, f64); 20] = [
    (30., 5., 60.),
    (38., -1., 78.),
    (46., -4., 48.),
    (54., 5., 50.),
    (62., 1., 81.),
    (70., -5., 59.),
    (78., 2., 44.),
    (86., 3., 73.),
    (94., -5., 68.),
    (102., 0., 40.),
    (110., 5., 66.),
    (118., -3., 75.),
    (126., -2., 43.),
    (134., 5., 57.),
    (142., -1., 79.),
    (150., -5., 50.),
    (158., 4., 48.),
    (166., 1., 78.),
    (174., -5., 60.),
    (182., 1., 42.),
];

const PIERCE_WEAPON: u32 = 66;

pub(crate) fn attack(w: &World) -> Option<InputAction> {
    if w.active().is_some() || w.actor().gait != Gait::Idle || w.actor().pose.z != 0. {
        return None;
    }
    let mut r = w.selection();
    r.key.id = 0;
    r.level = 0;
    r.variant = 0;
    let speed = if w.has("practicalShift") { 2.076 } else { 1.98 };
    let swing = Stage::new("character/mage/animation/battlemageattack1.ani")
        .named("battleMageBasic")
        .manual_media()
        .rate(speed)
        .strike(Strike::new(9, "").pause(65.));
    let mut stages = vec![swing];
    if matches!(w.selection().key.id, 68 | 117 | 127 | 304) {
        stages.push(
            Stage::new("character/mage/animation/battlemageattack2.ani")
                .named("battleMageBasic")
                .manual_media()
                .rate(speed)
                .strike(Strike::new(10, "").pause(50.)),
        );
    }
    if w.selection().key.id == 127 {
        stages.push(
            Stage::new("character/mage/animation/battlemageattack3.ani")
                .named("battleMageBasic")
                .manual_media()
                .rate(speed)
                .strike(Strike::new(11, "").pause(65.)),
        );
    }
    let mut plan = Plan::new(r, "battleMageBasic", speed, stages);
    plan.free = true;
    Some(InputAction::Play(plan))
}

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    if p.request.key.id == 397 {
        return presencia::transform(p);
    }
    if w.has("presencia") {
        presencia::modify(p)?;
    }
    if p.request.key.id == 406 {
        let [stage] = p.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        // Frames 14..22 share one weapon strike. The saved duration
        // includes a single 100 ms stop, even in the room without a bag.
        stage.duration = Some(3060.);
        let transformed = w.has("presencia");
        stage.cues.retain_mut(|(at, op)| {
            match op {
                Command::Install(hit) => {
                    *at = When::Frame(14);
                    hit.open = 0.;
                    hit.close = 2160.;
                    hit.pause = Some(100.);
                }
                Command::Effect(fx) if fx.name.contains("/precenciatransform") => {
                    if transformed {
                        return false;
                    }
                    *at = if fx.name.ends_with("transformb_00.ani") {
                        When::Frame(36)
                    } else {
                        When::Time(25.)
                    };
                }
                Command::Effect(fx) if fx.name.ends_with("effectbottom_00.ani") => {
                    *at = When::Frame(14)
                }
                Command::Effect(fx) if fx.name.ends_with("effectfront_00.ani") => {
                    *at = if transformed {
                        When::Enter
                    } else {
                        When::Time(25.)
                    }
                }
                _ => {}
            }
            true
        });
        stage
            .cues
            .push((When::Frame(14), Command::Trigger("wideSweep")));
        return Ok(());
    }
    if p.request.key.id == 321 {
        return cluster::prepare(w, p);
    }
    if p.request.key.id == 306 {
        let [cast] = p.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        // Both level values are read on the transition back to idle,
        // after all fourteen frames. A recast refreshes the same status.
        cast.cues
            .push((When::Exit, Command::Buff("warGoddess", -1.)));
        return Ok(());
    }
    if p.request.key.id == 305 {
        let [start, ..] = p.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        for (when, op) in &mut start.cues {
            match op {
                Command::Spawn(sphere) if sphere.id == 26349 => {
                    *when = When::Frame(6);
                    // The saved lifetime and closing time include one 100 ms
                    // freeze. It belongs only to the sphere on contact.
                    sphere.stage.duration = Some(2760.);
                    for (at, cmd) in &mut sphere.stage.cues {
                        if let Command::Install(hit) = cmd {
                            *at = When::Frame(19);
                            hit.open = 0.;
                            hit.close = 2040.;
                            hit.pause = Some(100.);
                        }
                    }
                    sphere
                        .stage
                        .cues
                        .push((When::Frame(19), Command::Trigger("quasarBlast")));
                }
                Command::Effect(fx) if fx.name.ends_with("quasarexplosionnewback_00.ani") => {
                    *when = When::Frame(6)
                }
                _ => {}
            }
        }
        return Ok(());
    }
    if p.request.key.id == 304 {
        return dance::prepare(w, p);
    }
    if p.request.key.id == 127 {
        return bomb::prepare(p);
    }
    if p.request.key.id == 125 {
        // The two swings and the shock wave each stop their own clock.
        // Missing the first strike also advances the second strike's start.
        let [first, second] = p.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        for (stage, ms, pause, frame, end) in
            [(first, 182., 50., 2, 182.), (second, 303., 65., 4, 182.)]
        {
            stage.duration = Some(ms);
            for (when, op) in &mut stage.cues {
                match op {
                    Command::Install(hit) => {
                        *when = When::Frame(frame);
                        hit.open = 0.;
                        hit.close = end;
                        hit.pause = Some(pause);
                    }
                    Command::Spawn(wave) if wave.id == 20135 => {
                        *when = When::Frame(5);
                        wave.stage.duration = Some(400.);
                        for (when, op) in &mut wave.stage.cues {
                            if let Command::Install(hit) = op {
                                *when = When::Enter;
                                hit.open = 0.;
                                hit.close = 324.;
                                hit.pause = Some(50.);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        return Ok(());
    }
    if p.request.key.id == 117 {
        return twinkle::prepare(w, p);
    }
    if p.request.key.id == 68 {
        return meteor::prepare(w, p);
    }
    if matches!(p.request.key.id, 66 | 112 | 396 | 398 | 416) {
        p.interrupt = w.active().is_some_and(|t| {
            t.stage.name == "battleMageBasic"
                && t.frame == 1
                && t.freeze <= 0.
                && !t.first_contact.is_empty()
        });
        if p.request.key.id == 416 {
            let [disappear, appear] = p.stages.as_mut_slice() else {
                return Err("invalidRule");
            };
            // Replace the recorded forward displacement and the backward
            // first sample of the second phase with one teleport on exit.
            disappear.travel = Travel::Linear(0.);
            appear.travel = Travel::Linear(0.);
            disappear.duration = Some(61.);
            appear.duration = Some(76.);
            appear
                .cues
                .push((When::Enter, Command::Buff("practicalShift", 5000.)));
            return Ok(());
        }
        if p.request.key.id == 398 {
            // The trial binds Extinction to Quasar. Neither Presencia
            // nor Dimension Rend is required or consumed by this cast.
            if w.cooldown(305) > 0. {
                return Err("cooldown");
            }
            let key = p.request.key.profession().skill(305);
            let quasar = six_profession_catalog().find(key).ok_or("unknown")?;
            let ms =
                lerp_pair(&quasar.cooldown, quasar.level, quasar.maximum).ok_or("invalidRule")?;
            let [stage] = p.stages.as_mut_slice() else {
                return Err("invalidRule");
            };
            stage
                .cues
                .push((When::Enter, Command::Cooldown(305, ms as f64)));
            for (_, op) in &mut stage.cues {
                if let Command::Spawn(obj) = op
                    && (109064784..=109064788).contains(&obj.id)
                {
                    // Check scenery once for each pulse, even after actor
                    // recovery, without duplicating a target collision.
                    let checks: Vec<_> = obj
                        .stage
                        .cues
                        .iter()
                        .filter_map(|(at, cmd)| {
                            matches!(cmd, Command::Install(_))
                                .then_some((*at, Command::Trigger("extinctionPulse")))
                        })
                        .collect();
                    obj.stage.cues.extend(checks);
                }
            }
            return Ok(());
        }
        if p.request.key.id == 396 {
            let [stage] = p.stages.as_mut_slice() else {
                return Err("invalidRule");
            };
            // The opening sweep registers an overlap. Only the thrust
            // selects damage and triggers the Chaser's separate resolution.
            let mut thrust = None;
            for (when, op) in &mut stage.cues {
                if let Command::Install(hit) = op {
                    match hit.slot.as_str() {
                        "77" => hit.contact_only = true,
                        "78" => thrust = Some(*when),
                        _ => {}
                    }
                }
            }
            stage.cues.push((
                thrust.ok_or("invalidRule")?,
                Command::Trigger("primitiveThrust"),
            ));
            return Ok(());
        }
        let v = p.request.variant;
        let id = p.request.key.id;
        if matches!((id, v), (66, 2) | (112, 1)) {
            p.cost.charges = 2;
            p.cost.cooldown = if id == 66 { 10000. } else { 25000. };
        } else if w.ready_at(id) == Some(0.)
            && w.last_cast_start(id)
                .is_some_and(|at| w.now() - at < p.cost.cooldown)
        {
            return Err("cooldown");
        }
        if id == 112 {
            let jump = p.stages.first_mut().ok_or("invalidRule")?;
            if v != 2 {
                // Read direction once. Releasing forward before the apex
                // or pressing jump later does not undo the step.
                if w.x_axis() != 0 {
                    jump.travel = Travel::Linear(if v == 1 { 392. } else { 195. });
                }
                if v == 1 {
                    jump.dy = 65. * f64::from(w.y_axis());
                }
            } else {
                for (_, op) in &mut jump.cues {
                    if let Command::Effect(fx) = op
                        && fx.name.contains("dragonspearadventvpbody_")
                    {
                        fx.rate = Some(1.98);
                    }
                }
            }
            return Ok(());
        }
        for (i, phase) in p.stages.iter_mut().enumerate() {
            for (_, op) in &mut phase.cues {
                match op {
                    Command::Install(hit) => {
                        hit.pause = Some(if matches!((v, i), (0, 4) | (1, 2)) {
                            20.
                        } else {
                            0.
                        });
                    }
                    Command::Effect(fx) if fx.name.ends_with("loopweaponmain.ani") => {
                        fx.group = Some(PIERCE_WEAPON);
                    }
                    _ => {}
                }
            }
        }
    }
    if p.request.key.id == 65 {
        let [poke] = p.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        // Frames 4 and 5 select the victim. Only the relay hits it.
        poke.duration = Some(208.);
        poke.cues
            .retain(|(_, op)| !matches!(op, Command::Install(_)));
    }
    if p.request.key.id == 13 {
        let [swing] = p.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        swing.duration = Some(266.);
        for (_, op) in &mut swing.cues {
            match op {
                Command::Install(hit) => {
                    hit.pause = Some(65.);
                    hit.close -= 65.;
                }
                Command::Spawn(o) if o.id == 109072417 => {
                    o.stage.scale = 1.32;
                    o.frame_boxes = true;
                    o.stage.strike = Some(
                        Strike::new(
                            "passiveobject/character/mage/attackinfo/swingarmonia.atk",
                            "",
                        )
                        .pause(0.),
                    );
                }
                _ => {}
            }
        }
    }
    if p.request.key.id == 10 {
        let start = p.stages.first_mut().ok_or("invalidRule")?;
        let consume = if p.request.variant == 2 {
            1
        } else {
            usize::MAX
        };
        for orb in w
            .objects()
            .iter()
            .filter(|o| stored_chaser(&o.track))
            .take(consume)
        {
            start
                .cues
                .push((When::Enter, Command::RemoveEntity(orb.track.origin.entity)));
        }
    }
    Ok(())
}

fn follow(p: Pose, index: usize, ms: f64) -> Pose {
    let (dx, dy, dz) = FORMATION[index];
    let phase = ms * std::f64::consts::TAU / 720. + index as f64;
    Pose {
        x: p.x - (dx + phase.sin()) * f64::from(p.dir),
        y: p.y + dy,
        z: p.z + dz + 3. * phase.cos(),
        ..p
    }
}

fn generate(w: &World, t: &Track, victim: usize, out: &mut Vec<Command>) {
    let p = w.actor().pose;
    let back = t.skill() == 10 && (w.targets()[victim].pose.x - p.x) * f64::from(p.dir) < 0.;
    store_chasers(w, t, if back { 2 } else { 1 }, out);
}

fn resident(w: &World) -> bool {
    let born = w.var("liveChaserBorn");
    !w.flag("spentResident")
        && w.last_cast_start(10).is_none()
        && (!w.flag("liveChaser") || (born >= 0. && w.now() >= born))
}

fn store_chasers(w: &World, t: &Track, amount: usize, out: &mut Vec<Command>) {
    store(w, t.request(), amount, out);
}

fn stored_chaser(t: &Track) -> bool {
    matches!(t.object, Some(25223 | presencia::ORB_ID)) && t.value("launched") == 0.
}

pub(crate) fn tick(w: &World, out: &mut Vec<Command>) {
    if w.actor().hp <= 0 || w.actor().passives.get(&320) != Some(&1) {
        return;
    }
    if w.flag("primitiveChasers")
        && !w.has("presencia")
        && !w.active().is_some_and(|t| t.skill() == 397)
    {
        presencia::convert(w, false, out);
        return;
    }
    // Room preparation leaves different fractions of the first period.
    // Neither subsequent hits nor an already full row restart the clock.
    let mut next = w.var("nextChaser");
    if next == 0. {
        next = if w.targets().is_empty() { 3125. } else { 4325. };
        out.push(Command::Set("nextChaser", next));
    }
    if w.now() >= next {
        out.push(Command::Set("nextChaser", next + 7500.));
        let mut source = w.selection();
        source.key.id = 320;
        store(w, source, 1, out);
    }
}

fn store(w: &World, source: Request, amount: usize, out: &mut Vec<Command>) {
    let count = w
        .objects()
        .iter()
        .filter(|o| stored_chaser(&o.track))
        .count();
    let small = source.key.id == 10 && source.variant != 1;
    // The first slot is occupied by the resting chaser in the Punto
    // Wave trials. Press consumes it, and its VP2 uses the shorter row.
    let first = usize::from(resident(w));
    let end = if small { 9 } else { FORMATION.len() };
    for i in ((first + count)..end).take(amount) {
        enqueue_chaser(w, source, i, w.flag("primitiveChasers"), out);
    }
}

fn enqueue_chaser(
    w: &World,
    mut source: Request,
    i: usize,
    primitive: bool,
    out: &mut Vec<Command>,
) {
    source.key.id = 320;
    source.level = 1;
    source.variant = 0;
    let orb = if primitive {
        Spawn::new(presencia::ORB_ID, "")
            .path(presencia::START)
            .on(When::Time(365.), Command::Trigger("chaserLoop"))
    } else {
        let mut glow = Effect::new(format!("{ORB}start01_03.ani"))
            .attach()
            .rate(1.);
        glow.life = Some(300.);
        Spawn::new(25223, "")
            .path(format!("{ORB}start01_00.ani"))
            .on(When::Time(124.), glow)
            .on(When::Time(302.), Command::Trigger("chaserLoop"))
    };
    let orb = orb
        .source(source)
        .from(follow(w.actor().pose, i, 0.))
        .rate(1.)
        .life(f64::INFINITY)
        .on(When::Enter, Command::Local("orbIndex", (i + 1) as f64));
    // Reserve the slot now. Its animation advances on the next tick.
    out.push(orb.next_update().into());
}

// Room props can generate chasers. They never add a dummy to the target list.
fn overlaps_prop(t: &Track, area: [f64; 6]) -> bool {
    overlaps_room_side(t, area, t.pose.dir)
}

fn overlaps_room_side(t: &Track, area: [f64; 6], dir: i32) -> bool {
    let rect = if dir > 0 {
        [1383., 192., -7., 40., 16., 69.]
    } else {
        [123., 282., -7., 40., 16., 69.]
    };
    let prop = bounds(rect, VolumeOrigin::new(0., 0., 0., 1));
    let p = t.pose;
    let hit = bounds(
        scale_box(area, t.scale),
        VolumeOrigin::new(p.x, p.y, p.z, p.dir),
    );
    dnf_sim::control::overlaps(hit, prop)
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.skill() == 416 && t.origin.entity == 0 && s == Signal::Exit {
        if t.index == 0 {
            let p = t.pose;
            let (x, y) = match (w.x_axis(), w.y_axis()) {
                (0, -1) => (p.x, p.y - 100.),
                (0, 1) => (p.x, p.y + 80.),
                (x, _) => {
                    let dir = if x == 0 { p.dir } else { x };
                    out.push(Command::Face(dir));
                    (p.x + 300. * f64::from(dir), p.y)
                }
            };
            out.push(Command::Position([x, y, p.z]));
        } else {
            out.push(Command::Set("shiftRecovery", w.now()));
        }
    }
    if (t.skill() == 398 && matches!(t.object, Some(109064784..=109064788)))
        || (t.skill() == 406 && t.origin.entity == 0)
    {
        match s {
            Signal::Trigger("extinctionPulse" | "wideSweep") => {
                if let Some(area) = t.stage.strike.as_ref().and_then(|h| h.box6) {
                    let props = [-1, 1]
                        .into_iter()
                        .filter(|&d| overlaps_room_side(t, area, d))
                        .count();
                    if t.skill() == 406 && props > 0 {
                        out.push(Command::Pause(100.));
                    }
                    store_chasers(w, t, props, out);
                }
            }
            Signal::Contact(_) => store_chasers(w, t, 1, out),
            _ => {}
        }
    }
    if t.skill() == 397 && t.origin.entity == 0 && s == Signal::Enter {
        presencia::convert(w, true, out);
    }
    if t.skill() == 396 && t.origin.entity == 0 {
        match s {
            Signal::Enter => twinkle::spend(w, 10, out),
            Signal::Trigger("primitiveThrust")
                if overlaps_prop(t, [-52., -100., -68., 1100., 200., 307.]) =>
            {
                thrust_chaser(w, t, None, out);
            }
            Signal::Contact(i) => thrust_chaser(w, t, Some(i), out),
            _ => {}
        }
    }
    if t.skill() == 321 {
        cluster::event(w, t, s, out);
    }
    if launcher::event(w, t, s, out) {
        return;
    }
    if t.skill() == 305 && t.object == Some(26349) {
        match s {
            Signal::Trigger("quasarBlast") => {
                let area = [-450., -250., -400., 900., 500., 800.];
                // The blast reaches behind the caster too, including when
                // no practice target is present. Props never add a bag hit.
                let props = [-1, 1]
                    .into_iter()
                    .filter(|&d| overlaps_room_side(t, area, d))
                    .count();
                if props > 0 {
                    out.push(Command::Pause(100.));
                    store_chasers(w, t, props, out);
                }
            }
            Signal::Contact(_) => store_chasers(w, t, 1, out),
            _ => {}
        }
    }
    if t.skill() == 304 {
        dance::event(w, t, s, out);
    }
    if t.skill() == 127 || matches!(s, Signal::Contact(_)) {
        bomb::event(w, t, s, out);
    }
    if t.skill() == 117 || (t.skill() == 123 && t.object == Some(30582)) {
        twinkle::event(w, t, s, out);
    }
    if t.skill() == 112 && t.object == Some(109118954) {
        if s == Signal::Update
            && t.elapsed > 0.
            && t.value("spearProp") == 0.
            && overlaps_prop(t, [-348., -90., -66., 697., 180., 379.])
        {
            out.extend([Command::Local("spearProp", 1.), Command::Pause(50.)]);
            store_chasers(w, t, 1, out);
        }
        if matches!(s, Signal::Contact(_)) {
            store_chasers(w, t, 1, out);
        }
    }
    if t.skill() == 68 {
        meteor::event(w, t, s, out);
    }
    if t.stage.name == "battleMageBasic"
        && (t.index == 0 && matches!(w.selection().key.id, 68 | 117 | 127 | 304)
            || t.index == 1 && w.selection().key.id == 127)
    {
        match s {
            Signal::Enter => out.push(Command::Local("nextSwing", 0.)),
            Signal::Button("X") if t.frame >= 3 + t.index as i32 && t.freeze <= 0. => {
                out.extend([Command::Local("nextSwing", 1.), Command::Next])
            }
            Signal::Exit if t.value("nextSwing") == 0. => out.push(Command::StopAfter),
            _ => {}
        }
    }
    if t.skill() == 66 && t.origin.entity == 0 {
        match s {
            Signal::Enter if t.index == 0 && t.variant() == 2 => store_chasers(w, t, 9, out),
            Signal::Contact(_) => store_chasers(w, t, 1, out),
            Signal::Button("jump") if t.variant() != 1 && (1..=3).contains(&t.index) => {
                out.extend([Command::ClearLayers(Some(PIERCE_WEAPON)), Command::Finish]);
            }
            Signal::Button("A") if t.variant() == 0 && (1..=3).contains(&t.index) => {
                out.extend([Command::ClearLayers(Some(PIERCE_WEAPON)), Command::Goto(4)]);
            }
            _ => {}
        }
    }
    if t.skill() == 65
        && t.origin.entity == 0
        && s == Signal::Update
        && matches!(t.frame, 4 | 5)
        && t.targets.is_empty()
    {
        let p = t.pose;
        let tip = bounds(
            [27., -21., 11., 157., 42., 54.],
            VolumeOrigin::new(p.x, p.y, p.z, p.dir),
        );
        if let Some(i) = w.targets().iter().position(|b| {
            let q = b.pose;
            b.hp > 0
                && b.mode != "immune"
                && dnf_sim::control::overlaps(
                    tip,
                    bounds(b.hurt(), VolumeOrigin::new(q.x, q.y, q.z, 1)),
                )
        }) {
            let relay = Spawn::new(30582, "")
                .hide()
                .life(12.)
                .strike(Strike::new(7, "").pause(0.))
                .lock(i);
            out.extend([
                Command::Remember(i),
                Command::Pause(65.),
                relay.next_update().into(),
            ]);
        }
    }
    if t.skill() == 65 && t.object == Some(30582) && matches!(s, Signal::Contact(_)) {
        store_chasers(w, t, 1, out);
    }
    if t.skill() == 13
        && t.object == Some(109072417)
        && s == Signal::Update
        && let Some(actor) = w.active().filter(|a| a.origin.cast == t.origin.cast)
    {
        // The expanding sweep cannot hit somebody the weapon just hit.
        for &i in actor.first_contact.keys() {
            if !t.targets.contains(&i) {
                out.push(Command::Remember(i));
            }
        }
    }
    if let Signal::Contact(i) = s
        && (matches!(t.skill(), 13 | 14 | 125) || t.stage.name == "battleMageBasic")
    {
        generate(w, t, i, out);
    }
    if stored_chaser(t) && s == Signal::Update && t.value("orbIndex") > 0. {
        // Switching to the looping animation resets the motion clock.
        // Its first cycle ending must not consume the stored chaser.
        if t.limit.is_finite() {
            out.push(Command::Limit(f64::INFINITY));
        }
        // The remaining chasers move up as soon as the oldest is spent.
        let i = usize::from(resident(w))
            + w.objects()
                .iter()
                .filter(|o| stored_chaser(&o.track) && o.track.origin.entity < t.origin.entity)
                .count();
        let i = i.min(FORMATION.len() - 1);
        let p =
            twinkle::fusion(w, i).unwrap_or_else(|| follow(w.actor().pose, i, w.now() - t.start));
        out.push(Command::Position([p.x, p.y, p.z]));
    }
    if let Signal::Contact(i) = s
        && t.skill() == 10
        && matches!(t.object, Some(23030 | 109128847))
    {
        generate(w, t, i, out);
    }
}

fn thrust_chaser(w: &World, t: &Track, target: Option<usize>, out: &mut Vec<Command>) {
    let mut source = t.request();
    source.key.id = 320;
    source.level = 1;
    let mut relay = Spawn::new(30582, "").source(source).hide().life(12.);
    // Props generate the same pair of objects but never redirect a hit to
    // another target in the thrust's long damage volume.
    if let Some(i) = target {
        let mut hit = Strike::new(-1, "").pause(0.);
        hit.direct = Some(i);
        relay = relay.strike(hit);
    }
    out.push(relay.next_update().into());
    store_chasers(w, t, 1, out);
}
