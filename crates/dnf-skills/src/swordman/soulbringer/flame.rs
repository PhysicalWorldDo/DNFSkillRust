use super::*;

pub(super) fn plan(w: &World, r: Request) -> Vec<Stage> {
    let m = record(r.key);
    if r.key.id == 111 {
        // The actor draws at unit scale. Frames 8–11 expand the attack boxes.
        let mut strike = Strike::new(82, 1);
        strike.scale = field(m, 2) / 100.;
        return vec![Stage::new(126).strike(strike)];
    }
    let v = r.variant;
    // Both ordinary and Sieg use the A motions. VP2 keeps 26398 but
    // compresses the 18 attack windows into a 400 ms rain.
    let n = if v == 2 { 415 } else { 164 };
    let life = row(m, r.level, 1) * if v == 2 { 0.4 } else { 1. };
    let count = multi(w, r, "attack").0;
    let range = row(m, r.level, 0) * if v == 2 { 1.4 } else { 1. };
    let stones = Spawn::new(26398, "attack")
        .scale(range / 100.)
        .frame_boxes()
        .scene_clock()
        .pulses(count, life / count as f64)
        .life(life);
    let mut rain = Stage::new(n + 1).rate(1.).ms(life).enter(stones);
    if v == 1 {
        rain.reduction = 0.7;
    }
    vec![Stage::new(n).rate(cast_rate(w, r, n)), rain]
}
pub(super) fn hit(i: usize) -> Command {
    Spawn::new(30582, "flame")
        .strike(Strike::new(-1, "flame").pause(10.))
        .hide()
        .lock(i)
        .life(65.)
        .into()
}
pub(super) fn shadow(w: &World, t: &Track, i: usize, n: u32, ops: &mut Vec<Command>) {
    let victim = &w.targets()[i];
    if !w.has("kalla") || w.flag("flameDisabled") || victim.hp <= 0 || victim.mode == "immune" {
        return;
    }
    let Some(r) = linked(w, 82, Some(0)) else {
        return;
    };
    let data = |index| field(record(r.key), index);
    let life = data(20) + w.base_step();
    let interval = multi(w, r, "flame").1;
    let stacks: Vec<_> = w
        .objects()
        .iter()
        .filter(|o| o.track.object == Some(109137648) && o.anchor == Some(i))
        .map(|o| &o.track)
        .collect();
    let room = (data(5) as usize).saturating_sub(stacks.len());
    // The repeated sword floor keeps the three original attachments. Each
    // new pulse renews the one least recently applied to this target.
    let same_floor = room == 0
        && t.skill() == 262
        && t.variant() == 2
        && t.object == Some(30582)
        && stacks.iter().all(|s| s.origin.cast == t.origin.cast);
    let renew = if same_floor {
        let applied = |s: &Track| s.start.max(s.value("floorRefresh"));
        stacks
            .iter()
            .copied()
            .min_by(|a, b| applied(a).total_cmp(&applied(b)))
    } else {
        stacks.last().copied()
    };
    for part in 0..n as usize {
        ops.push(Command::Status(i, "darkFlame", data(20)));
        if part >= room
            && let Some(layer) = renew
        {
            let now = layer.elapsed;
            let mut commands = vec![hit(i), Command::Local("due", now + interval)];
            let remaining = if same_floor {
                commands.push(Command::Local("floorRefresh", w.now()));
                // The immediate hit counts as the first round. Both traces
                // release the layer half a period after the last timed hit.
                data(20) - interval * 0.5
            } else {
                life
            };
            commands.push(Command::Limit(now + remaining));
            ops.push(Command::Object(layer.origin.entity, commands));
            continue;
        }
        let z = if t.skill() == 262 {
            (victim.hurt()[5] * 0.7).trunc()
        } else {
            0.
        };
        let mut flame = Spawn::new(109137648, "")
            .source(r)
            .target(i)
            .at(0., 1., z)
            .life(life)
            .on(When::Enter, Command::Local("due", interval))
            .on(When::Enter, Command::Local("period", interval))
            .on(When::Enter, Command::Local("victim", i as f64));
        flame.face = Some(victim.pose.dir);
        if t.skill() == 262 && t.variant() == 2 && t.object == Some(30582) {
            // Each floor attachment keeps one looping back across renewals.
            // Its owner releases the draw when the extended lifetime ends.
            let mut back = Effect::new("kallanewdebuffback_00")
                .rate(1.)
                .behind()
                .attach();
            back.hold_last = true;
            ops.push(flame.on(When::Enter, back).into());
        } else {
            ops.push(cycle(w, r, flame, 0., life, "kallanewdebuffback_00", -1).into());
        }
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match (t.skill(), t.object, s) {
        (82, Some(109137648), Signal::Update) => {
            let i = t.value("victim") as usize;
            if w.targets()[i].hp == 0 {
                out.push(Command::Finish);
            } else if t.elapsed >= t.value("due") && t.elapsed < t.limit {
                out.extend([
                    hit(i),
                    Command::Local("due", t.value("due") + t.value("period")),
                ]);
            }
        }
        (111, None, Signal::Frame(f)) => {
            if let Some([x, y, z, ..]) = t.marker(f, "Create AttackEffect") {
                out.push(
                    Effect::new("newghostsidewind_00")
                        .rate(1.)
                        .scale(field(record(t.request().key), 2) / 100.)
                        .at(*x, *y, *z)
                        .into(),
                );
            }
            if f == 10 {
                out.extend([Command::Key("attack2".into()), Command::Clear]);
            }
        }
        (111, None, Signal::Contact(i)) => {
            if summon::kalla_summoned(w) {
                let n = if t.strike().is_some_and(|s| s.key == "attack1") {
                    field(record(t.request().key), 4) as u32
                } else {
                    1
                };
                shadow(w, t, i, n, out);
            }
            let p = w.targets()[i].pose;
            out.push(Command::MoveTarget(
                i,
                [t.pose.x + t.pose.dir as f64 * 80., p.y, p.z],
            ));
        }
        (44, None, Signal::Frame(1)) if t.index == 1 => {
            let mut e = Effect::new("newtombstonebodyeffect_00");
            if let Some([x, y, z, ..]) = t.marker(1, "Create BodyEffect") {
                e = e.at(*x, *y, *z);
            }
            out.push(e.into());
        }
        (44, Some(26398), Signal::Update)
            if w.now() - t.start < t.limit && w.now() >= t.value("stoneDue") =>
        {
            // Restart the visual timer at each drop. Attack windows stay
            // anchored to registration (17 VP2 ground draws, 18 hits).
            let interval = t.strike().unwrap().interval;
            out.push(Command::Local("stoneDue", w.now() + interval));

            // The ground and falling layers share one random point and face.
            // Native horizontal offsets reach 172 and 292 px respectively.
            let [angle, radius, face] = w.effect_samples();
            let angle = angle * std::f64::consts::TAU;
            let radius = radius.sqrt() * t.scale * if t.variant() == 2 { 60. } else { 50. };
            let mut at = t.pose;
            at.x += (angle.cos() * radius).trunc();
            at.y += (angle.sin() * radius * 0.29).trunc();
            at.dir = if face < 0.5 { -1 } else { 1 };
            out.push(Command::ConsumeSamples(3));
            let stone = if t.variant() == 1 {
                "newtombstoneeffectvp_02"
            } else {
                out.push(Command::EffectAt(
                    at,
                    Effect::new("newtombstoneeffectbottom_00").depth(-3),
                ));
                "newtombstoneeffect_02"
            };
            let depth = if at.y < t.pose.y { -1 } else { 1 };
            out.push(Command::EffectAt(at, Effect::new(stone).depth(depth)));
        }
        (44, Some(_), Signal::Contact(i)) => shadow(w, t, i, 1, out),
        _ => {}
    }
}
