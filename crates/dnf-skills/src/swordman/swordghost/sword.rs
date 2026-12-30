use super::*;
pub(super) fn plan(w: &World, r: Request) -> Vec<Stage> {
    let v = r.variant;
    match r.key.id {
        282 => {
            let mut stages: Vec<_> = (0..3)
                .map(|i| Stage::new(219 + i).hit(138 + i, i + 1))
                .collect();
            if learned(w, 304) > 0 {
                stages.push(
                    Stage::new(225)
                        .hit(144, "attack")
                        .enter(Command::Owner(linked(w, 304, None).unwrap())),
                );
            }
            stages
        }
        288 => {
            let speed = ((rate(w, r.key) * field(record(r.key), 2) / 100.) as f32 as f64 * 1000.)
                .trunc()
                / 1000.;
            vec![
                Stage::new(210).rate(speed),
                Stage::new(211).hit(128, "attack").rate(speed).enter(
                    Effect::new("animation/ghostpierce/ghostpierceattack_08")
                        .at(0., 1., 60.)
                        .rate(1.),
                ),
                Stage::new(212).rate(speed),
            ]
        }
        290 => vec![Stage::new(215).rate(1.)],
        292 => {
            let factor = field(record(r.key), 0) / 100. * if v == 1 { 1.25 } else { 1. };
            // The two independent ground effects receive whole percentages.
            let ground = (factor * 100.).trunc() / 100.;
            let mut hit = Strike::new(142, "attack");
            hit.scale = factor;
            vec![
                Stage::new(222),
                Stage::new(223)
                    .strike(hit)
                    .frame(
                        0,
                        Effect::new("animation/whiteghostslash/attackdustfront_08")
                            .rate(1.)
                            .scale(ground)
                            .at(0., 14., 0.),
                    )
                    .frame(
                        0,
                        Effect::new("animation/whiteghostslash/attackfloor_01")
                            .depth(-3)
                            .rate(1.)
                            .scale(ground)
                            .at(0., 14., 0.),
                    ),
            ]
        }
        295 => vec![
            if v == 1 {
                Stage::new(419).rate(rate(w, r.key) * 1.4)
            } else {
                Stage::new(200)
            }
            .hit(125, ""),
            Stage::new(if v == 1 { 420 } else { 201 })
                .hit(117, "attack")
                .frame(0, Effect::new("attackeffect_01").rate(1.).at(0., 1., 0.))
                .frame(
                    1,
                    Effect::new("attackb_03").rate(1.).behind().at(0., -1., 0.),
                )
                .frame(2, Effect::new("attackc_00").depth(-3).rate(1.)),
        ],
        302 if v == 1 => {
            let n = w.timer("dance").map_or(0, |t| t.value("step") as i32);
            let effect = format!(
                "vpsworddancebsattack{}front_{}",
                n + 1,
                if n == 1 { "04" } else { "01" }
            );
            let mut a = Stage::new(403 + n)
                .hit(220 + n, n + 1)
                .enter(Command::EndTimer("dance"))
                .on(
                    When::Marker("VPFrontEffect"),
                    Effect::new(effect).at(0., 1., 0.),
                );
            if n < 2 {
                a = a.exit(
                    Stage::timer("dance", field(record(r.key), 19))
                        .enter(Command::Local("step", (n + 1) as f64))
                        .timeline(),
                );
            }
            vec![a]
        }
        302 => {
            let mut stages = if v == 0 {
                vec![
                    Stage::new(257)
                        .hit(161, 1)
                        .on(
                            When::Marker("effect_1"),
                            Effect::new("sworddancebs01effecta_00"),
                        )
                        .on(
                            When::Marker("effect_1"),
                            Effect::new("sworddancebs01effect02_00"),
                        ),
                    Stage::new(258).hit(162, 2).on(
                        When::Marker("effect_2"),
                        Effect::new("sworddancebs02effect_04"),
                    ),
                    Stage::new(259).hit(163, 3).on(
                        When::Marker("effect_3"),
                        Effect::new("sworddancebs03effect_05"),
                    ),
                ]
            } else {
                vec![]
            };
            let mut hit = Strike::new(164, 4);
            hit.scale = if v == 2 { 1.35 } else { 1. };
            stages.push(
                Stage::new(260)
                    .strike(hit)
                    .on(
                        When::Marker("after effect"),
                        Effect::new("sworddancebs04effecta_after_00"),
                    )
                    .on(
                        When::Marker("after effect"),
                        Effect::new("sworddancebs04effectb_after_01"),
                    ),
            );
            stages
        }
        _ => unreachable!(),
    }
}
pub(super) fn surge(t: &Track, name: &str, speed: f64, accel: f64, out: &mut Vec<Command>) {
    let Some(start) = anchor(t, name) else {
        return;
    };
    let end = anchor(t, "stop").unwrap_or(t.limit);
    if t.elapsed < start {
        return;
    }
    let time = if t.stage.contact_interval == 0. {
        if t.value("start") == 0. {
            out.push(Command::Local("start", t.elapsed));
            return;
        }
        if t.elapsed >= end && t.value("stop") == 0. {
            out.push(Command::Local("stop", t.elapsed));
        }
        (if t.value("stop") > 0. {
            t.value("stop")
        } else {
            t.elapsed
        }) - t.value("start")
    } else {
        t.elapsed.min(end) - start
    };
    let sec = (time / 1000.).min(speed / -accel);
    let dist = (t.rate * sec * (speed + accel * sec / 2.) + 0.5).floor();
    out.push(Command::Position([
        t.from.x + t.pose.dir as f64 * dist,
        t.pose.y,
        t.pose.z,
    ]));
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.skill() == 288
        && let Signal::Contact(i) = s
    {
        if t.object.is_some() {
            let mut fx = Effect::new("ghostpierce/hit_02");
            fx.target = Some(i);
            out.push(fx.into());
        } else if t.count == 1 {
            out.push(
                Effect::new("ghostpierce/hit_02")
                    .at(field(record(t.request().key), 3), 1., 0.)
                    .rate(1.)
                    .into(),
            );
        }
    }
    if t.object.is_some() || t.origin.entity != 0 {
        return;
    }
    let data = |i| field(record(t.request().key), i);
    match (t.skill(), s) {
        (290, Signal::Frame(f)) if marker(t, f, "appendbuff").is_some() => {
            out.push(Command::Buff("binity", -1.))
        }
        (282, Signal::Update)
            if t.index == 2 && learned(w, 304) > 0 && marker(t, t.frame, "upper").is_some() =>
        {
            out.push(Command::Next)
        }
        (304, Signal::Update) => surge(t, "move", data(0), data(1), out),
        (304, Signal::Contact(i)) => {
            // Each follow-up is submitted on its own clock, starting at
            // contact. The first one lands inside the uppercut's hit stop.
            for n in 1..data(2) as u32 {
                let mut h = Strike::new(-1, "attack").pause(0.);
                h.sound = t.table.as_ref().and_then(|a| a.sound.clone());
                let mut hit = Spawn::new(30582, "").strike(h).lock(i).hide().life(1.);
                hit.stage.substep_while_idle = true;
                let mut timer = Stage::timer("upperSlash", n as f64 * data(3));
                timer.substep_while_idle = true;
                out.push(timer.exit(hit).timeline());
            }
        }
        (302, Signal::Update) if matches!(t.stage.motion.as_str(), "257" | "258") => {
            surge(t, "move", data(2), data(3), out);
        }
        (302, Signal::Contact(i)) if t.stage.motion == "260" && t.value("ended") == 0. => {
            // The fourth cut submits its extra receiver before hit stop.
            let mut h = Strike::new(-1, 4).pause(0.);
            h.sound = t.table.as_ref().and_then(|a| a.sound.clone());
            out.push(
                Spawn::new(30582, "")
                    .strike(h)
                    .lock(i)
                    .hide()
                    .life(1.)
                    .into(),
            );
        }
        (302, Signal::Update) if t.stage.motion == "260" => {
            let speed = data(4) * if t.variant() == 2 { 1.2 } else { 1. };
            surge(t, "finish move", speed, data(5), out);
            if t.value("ended") == 0. && marker(t, t.frame, "finish attack").is_some() {
                let mut hit = Strike::new(165, "finish");
                hit.scale = if t.variant() == 2 { 1.35 } else { 1. };
                out.extend([Command::Local("ended", 1.), Command::Install(hit)]);
            }
        }
        _ => {}
    }
}
