use super::*;
use crate::common::{area::strongest_in_reach, cost::cost};
use crate::{profile::*, registry::linked};

pub(super) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    let m = record(r.key);
    if w.cooldown(r.key.id) > 0. {
        return Err("cooldown");
    }
    // Commit the linked skill's changes only once the cast is accepted.
    let ready = Stage::new(308).rate(1.).whole();
    let mut start = match m.controls().linked(r.variant) {
        Some(85) => {
            if !w.has("hellbenter") {
                return Err("请先施放魔狱血刹");
            }
            hellbenter::consume_sword(ready)
        }
        Some(238) => {
            if w.cooldown(238) > 0. {
                return Err("血魔·弑天冷却中");
            }
            let riven = linked(w, 238, None).ok_or("missingLink")?;
            ready.enter(Command::Cooldown(238, cost(w, riven).cooldown))
        }
        _ => return Err("missingLink"),
    };
    let reach = field(m, 1);
    if let Some(i) = strongest_in_reach(w, reach, reach) {
        let center = w.targets()[i].pose;
        // In 7142 a bag 100 units behind the caster leaves Ready facing
        // away. Attack2 and all subsequent strokes face the locked bag.
        if (center.x - w.actor().pose.x) * (w.actor().pose.dir as f64) < 0. {
            start = start.exit(Command::Face(-w.actor().pose.dir));
        }
        start = start
            .enter(Command::Local("locked", 1.))
            .enter(Command::Local("x", center.x))
            .enter(Command::Local("y", center.y));
    }
    let mut stages = vec![start];
    // Four 40 ms hit stops. Consuming the 1 ms remainder as a third
    // 19.5 ms step each time delays the dive by four whole updates.
    let hit_stop = 2. * dnf_sim::WORLD_STEP_TICKS as f64 / dnf_sim::TICKS_PER_MS as f64;
    for i in 0..4 {
        let n = 310 + i;
        let key = |part: &str| Effect::new(format!("extreambloodattack{}{part}_00", i + 2));
        let at = if n % 2 == 1 { 1 } else { 2 };
        stages.push(
            Stage::new(n)
                .whole()
                .rate(1.)
                .invincible()
                .strike(Strike::new(192 + i, 1).pause(hit_stop))
                .enter(Command::Local("move", 0.))
                .enter(Command::Local("stop", 0.))
                // 7142 draws all three layers at 1067/850 width. The
                // sixth attack uses its own unscaled diagonal streak.
                .frame(
                    0,
                    key("undercover")
                        .at(50., 0., 0.)
                        .draw_scale(1067. / 850., 1.)
                        .depth(-2),
                )
                .frame(at, key("front").at(0., 1., 0.))
                .frame(at, key("back").at(0., -1., 0.).behind()),
        );
    }
    stages.push(Stage::new(314).whole().rate(1.).invincible().frame(
        0,
        Effect::new("newextreambloodattack6background_00").depth(-2),
    ));
    stages.push(
        Stage::new(315)
            .whole()
            .rate(1.)
            .invincible()
            .strike(Strike::new(196, 2).pause(70.))
            .exit(Effect::new("newextreambloodfinalend_00"))
            .exit(Effect::new("newextreambloodfinalendcover_00").depth(2)),
    );
    Ok(stages)
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, ops: &mut Vec<Command>) {
    if t.object.is_some() {
        return;
    }
    let m = record(t.request().key);
    let d = |i| field(m, i);
    let dir = t.pose.dir as f64;
    let target = t.value("locked") > 0.;
    match (t.index, s) {
        (1..=4, Signal::Travel) => {
            let crossing = |tag: &'static str| {
                let time = t.value(tag);
                if time > 0. {
                    return (time, false);
                }
                let due = t
                    .motion
                    .markers
                    .iter()
                    .any(|e| e.tag == tag && t.elapsed >= t.frame_start(e.frame as usize));
                (t.elapsed, due)
            };
            let (turn, entered) = crossing("move");
            if entered {
                ops.push(Command::Local("move", turn));
            }
            let (stop, ended) = crossing("stop");
            if ended {
                ops.push(Command::Local("stop", stop));
            }
            let attack = if target {
                t.value("x") - dir * d(4)
            } else {
                t.from.x + dir * d(10)
            };
            let entry = if t.index == 1 {
                dnf_sim::world::edge(attack - dir * d(10) / 2.)
            } else {
                t.from.x
            };
            let dt = (stop - turn) * 0.001;
            let retreat = ((d(11) + d(12) * dt / 2.) * dt + 0.5).floor();
            let x = entry
                + ((attack - entry) * (turn / d(t.index + 5)).min(1.)).trunc()
                + dir * retreat;
            ops.push(Command::Position([x, t.from.y, 0.]));
        }
        (5, Signal::Travel) => {
            let first = if t.value("jump") == 0. {
                ops.push(Command::Local("jump", t.elapsed));
                t.elapsed
            } else {
                t.value("jump")
            };
            let u = ((t.elapsed - first) / d(2)).min(1.);
            let rise = (2. - u) * u;
            ops.push(Command::Position([
                (t.from.x + dir * 80. * rise).floor(),
                t.from.y,
                (d(5) * rise).trunc(),
            ]));
        }
        (5, Signal::Exit) => {
            let x = if target {
                t.value("x")
            } else {
                t.from.x + dir * d(0)
            };
            let y = if target { t.value("y") } else { t.from.y };
            ops.extend([
                Command::Local("leapX", t.pose.x),
                Command::Local("leapY", t.pose.y),
                Command::Local("leapZ", t.pose.z),
                Command::Position([x, y + 10., 0.]),
            ]);
        }
        (6, Signal::Contact(i)) => ops.push(Command::Schedule(
            w.next_world_update(),
            vec![Command::RepeatHit(i)],
        )),
        (6, Signal::Frame(f)) => {
            if f == 0 {
                for (name, depth) in [
                    ("extreambloodattack6front_00", 1),
                    ("extreambloodattack6back_00", -1),
                ] {
                    ops.push(
                        Effect::new(name)
                            .depth(depth)
                            .at(
                                (t.value("leapX") - t.pose.x) * dir,
                                t.value("leapY") - t.pose.y,
                                t.value("leapZ"),
                            )
                            .into(),
                    );
                }
                for (name, depth) in [
                    ("extreambloodattack6undercover_00", -2),
                    ("newextreambloodfinalcovera_00", 2),
                    ("newextreambloodfinalcoverb_00", 3),
                    // 7142 registers the opaque backdrop last but draws it
                    // before the diagonal streak and the rear blood spray.
                    ("newextreambloodfinalback_00", -3),
                ] {
                    ops.push(Effect::new(name).depth(depth).into());
                }
            }
            for e in t.motion.markers.iter().filter(|e| e.frame == f) {
                match e.tag.as_str() {
                    "1hit" | "Start Cut" => {
                        ops.push(Spawn::new(109062047, if e.tag == "1hit" { 3 } else { 5 }).into())
                    }
                    "finish" => {
                        let mut final_hits = Spawn::new(109062048, 4)
                            .pulses(d(16) as u32, d(17))
                            .frame_boxes();
                        if t.variant() == 0 {
                            // With the sword link, 7142 starts the 150 ms reset
                            // cycle at registration, before the first contact.
                            final_hits = final_hits.scene_clock();
                        }
                        ops.push(final_hits.into());
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
}
