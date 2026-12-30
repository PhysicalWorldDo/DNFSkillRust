//! Chaser Cluster. The casting swing can freeze on contact but deals no
//! damage. Only the parent sphere attacks; satellites are visual layers.
use super::*;

const PATH: &str = "passiveobject/character/mage/animation/chasercluster/";
const CORE: u32 = 26788;
const NODE: u32 = 26789;
const GIANT: u32 = 109069535;

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let v = p.request.variant;
    let busy = w.active().is_some_and(|a| a.skill() != 321);
    // The option text allows immediate placement during a different
    // attack. In idle the weapon swing still precedes the giant orb.
    if busy && v == 1 {
        p.parallel = true;
        p.stages.clear();
        p.autonomous.push(giant().into());
        return Ok(());
    }
    if v == 0
        && let Some(ball) = w.objects().iter().map(|o| &o.track).find(|t| {
            t.object == Some(CORE) && t.skill() == 321 && t.variant() == 0 && t.value("burst") == 0.
        })
    {
        if ball.value("releaseAt") != 0. {
            return Err("cooldown");
        }
        let mut end = Stage::new("character/mage/animation/chaserclusterbodyend_06.ani")
            .rate(1.98)
            .ms(656.)
            .manual_media();
        for o in w.objects().iter().map(|o| &o.track).filter(|o| {
            o.origin.cast == ball.origin.cast
                && matches!(o.object, Some(CORE | NODE))
                && o.value("burst") == 0.
        }) {
            let at = w.now() + if o.object == Some(CORE) { 914. } else { 663. };
            let release = Command::Object(o.origin.entity, vec![Command::Local("releaseAt", at)]);
            if busy {
                p.autonomous.push(release);
            } else {
                end.cues.push((When::Enter, release));
            }
        }
        p.free = true;
        if busy {
            p.parallel = true;
            p.stages.clear();
        } else {
            p.stages = vec![end];
        }
        return Ok(());
    }
    let [stage] = p.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    // Slot 50 is accepted on the weapon but has no damage selection.
    // It cannot create a Chaser or enable a follow-up launch.
    for (_, op) in &mut stage.cues {
        if let Command::Install(hit) = op {
            hit.contact_only = true;
        }
    }
    stage.cues.push((
        When::Frame(if v == 2 { 7 } else { 10 }),
        Command::Trigger("putCluster"),
    ));
    Ok(())
}

// Satellite offsets relative to the central sphere. Natural explosions
// scatter; the manual command releases all eight satellites together.
const RING: [(i32, i32, i32); 8] = [
    (-47, 11, 10120),
    (95, -47, 10320),
    (-155, 47, 10210),
    (-119, -59, 10340),
    (23, -47, 10280),
    (101, 23, 10380),
    (47, -11, 10270),
    (35, 59, 10325),
];
const CLOUD: [(i32, i32, i32); 15] = [
    (23, 11, 305),
    (167, 11, 690),
    (83, 11, 444),
    (-71, 11, 635),
    (-167, 11, 670),
    (-215, 11, 715),
    (0, 71, 667),
    (95, 71, 740),
    (167, 71, 385),
    (-71, 71, 280),
    (-143, 71, 406),
    (-167, 71, 624),
    (-23, -47, 443),
    (119, -47, 485),
    (-191, -47, 350),
];
fn node(big: bool) -> &'static str {
    if big {
        "bigone/chaserclusterbigone"
    } else {
        "chasercluster"
    }
}

fn giant() -> Spawn {
    Spawn::new(GIANT, "")
        .at(210., 0., 130.)
        .rate(1.)
        .scale(1.45)
        .life(14000.)
        .path(format!("{PATH}{}start_00.ani", node(true)))
        .on(When::Enter, Command::Local("fuse", 10000.))
}

fn put(w: &World, t: &Track, out: &mut Vec<Command>) {
    let p = t.pose;
    let v = t.variant();
    if v != 2 {
        let b = bounds(
            [1., -50., 0., 300., 100., 140.],
            VolumeOrigin::new(p.x, p.y, p.z, p.dir),
        );
        if w.targets().iter().any(|e| {
            let q = e.pose;
            e.hp > 0
                && e.mode != "immune"
                && dnf_sim::control::overlaps(
                    b,
                    bounds(e.hurt(), VolumeOrigin::new(q.x, q.y, q.z, 1)),
                )
        }) {
            out.push(Command::Pause(65.));
        }
    }
    let make = |id, x, y, z, scale, ms| {
        Spawn::new(id, "")
            .at(x, y, z)
            .rate(1.)
            .scale(scale)
            .life(14000.)
            .on(When::Enter, Command::Local("fuse", ms))
    };
    if v == 1 {
        out.push(giant().into());
        return;
    }
    let dir = f64::from(p.dir);
    let (x, y) = if v == 2 {
        w.targets()
            .iter()
            .filter(|e| {
                e.hp > 0
                    && e.mode != "immune"
                    && (e.pose.x - p.x).abs() <= 500.
                    && (e.pose.y - p.y).abs() <= 180.
            })
            .max_by_key(|e| e.start_hp)
            .map_or((300., 0.), |e| ((e.pose.x - p.x) * dir, e.pose.y - p.y))
    } else {
        (300., 0.)
    };
    let fuse = if v == 2 { 495. } else { 10262. };
    out.push(
        make(CORE, x, y, 72., 1.2, fuse)
            .path(format!("{PATH}chaserclustermainloop.ani"))
            .into(),
    );
    let (points, scale): (&[_], _) = if v == 2 {
        (&CLOUD, 0.72)
    } else {
        (&RING, 1.68)
    };
    for &(dx, dy, fuse) in points {
        let dx = f64::from(dx) * if v == 2 { dir } else { 1. };
        out.push(
            make(NODE, x + dx, y + f64::from(dy), 86., scale, f64::from(fuse))
                .path(format!("{PATH}chaserclusterstart_00.ani"))
                .into(),
        );
    }
}

fn update(w: &World, t: &Track, id: u32, out: &mut Vec<Command>) {
    if t.value("burst") != 0. {
        return;
    }
    let age = w.now() - t.start;
    let big = id == GIANT;
    if id != CORE && age >= 240. {
        let p = t.from;
        let dz = 6. * ((age - 240.) * std::f64::consts::TAU / 2000.).cos();
        out.push(Command::Position([p.x, p.y, p.z + dz]));
        if t.value("floors") == 0. {
            out.extend([
                Command::ObjectMotion(format!("{PATH}{}loop_00.ani", node(big)), 1.),
                Command::Limit(13500.),
            ]);
        }
        if age >= 240. + 960. * t.value("floors") {
            let mut floor = Effect::new(format!("{PATH}{}floor_00.ani", node(big)))
                .at(0., 1., -p.z)
                .scale(t.scale)
                .rate(1.);
            floor.life = Some(963.);
            out.push(Command::EffectAt(p, floor));
            out.push(Command::Local("floors", t.value("floors") + 1.));
        }
    }
    let manual = t.value("releaseAt");
    if w.now()
        < if manual > 0. {
            manual
        } else {
            t.start + t.value("fuse")
        }
    {
        return;
    }
    out.push(Command::Local("burst", 1.));
    out.push(Command::Rebase);
    if id == CORE {
        let (suffix, n, interval) = if t.variant() == 2 {
            ("vp", 14, 40.)
        } else {
            ("", 7, 80.)
        };
        out.push(Command::ObjectMotion(
            format!("{PATH}chaserclustermainexplosion{suffix}.ani"),
            1.,
        ));
        out.push(Command::Limit(560.));
        out.push(Command::Install(
            Strike::new(-1, "")
                .pause(0.)
                .area([-250., -100., -127., 470., 200., 327.])
                .pulses(n, interval),
        ));
    } else {
        out.push(Command::ObjectMotion(
            format!("{PATH}{}end_00.ani", node(big)),
            1.,
        ));
        out.push(Command::Limit(1740.));
        if big {
            out.push(Command::Install(
                Strike::new(-1, "")
                    .pause(0.)
                    .area([-235., -100., -200., 470., 200., 400.])
                    .window(60., 300.),
            ));
        }
    }
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match (t.object, s) {
        (None, Signal::Trigger("putCluster")) => put(w, t, out),
        (Some(id @ (CORE | NODE | GIANT)), Signal::Update) => update(w, t, id, out),
        (Some(CORE | GIANT), Signal::Contact(_)) => store_chasers(w, t, 1, out),
        _ => {}
    }
}
