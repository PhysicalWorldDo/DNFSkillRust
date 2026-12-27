use super::*;
use dnf_sim::control::{VolumeOrigin, bounds, overlaps, scale_box};

fn duration(w: &World, r: Request, name: &str) -> f64 {
    w.library()
        .motion(r.key, name, 1.)
        .map_or(0., |m| m.clock.duration_ms)
}
pub(super) fn finish(w: &World) -> Option<InputAction> {
    let mist = w
        .objects()
        .iter()
        .find(|o| o.track.object == Some(17024) && o.track.value("finished") == 0.)?;
    // Both observed preset sequences consumed the second press but failed
    // the cast check. Leave selection, cooldown and costs to World::button.
    if w.selection().variant == 1 && mist.track.variant() == 1 {
        return None;
    }
    Some(InputAction::Apply(vec![Command::Object(
        mist.track.origin.entity,
        vec![Command::Trigger("finish")],
    )]))
}
// linked() can fall back to the catalog level. A disabled spirit must not
// be learned by summoning it. The two observed damage sources used group 0.
pub(super) fn available(w: &World, skill: u32) -> Option<Request> {
    if learned(w, skill) == 0 || w.cooldown(skill) > 0. {
        return None;
    }
    linked(w, skill, None).filter(|r| r.variant == 0)
}

fn side_ghost(r: Request, id: u32, name: &str, y: f64, hold: f64) -> Spawn {
    let mut side = Spawn::new(id, "")
        .source(r)
        .at(-100., y, 0.)
        .on(When::Enter, Command::Local("bladeGhostHold", hold));
    for (part, depth) in [("aback", -1), ("afront", 1), ("b", 2)] {
        let mut glow = Effect::new(format!("newsummonghost{name}bodyeffect{part}_00"))
            .attach()
            .depth(depth);
        glow.hold_last = true;
        side = side.on(When::Enter, glow);
    }
    side
}

// The hit belongs to the associated skill and its cast. The target index
// selects a victim but must never replace the producer's world position.
pub(super) fn relay(t: &Track, target: usize) -> Spawn {
    let mut hit = Strike::new(-1, "attack").pause(0.);
    hit.direct = Some(target);
    if let Some(table) = &t.table {
        hit.sound = Some(table.sound.clone().unwrap_or_default());
    }
    // The 20012 starts at the ice field, whereas the Rasa timer starts at
    // the caster, before its Move cue offsets the visible field.
    Spawn::new(30582, "")
        .from(t.from)
        .strike(hit)
        .hide()
        .life(65.)
        .on(When::Time(0.), Command::Recheck)
        .on(When::Contact, Command::Finish)
}

// The 7142 field is 122 units ahead of the caster in both directions.
// Spawn offsets already include the caster's facing.
const FIELD_OFFSET: f64 = 122.;

fn floor_layer(follow: bool, phase: &str) -> Effect {
    let (name, depth) = if follow {
        ("bladephantom_talisman", 1)
    } else {
        ("magic_circle", -3)
    };
    let mut fx = Effect::new(format!("{name}_{phase}")).attach().depth(depth);
    fx.group = Some(17024);
    fx.hold_last = phase == "loop";
    fx
}

pub(super) fn plan(w: &World, r: Request) -> Vec<Stage> {
    let speed = (rate(w, r.key) * 100.).floor() / 100.;
    let m = record(r.key);
    let value = |i| row(m, r.level, i);
    let follow = r.variant == 1;
    let life = value(2) - if follow { 2000. } else { 0. };
    let finish = duration(w, r, "finish_circle");
    let end = life - duration(w, r, "mist_end") - finish;

    // 7142 Lv21: 141.7 / 101.6 ms between registrations. Keep deadlines
    // relative to the original field, independent of update granularity.
    // The damage-group divisor is not a limit on the number of attacks.
    let interval = if follow {
        field(m, 1) + 1.6
    } else {
        value(10) + 1.7
    };
    let mut mist = Spawn::new(17024, "")
        .depth(-1)
        .scale(value(3) / 240.)
        .next_update()
        .on(When::Enter, Command::Local("end", end))
        .on(When::Enter, Command::Local("finishTime", finish))
        .on(When::Enter, Command::Local("interval", interval))
        .on(When::Enter, Command::Local("next", value(1) + interval))
        .on(When::Enter, floor_layer(follow, "start"));
    if follow {
        mist = mist.follow();
    } else {
        mist = mist.x(FIELD_OFFSET);
    }
    let mut cast = Stage::new("throw2").rate(speed).whole().enter(mist);
    if follow {
        for col in [5, 7] {
            cast = cast.enter(
                Spawn::new(109064750, "")
                    .at(field(m, col), 0., field(m, col + 1))
                    .follow(),
            );
        }
    }
    if r.variant == 2 {
        if let Some(khazan) = available(w, 25) {
            cast = cast
                .enter(side_ghost(khazan, 109129010, "khazan", -50., field(m, 14)))
                .enter(Command::Buff("phantoms", field(m, 14)));
        }
        if let Some(bremen) = available(w, 41) {
            cast = cast.enter(side_ghost(bremen, 109129011, "bremen", 50., field(m, 17)));
        }
        cast = cast.enter(Command::Trigger("bladePhantomSummon"));
    }
    vec![Stage::new("throw1").rate(speed).whole(), cast]
}
fn attack(w: &World, t: &Track, out: &mut Vec<Command>) {
    let r = t.request();
    let Some(motion) = w.library().motion(r.key, "slash1", 1.) else {
        return;
    };
    let Some(frame) = motion.clock.frames.first() else {
        return;
    };
    let p = t.pose;
    let boxes: Vec<_> = frame
        .attack_boxes
        .iter()
        .map(|b| {
            bounds(
                scale_box(b.map(f64::from), t.scale),
                VolumeOrigin::new(p.x, p.y, p.z, p.dir),
            )
        })
        .collect();
    let victims: Vec<_> = w
        .targets()
        .iter()
        .filter(|q| {
            let v = q.pose;
            q.hp > 0
                && q.mode != "immune"
                && (q.statuses.contains_key("ghostMark")
                    || boxes.iter().any(|&area| {
                        overlaps(area, bounds(q.hurt(), VolumeOrigin::new(v.x, v.y, v.z, 1)))
                    }))
        })
        .collect();
    if victims.is_empty() {
        return;
    }
    let radius = row(record(r.key), r.level, 3);
    let [choice, x, dx, y, z] = w.effect_samples();
    let victim = victims[(choice * victims.len() as f64) as usize];
    let x = (x * (radius * 2. + 1.)).floor() - radius;
    let dx = (dx * 39.).floor() - 19.;
    let mut origin = p;
    origin.x += x;
    origin.y += (y * 100.).floor();
    origin.z = 100. + (z * 50.).floor();
    origin.dir = if x < 0. { -1 } else { 1 };
    let mut hit = victim.pose;
    hit.x += dx;
    hit.z = 0.;
    hit.dir = if dx > 0. { -1 } else { 1 };
    out.extend([
        Command::ConsumeSamples(5),
        Spawn::new(17026, "")
            .from(origin)
            .draw_first()
            .cue_on_spawn()
            .into(),
        Spawn::new(17027, 1)
            .from(hit)
            .draw_first()
            .cue_on_spawn()
            .map_hit(|h| h.pause(10.))
            .into(),
    ]);
}
fn close(w: &World, t: &Track, out: &mut Vec<Command>) {
    if t.value("finished") != 0. {
        return;
    }
    let age = (w.now() - t.start).min(t.value("end"));
    out.extend([
        Command::Local("finished", 1.),
        Command::Local("fade", age + t.value("finishTime")),
    ]);
    // The same two entities enter their 490 ms exit animation. Removing
    // them here would skip their Exit signals and Remove receipts.
    for follower in w
        .objects()
        .iter()
        .filter(|o| o.track.object == Some(109064750) && o.track.origin.cast == t.origin.cast)
    {
        out.push(Command::Object(
            follower.track.origin.entity,
            vec![
                Command::Local("finished", 1.),
                Command::ObjectMotion("bladephantom_bladephantom_ghost_end_talisman".into(), 1.),
            ],
        ));
    }
    let mut pos = t.pose;
    pos.dir = 1;
    let mut cuts = Spawn::new(17028, 2)
        .from(pos)
        .at(0., 1., 0.)
        .scale(t.scale)
        .draw_first()
        .cue_on_spawn();
    for f in [0, 3, 7, 8] {
        cuts = cuts.on(When::Frame(f), Command::Clear);
    }
    out.extend([
        cuts.into(),
        Spawn::new(17029, "finish")
            .from(pos)
            .at(0., 0., 100.)
            .scale(t.scale)
            .draw_first()
            .cue_on_spawn()
            .into(),
    ]);
}

fn update_field(w: &World, t: &Track, out: &mut Vec<Command>) {
    if t.value("fading") != 0. {
        return;
    }
    let age = w.now() - t.start;
    let follow = t.variant() == 1;
    if t.value("finished") != 0. && age >= t.value("fade") {
        // The original 17024 owns the end clip and the corresponding floor
        // layer. Its natural Exit releases both after the 560 ms mist end.
        out.extend([
            Command::Local("fading", 1.),
            Command::ClearLayers(t.object),
            Command::ObjectMotion("mist_end".into(), 1.),
            floor_layer(follow, "end").into(),
        ]);
        return;
    }
    if t.motion.clock.looped {
        if t.elapsed >= t.motion.clock.duration_ms {
            out.push(Command::LoopClip);
        }
    } else if age >= t.motion.clock.duration_ms {
        out.extend([
            Command::ClearLayers(t.object),
            Command::ObjectMotion("mist_loop".into(), 1.),
            floor_layer(follow, "loop").into(),
        ]);
    }
    if t.value("finished") != 0. {
        return;
    }
    let end = t.value("end");
    if age >= end {
        close(w, t, out);
        return;
    }
    if t.value("bladeWindAt") != 0. {
        return;
    }
    let wind = end - field(record(t.request().key), 12);
    let next = t.value("next");
    if age >= next && next < wind {
        // A miss consumes the opportunity. Pending hits may still land in
        // the wind-up, but it cannot create any new pairs.
        out.push(Command::Local("next", next + t.value("interval")));
        attack(w, t, out);
    }
    if age >= wind {
        out.extend([
            Command::Local("bladeWindAt", w.now()),
            Effect::new("slash_before").attach().scale(t.scale).into(),
        ]);
    }
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let r = t.request();
    let m = record(r.key);
    match (t.object, s) {
        (Some(17024), Signal::Update) => update_field(w, t, out),
        (Some(17024), Signal::Trigger("finish")) => close(w, t, out),
        (Some(17029), Signal::Frame(f)) if t.marker(f, "set flag") == Some([2.].as_slice()) => {
            // The actor can have returned to idle or selected another
            // skill. Give the flag to the field which created this finish.
            if let Some(field) = w.objects().iter().map(|o| &o.track).find(|field| {
                field.object == Some(17024)
                    && field.origin.cast == t.origin.cast
                    && field.value("bladeFlashAt") == 0.
            }) {
                out.push(Command::Object(
                    field.origin.entity,
                    vec![Command::Local("bladeFlashAt", w.now())],
                ));
            }
        }
        (Some(17024), Signal::Exit) => {
            // The last room fade ends just after the natural mist exit.
            // Preserve its clock without keeping an extra object alive.
            if t.value("fading") != 0. && t.value("bladeFlashAt") > 0. {
                out.push(Command::Set("bladeMistTail", t.value("bladeFlashAt")));
            }
            // Dash graphics end individually. The 17026 entities are
            // retired as a group with this field, never with another cast.
            for obj in w
                .objects()
                .iter()
                .filter(|o| o.track.object == Some(17026) && o.track.origin.cast == t.origin.cast)
            {
                out.push(Command::Object(
                    obj.track.origin.entity,
                    vec![Command::Next],
                ));
            }
        }
        (Some(17026), Signal::Update) if !t.hidden && t.elapsed >= t.limit => {
            out.extend([Command::Hide, Command::Limit(row(m, r.level, 2))]);
        }
        (Some(109064750), Signal::Update) if t.value("finished") == 0. && t.elapsed >= t.limit => {
            if t.motion.clock.looped {
                out.push(Command::LoopClip);
            } else {
                out.push(Command::ObjectMotion(
                    "bladephantom_bladephantom_ghost_loop_talisman".into(),
                    1.,
                ));
            }
        }
        (Some(17027), Signal::Contact(i)) => {
            out.push(Command::Status(i, "immobile", field(m, 10)));
        }
        _ => {}
    }
}
