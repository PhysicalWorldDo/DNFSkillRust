use super::*;
use crate::common::area::gather;
pub(super) fn plan(w: &World, r: Request) -> Vec<Stage> {
    let m = record(r.key);
    let d = |i| field(m, i);
    match r.key.id {
        87 => {
            let (count, period) = multi(w, r, "swamp");
            // The fish and its first independent layer follow the swamp's
            // first update, while the actor is still on frame zero.
            let mut bite = Spawn::new(20054, "")
                .on(When::Enter, Effect::new("newblachefisheffect_00").rate(1.));
            if let Some(path) = w.library().object_attack(20054, 0) {
                bite = bite.strike(Strike::new(path, 1));
            }
            let mut mire = Spawn::new(20053, "swamp")
                .x(d(0))
                .radius(300.)
                .depth(-2)
                .pulses(count, period)
                .life(f64::from(count - 1) * period)
                .relay()
                .on(When::Enter, bite);
            // Keep the same collision cadence when the body returns to idle.
            mire.stage.substep_while_idle = !w.custom_steps();
            vec![Stage::new(88).at(0., mire)]
        }
        242 => vec![Stage::new(179)],
        342 => {
            let rate = (1000. + (rate(w, r.key) - 1.) * 10. * d(0)).trunc() / 1000.;
            [298, 299]
                .into_iter()
                .enumerate()
                .map(|(i, n)| {
                    let mut stage = Stage::new(n)
                        .rate(rate)
                        .scale(d(6) / 100.)
                        .manual_voice()
                        .hit(189 + i, 1 + i);
                    if let Some(cue) = w.library().cue(r.key, "voice", i) {
                        stage =
                            stage.frame(if i == 0 { 6 } else { 12 }, Command::Voice(cue.into()));
                    }
                    stage
                })
                .collect()
        }
        343 => {
            let mut gate = Stage::new(306).invincible().rate(1.).manual_voice();
            for (fx, z) in [
                ("newghostgatebackground_00", -2),
                ("newghostgatebottom_00", -3),
                ("newghostgatecover_00", 2),
            ] {
                gate = gate.frame(0, Effect::new(fx).depth(z).attach());
            }
            for (i, f) in [46, 67, 88].into_iter().enumerate() {
                if let Some(cue) = w.library().cue(r.key, "voice", 1 + i) {
                    gate = gate.frame(f, Command::Voice(cue.into()));
                }
            }
            if let Some(motion) = w.library().motion(r.key, "306", 1.) {
                gate = gate.frame(
                    motion.clock.frames.len() as i32 - 1,
                    Effect::new("newghostgateend_00").depth(2),
                );
            }
            for (i, (tag, id, key)) in [
                ("createAttack1DummyObject", 109054644, "door"),
                ("createAttack2DummyObject", 109054645, "open"),
                ("createAttack3DummyObject", 109054646, "cut"),
                ("createAttack4DummyObject", 109054647, "ghost"),
                ("createAttack5DummyObject", 109054649, "doorcut"),
            ]
            .into_iter()
            .enumerate()
            {
                let (n, interval) = multi(w, r, key);
                gate = gate.on(
                    When::Marker(tag),
                    Spawn::new(id, key)
                        .pulses(n, interval)
                        .frame_boxes()
                        .scene_clock()
                        .map_hit(|s| s.pause(if matches!(i, 1 | 2) { 1. } else { 0. })),
                );
            }
            vec![Stage::new(305).rate(1.), gate]
        }
        _ => unreachable!(),
    }
}
/// The two 20054 attacks used this compute scale in the Lv14 solo trials.
/// Neither the ghost count nor a per-ghost increment was observable.
pub(crate) fn blache_preset_scale(w: &World, r: Request) -> Option<f32> {
    if r.linked
        || r.finish
        || r.variant != 0
        || r.level != 14
        || w.flag("pvp")
        || w.flag("unprepared")
        || w.flag("flameDisabled")
        || w.var("intension") > 1.
        || w.actor().weapon != "katana"
    {
        return None;
    }

    // Only the profession's initial buffs have cast zero.
    for name in ["keiga", "kalla"] {
        if w.buffs().get(name)?.origin.cast != 0 {
            return None;
        }
    }
    if [18, 25, 41, 75, 82, 232, 265]
        .into_iter()
        .any(|id| w.last_cast_start(id).is_some())
    {
        return None;
    }

    if let Some(saya) = w.last_cast_start(36) {
        // Both right-facing pairs retained the original Saya through each bite.
        // The mire preserves Blache's facing and spawn offset after the actor
        // returns to idle. Do not use the actor's later pose or selection.
        let blache = w.last_cast_start(87)?;
        let mire =
            w.objects().iter().map(|o| &o.track).find(|t| {
                t.object == Some(20053) && t.request().key == r.key && t.start >= blache
            })?;
        let [bag] = w.targets() else { return None };
        let from = mire.from;
        if from.dir != 1
            || !bag.fixed
            || bag.pose.x <= from.x - field(record(r.key), 0)
            || bag.pose.y != from.y
            || bag.pose.z != from.z
        {
            return None;
        }

        // A newer cast, a linked field or a circle in its closing fade cannot
        // stand in for the active field of the preceding direct cast.
        let active = w.objects().iter().any(|o| {
            let t = &o.track;
            let source = t.request();
            t.object == Some(20012)
                && source.key == r.key.profession().skill(36)
                && source.level == 44
                && source.variant == 0
                && !source.linked
                && !source.finish
                && t.origin.cast != 0
                && t.origin.cast < mire.origin.cast
                && (saya..blache).contains(&t.start)
                && o.ready <= blache
                && t.from.dir == from.dir
                && t.strike().is_some_and(|hit| !hit.closed)
        });
        if !active {
            return None;
        }
    }

    // Pin the four native modifier rows and exclude edited practice builds.
    let catalog = dnf_catalog::six_profession_catalog();
    let profession = r.key.profession();
    if [(25, 11), (89, 23), (244, 14), (341, 7)]
        .into_iter()
        .any(|(id, level)| learned(w, id) != level)
        || w.actor().passives.iter().any(|(&id, &rank)| {
            catalog
                .find(profession.skill(id))
                .is_none_or(|skill| skill.level != rank)
        })
    {
        return None;
    }
    Some(1.6)
}

fn blache_room_stop(t: &Track, out: &mut Vec<Command>) {
    // World-space bounds from the two fixed 7142 props. They can stop the
    // fish once per attack table but never enter the damage target list.
    const PROPS: [[f64; 6]; 2] = [
        [145., 282., -9., 208., 298., 33.],
        [1405., 192., -9., 1468., 208., 33.],
    ];
    if t.value("blacheRoomStop") == 0.
        && let Some(ms) = t.table.as_ref().and_then(|table| table.pause)
        && dnf_sim::world::attack_bounds(t)
            .into_iter()
            .any(|hit| PROPS.iter().any(|&b| dnf_sim::control::overlaps(hit, b)))
    {
        // Contact with a bag in this update takes the maximum of the two stops.
        out.extend([Command::Local("blacheRoomStop", 1.), Command::Pause(ms)]);
    }
}

fn zig(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let r = t.request();
    match (t.object, s) {
        (None, Signal::Frame(f)) => {
            if let Some([x, ..]) = t.marker(f, "create zig") {
                // Both objects start on the next collision update. Sieg outlives
                // the caster's action and keeps that cadence through frame 25
                // of Finish and the last independent removals.
                let mut body = Spawn::new(25795, "").at(*x, -1., 0.);
                body.stage.substep_while_idle = !w.custom_steps();
                out.extend([
                    body.into(),
                    Spawn::new(25796, "zigwind").at(*x, 1., 0.).into(),
                ]);
            }
        }
        (Some(25796), Signal::Update) => {
            let (n, period) = multi(w, r, "zigwind");
            let step = ((w.now() - t.start) / period).floor();
            if step > n as f64 {
                out.push(Command::Close);
            } else if step > 1. && step != t.value("step") {
                out.extend([Command::Clear, Command::Local("step", step)]);
            }
            gather(w, out, t.pose.x, t.pose.y, field(record(r.key), 1), 700.);
        }
        (Some(25795), Signal::Update) if t.elapsed >= t.limit && t.value("state") < 2. => {
            let part = t.value("state") as usize + 1;
            if let Some(path) = w.library().object_motion(25795, part) {
                out.extend([
                    Command::Local("state", part as f64),
                    Command::ObjectMotion(path.into(), 1.),
                ]);
                if part == 1
                    && let Some(path) = w.library().object_attack(25795, 0)
                {
                    out.push(Command::Install(
                        Strike::new(path, "zig")
                            .pause(0.)
                            .window(0.001, f64::INFINITY),
                    ));
                } else {
                    out.extend([
                        Command::Close,
                        Spawn::new(25797, "zigsword").from(t.pose).into(),
                    ]);
                }
            }
        }
        (Some(25795), Signal::Frame(25)) if t.value("state") == 2. => {
            out.push(Spawn::new(25798, "zigfall").from(t.pose).into())
        }
        _ => {}
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let r = t.request();
    let data = |i| field(record(r.key), i);
    match (t.skill(), t.object, s) {
        (87, Some(20053), Signal::Update) => {
            gather(w, out, t.pose.x, t.pose.y, 315., data(5));
            // The last batch is submitted in the very update that retires
            // the swamp. Expiring objects skip the normal contact pass.
            if t.elapsed >= t.limit {
                out.push(Command::Recheck);
            }
        }
        (87, Some(30582), Signal::Contact(_)) => out.push(Command::Finish),
        (87, Some(20054), Signal::Frame(f)) => {
            if let Some([x, y, z, ..]) = t.marker(f, "Create Explosion") {
                if let Some(path) = w.library().object_attack(20054, 1) {
                    out.push(Command::Install(Strike::new(path, 2)));
                    out.push(Command::Local("blacheRoomStop", 0.));
                }
                for (name, depth) in [("newblacheattack_00", 1), ("newblacheattackbottom_00", -3)] {
                    out.push(Effect::new(name).at(*x, *y, *z).depth(depth).into());
                }
            }
        }
        (87, Some(20054), Signal::Update) if !w.flag("pvp") => blache_room_stop(t, out),
        (242, _, _) => zig(w, t, s, out),
        (342, None, Signal::Frame(f)) => {
            if t.marker(f, "createExpObject").is_some() {
                let mut p = t.pose;
                p.x += p.dir as f64 * data(8);
                p.z += data(9);
                out.extend([
                    Command::Local("riftX", p.x),
                    Command::Local("riftY", p.y),
                    Command::Local("riftZ", p.z),
                    Spawn::new(109054642, "explosion")
                        .from(p)
                        .scale(t.scale)
                        .rate(t.rate)
                        .map_hit(|s| s.pause(10.))
                        .into(),
                ]);
            }
            if t.marker(f, "createSwordObject").is_some() {
                let mut p = t.pose;
                p.x = t.value("riftX");
                p.y = t.value("riftY");
                p.z = t.value("riftZ");
                out.push(
                    Spawn::new(109054643, "sword")
                        .from(p)
                        .rate(t.rate)
                        .scale(data(7) / 100.)
                        .into(),
                );
            }
        }
        (342, Some(109054642), Signal::Frame(f)) => {
            if t.marker(f, "createMultiHitObject").is_some() {
                let (n, ms) = multi(w, r, "ghost");
                out.push(
                    Spawn::new(109054648, "ghost")
                        .from(t.pose)
                        .scale(t.scale)
                        .frame_boxes()
                        .pulses(n, ms)
                        .scene_clock()
                        .into(),
                );
            }
            if t.marker(f, "startAttraction").is_some() {
                out.push(Command::Local("pull", 1.));
            }
            if t.marker(f, "endAttraction").is_some() {
                out.push(Command::Local("pull", 0.));
            }
        }
        (342, Some(109054642), Signal::Update) if t.value("pull") > 0. => {
            gather(w, out, t.pose.x, t.pose.y, data(4), data(5))
        }
        _ => {}
    }
}
