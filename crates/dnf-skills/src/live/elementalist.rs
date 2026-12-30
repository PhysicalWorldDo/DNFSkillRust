//! Female mage skills. Shared animations still use each branch's own rate.
use super::*;
mod arctic;
mod black_hole;
mod crystal;
mod curtain;
pub(crate) use curtain::guard as curtain_guard;
mod fire_pillar;
mod frost;
mod gate;
mod halloween;
mod keep_out;
pub(crate) mod lantern;
mod lightning;
mod quake;

const MARKS: &str = "elementalMarks";

fn rune(w: &World, p: &mut Plan) {
    // The rune owns both attachments. Neither Showtime nor Elemental
    // Burn starts a separate action. Lv 10 Showtime reads 20,000 ms.
    let id = p.request.key.id;
    if id == 33 {
        if let Some(buff) = p.stages.last_mut() {
            buff.cues.extend([
                (When::Exit, Command::Buff("transcendentRune", -1.)),
                (When::Exit, Command::Buff("elementalBurn", -1.)),
                (When::Exit, Command::Buff("showtime", 20000.)),
                (When::Exit, Command::Set(MARKS, 0.)),
            ]);
        }
        return;
    }
    if !w.buffs().contains_key("transcendentRune") {
        return;
    }
    // Count distinct single-element casts, not contacts or projectiles.
    // Use the release stage for the fourth mark per the skill description.
    let mark = match id {
        15 | 27 | 57 => 1,
        16 | 56 | 59 => 2,
        17 | 31 | 55 => 4,
        18 | 26 | 58 => 8,
        _ => return,
    };
    let Some(release) = p.stages.iter_mut().take(2).last() else {
        return;
    };
    let mask = w.var(MARKS) as u8 | mark;
    if mask == 15 {
        release
            .cues
            .push((When::Enter, Command::Buff("showtime", 20000.)));
    }
    release.cues.push((
        When::Enter,
        Command::Set(MARKS, if mask == 15 { 0. } else { f64::from(mask) }),
    ));
}

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let key = p.request.key;
    if (key.branch, key.id) == (1, 390) {
        // One attack, fifteen 70 ms intervals. The ANI keeps drawing
        // boxes for another 470 ms after collision queries stop.
        let beam = p.stages[1]
            .cues
            .iter_mut()
            .find_map(|(_, op)| match op {
                Command::Spawn(u) if u.id == 109070308 => Some(u),
                _ => None,
            })
            .ok_or("invalidRule")?;
        beam.stage
            .cues
            .retain(|(_, op)| !matches!(op, Command::Install(_)));
        let mut hit = Strike::new(
            "passiveobject/character/mage/attackinfo/thunderrage.atk",
            "",
        )
        .pause(0.);
        hit.pulses = 15;
        hit.interval = 70.;
        hit.close = 1050.;
        hit.stagger = Some(1.);
        beam.stage.strike = Some(hit);
    }
    if key.id == 365 && matches!(key.branch, 1 | 2 | 4 | 5) {
        return keep_out::prepare(w, p);
    }
    if (key.branch, key.id) == (1, 307) {
        crystal::prepare(w, p);
    }
    if (key.branch, key.id) == (1, 113) {
        quake::prepare(p);
    }
    if (key.branch, key.id) == (1, 111) {
        curtain::prepare(w, p);
    }
    if (key.branch, key.id) == (1, 56) {
        for (_, op) in p.stages.iter_mut().flat_map(|stage| &mut stage.cues) {
            if let Command::Spawn(pillar) = op
                && pillar.id == 26359
            {
                for (_, op) in &mut pillar.stage.cues {
                    if let Command::Effect(fx) = op {
                        fx.bound = true;
                        fx.hold_last = true;
                    }
                }
            }
        }
    }
    if key.id == 37 && matches!(key.branch, 1 | 2 | 4 | 5) {
        // The second request is consumed as a notification while the
        // original cooldown is still running. There is no second cast.
        if w.buffs().contains_key("manaShield") {
            p.stages.clear();
            p.cost = Cost::default();
            p.free = true;
            p.autonomous.push(Command::RemoveBuff("manaShield"));
        } else {
            let [buff] = p.stages.as_mut_slice() else {
                return Err("invalidRule");
            };
            buff.cues
                .push((When::Exit, Command::Buff("manaShield", -1.)));
        }
        return Ok(());
    }
    if (key.branch, key.id) == (1, 34) && p.request.variant != 2 {
        return gate::prepare(w, p);
    }
    if key.branch == 1 {
        rune(w, p);
    }
    if (key.branch, key.id) == (1, 58) {
        black_hole::prepare(w, p);
    }
    if (key.branch, key.id) == (1, 57) {
        return fire_pillar::prepare(p);
    }
    if (key.branch, key.id) == (1, 55) && p.request.variant != 2 {
        lightning::prepare(p);
    }
    if (key.branch, key.id) == (1, 59) {
        arctic::prepare(p);
    }
    if (key.branch, key.id) == (1, 31) {
        // Sun Burst widens on frame 6, then loses its hit box on frame 7.
        // Both the sampled windows and lifetime included a 50 ms hit stop.
        let burst = p
            .stages
            .iter_mut()
            .flat_map(|s| &mut s.cues)
            .find_map(|(_, op)| match op {
                Command::Spawn(u) if u.id == 23015 => Some(u),
                _ => None,
            })
            .ok_or("invalidRule")?;
        let motion = w
            .library()
            .timed_motion(key, &burst.stage.motion, 1., None)
            .ok_or("missingMotion")?;
        burst.stage.duration = Some(motion.clock.duration_ms);
        burst.stage.cues.retain_mut(|(_, op)| match op {
            Command::Local("liveWindows", _) => false,
            Command::Install(hit) => {
                hit.pause = Some(50.);
                hit.close = motion.frame_start(7);
                true
            }
            _ => true,
        });
    }
    if (key.branch, key.id) == (1, 27) {
        return halloween::prepare(p);
    }
    if matches!((key.branch, key.id), (1 | 4 | 5, 20)) {
        // Slot 4 is replaced by slot 6 inside the same contact callback.
        // There is only one lash. Its three hit boxes come from whip.ani.
        let [lash] = p.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        let motion = w
            .library()
            .timed_motion(key, &lash.motion, lash.rate.unwrap_or(1.), None)
            .ok_or("missingMotion")?;
        lash.duration = Some(motion.clock.duration_ms);
        lash.cues.retain_mut(|(when, op)| match op {
            Command::Local("liveWindows", _) => false,
            Command::Install(hit) => {
                if hit.slot != "6" {
                    return false;
                }
                *when = When::Frame(3);
                hit.open = motion.frame_start(3);
                hit.close = motion.frame_start(6);
                hit.pause = Some(50.);
                hit.box6 = None;
                true
            }
            _ => true,
        });
    }
    if key.id == 17 && matches!(key.branch, 1 | 2 | 4 | 5) {
        for (_, op) in p.stages.iter_mut().flat_map(|s| &mut s.cues) {
            if let Command::Spawn(u) = op
                && u.id == 26223
            {
                u.stage.duration = Some(8000.);
                u.waypoints.clear();
                u.velocity = [0.; 3];
                u.stage
                    .cues
                    .push((When::Enter, Command::Local("orbitX", u.offset[0])));
                u.stage
                    .cues
                    .push((When::Enter, Command::Local("orbitY", u.offset[1])));
                for (_, cue) in &mut u.stage.cues {
                    if let Command::Install(hit) = cue {
                        hit.close = f64::INFINITY;
                        hit.single = true;
                    }
                }
            }
        }
    }
    if key.id == 16 && matches!(key.branch, 1 | 2 | 4 | 5) {
        return frost::prepare(w, p);
    }
    if key.id == 15 && matches!(key.branch, 1 | 2 | 4 | 5) {
        return lantern::prepare(w, p);
    }
    if key.id == 14 && matches!(key.branch, 1..=5) {
        // All five resume past the charge loop. Battle Mage reaches the
        // strike sooner at her own action rate and creates a chaser on hit.
        let [_, palm] = p.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        let rate = palm.rate.unwrap_or(1.);
        let motion = w
            .library()
            .timed_motion(key, &palm.motion, rate, None)
            .ok_or("missingMotion")?;
        palm.start_frame = 9;
        palm.duration = Some(motion.clock.duration_ms);
        palm.name = "magePalm".into();
        for (when, op) in &mut palm.cues {
            if let Command::Install(hit) = op {
                *when = When::Frame(10);
                hit.open = motion.frame_start(10);
                hit.close = motion.frame_start(12);
                hit.pause = Some(200.);
            }
        }
    }
    if matches!((key.branch, key.id), (1..=5, 4 | 12)) {
        let [stage] = p.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        // The recorded body clock includes the bag's hit stop.
        // The original motion gives both boundaries even on a miss.
        let motion = w
            .library()
            .timed_motion(key, &stage.motion, stage.rate.unwrap_or(1.), None)
            .ok_or("missingMotion")?;
        stage.duration = Some(motion.clock.duration_ms);
        let (open, close) = if key.id == 12 {
            stage.cues.push((
                When::Enter,
                Command::Local("swingDepth", f64::from(w.y_axis())),
            ));
            (3, 5)
        } else {
            (4, 6)
        };
        for (when, op) in &mut stage.cues {
            if let Command::Install(hit) = op {
                *when = When::Frame(open as i32);
                hit.open = motion.frame_start(open);
                hit.close = motion.frame_start(close);
                // Witch and Enchantress use the independent-attack
                // variant of Upper Swing, with shorter hit stop.
                hit.pause = Some(if key.id == 12 && matches!(key.branch, 4 | 5) {
                    80.
                } else {
                    120.
                });
            }
        }
    }
    Ok(())
}

pub(super) fn event(w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    if t.request().key.branch == 1
        && t.skill() == 391
        && t.object.is_none()
        && t.index == 1
        && signal == Signal::Frame(13)
    {
        // The first hold-and-lift marker attaches once, before either
        // planet is created. Frame 142 removes it before the final scene.
        let p = t.pose;
        let area = bounds(
            [-1000., -450., 0., 2000., 900., 400.],
            VolumeOrigin::new(p.x, p.y, 0., p.dir),
        );
        for (i, target) in w.targets().iter().enumerate() {
            let q = target.pose;
            let hurt = bounds(target.hurt(), VolumeOrigin::new(q.x, q.y, q.z, 1));
            if dnf_sim::control::overlaps(area, hurt) {
                out.push(Command::Status(
                    i,
                    "overpower",
                    t.frame_start(142) - t.elapsed,
                ));
            }
        }
    }
    if t.stage.name == "keepOutProbe" {
        return keep_out::probe(w, t, signal, out);
    }
    if t.stage.name == "transcendentCrystal" && signal == Signal::Update {
        return crystal::update(t, out);
    }
    if matches!(t.stage.name.as_str(), "quakeLoop" | "quakeGround") {
        return quake::event(w, t, signal, out);
    }
    if t.request().key.branch == 1 && t.skill() == 111 && matches!(t.object, Some(26416 | 26417)) {
        return curtain::event(w, t, signal, out);
    }
    if matches!(t.stage.name.as_str(), "arcticField" | "arcticPillar") {
        return arctic::event(w, t, signal, out);
    }
    if t.stage.name == "nightHollow" {
        return black_hole::event(w, t, signal, out);
    }
    if t.stage.name == "flameFloor" && signal == Signal::Update {
        return fire_pillar::acquire(w, t, out);
    }
    if t.object == Some(26358)
        && t.skill() == 56
        && t.request().key.branch == 1
        && signal == Signal::Update
    {
        wall(w, t, out);
        return;
    }
    if t.stage.name == "delayedLightning" && signal == Signal::Clock && t.frame < 0 {
        // The default live clock starts at registration. VP1's first
        // visible frame starts half a second later.
        out.push(Command::ClockAt((w.now() - t.start - 500.).max(0.)));
        return;
    }
    if t.stage.name == "lightningAim" {
        return lightning::event(w, t, signal, out);
    }
    if t.stage.name == "elementalGate" {
        return gate::event(w, t, signal, out);
    }
    if t.object == Some(26223) && t.skill() == 17 {
        match signal {
            Signal::Contact(_) => out.push(Command::Next),
            Signal::Update => {
                // Three arms start 120 degrees apart. The radius grows
                // ten units per second and the angular speed decreases.
                let p = t.from;
                let dt = t.elapsed * 0.001;
                let radius = 50. + 10. * dt;
                let angle = 5.448 * dt / (1. + 0.1 * dt)
                    - std::f64::consts::TAU * t.value("liveObject") / 3.;
                let dx = radius * angle.sin() - t.value("orbitX");
                let dy = radius * angle.cos() / 3.5 - t.value("orbitY");
                out.push(Command::Position([
                    p.x + dx * f64::from(p.dir),
                    p.y + dy,
                    p.z,
                ]));
            }
            _ => {}
        }
        return;
    }
    if t.object == Some(26221) && t.skill() == 16 {
        return frost::event(w, t, signal, out);
    }
    if t.skill() == 15 || t.stage.name == "mageJump" {
        return lantern::event(w, t, signal, out);
    }
    if t.origin.entity != 0 {
        return;
    }
    if t.stage.name == "magePalm" {
        let p = t.from;
        match signal {
            Signal::Enter if w.x_axis() == -p.dir => out.push(Command::Local("palmFixed", 1.)),
            Signal::Travel => {
                let dt = (t.elapsed.min(t.limit) - t.frame_start(9)).max(0.) * 0.001;
                let dx = if t.value("palmFixed") != 0. {
                    0.
                } else {
                    dt * t.rate * (675. - 400. * dt)
                };
                out.push(Command::Position([p.x + f64::from(p.dir) * dx, p.y, p.z]));
            }
            _ => {}
        }
        return;
    }
    if t.skill() != 12 || !matches!(t.request().key.branch, 1..=5) || signal != Signal::Travel {
        return;
    }
    // Both axes decelerate. Frame 1 restarts X faster and reverses Y.
    // Use the motion clock so contact freezes both axes simultaneously.
    let split = t.frame_start(1);
    let start = t.elapsed.min(split) * 0.001;
    let finish = (t.elapsed.min(t.limit) - split).max(0.) * 0.001;
    let slide = |v: f64, a: f64, dt: f64| {
        let s = dt.min(v / a);
        t.rate * s * (v - 0.5 * a * s)
    };
    let x = slide(360., 1800., start) + slide(500., 1500., finish);
    let y = slide(300., 1500., start) - slide(300., 1500., finish);
    let p = t.from;
    out.push(Command::Position([
        p.x + x * f64::from(p.dir),
        p.y + y * t.value("swingDepth"),
        p.z,
    ]));
}

// The pillars provide the rising hit boxes. A single manager owns
// settlement, so overlapping pillars cannot hit the same enemy twice.
fn wall(w: &World, t: &Track, out: &mut Vec<Command>) {
    let age = w.now() - t.start;
    if age >= 3015. {
        // Hit stop on the controller does not extend the wall's life.
        out.push(Command::Next);
        return;
    }
    if age > 350. {
        return;
    }
    let mut fields = Vec::new();
    for obj in w.objects() {
        let p = &obj.track;
        if p.origin.cast != t.origin.cast || p.object != Some(26359) {
            continue;
        }
        if let Some(frame) = p.motion.clock.frames.get(p.frame as usize) {
            let o = VolumeOrigin::new(p.pose.x, p.pose.y, p.pose.z, p.pose.dir);
            fields.extend(
                frame
                    .attack_boxes
                    .iter()
                    .map(|b| bounds(scale_box(b.map(f64::from), p.scale), o)),
            );
        }
    }
    out.push(Command::Fields(fields));
}

// The stationary-bag path includes two 50 ms stops. Remove them from
// the trajectory and from its linked draw and hit clocks together.
pub(super) fn pluto(cast: &mut Cast) -> Result<(), &'static str> {
    let cat = cast
        .stages
        .iter_mut()
        .flat_map(|p| &mut p.objects)
        .find(|o| o.id == 26222)
        .ok_or("invalidRule")?;
    let i = cat
        .path
        .windows(2)
        .rposition(|pair| pair[0].1 == pair[1].1 && (45.0..55.0).contains(&(pair[1].0 - pair[0].0)))
        .ok_or("invalidRule")?;
    let second = cat.path[i].0;
    let pause = cat.path.remove(i + 1).0 - second;
    let clock = |t: f64| t - (t - 5.).clamp(0., 50.) - (t - second).clamp(0., pause);
    cat.layer.ms = cat.layer.ms.map(clock);
    cat.motion_end = cat.motion_end.map(clock);
    for (at, _) in &mut cat.path {
        *at = clock(*at);
    }
    for fx in &mut cat.fx {
        let at = clock(fx.at);
        fx.ms = fx.ms.map(|ms| clock(fx.at + ms) - at);
        fx.at = at;
    }
    for hit in &mut cat.attacks {
        hit.at = clock(hit.at);
        hit.end = hit.end.map(clock);
        hit.pause = 50.;
        for (at, _) in &mut hit.windows {
            *at = clock(*at);
        }
    }
    Ok(())
}
