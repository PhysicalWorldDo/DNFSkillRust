use super::advanced::{blood_rate, pull};
use super::*;
use crate::profile::{field, record};

fn rage(w: &World, r: Request) -> Vec<Stage> {
    if r.variant == 2 {
        let rate = blood_rate(w, r);
        let x = field(record(r.key), 19);
        let scar = |id, name: &str, y, pause| {
            Spawn::new(id, name)
                .at(x, y, 0.)
                .rate(rate)
                .scale(1.5)
                .draw_first()
                .map_hit(|s| s.pause(pause))
        };
        return vec![
            Stage::new(383)
                .rate(rate)
                .enter(Command::Hp(-((w.actor().hp as f64 * 0.03).trunc() as i64)))
                .on(
                    When::Marker("createStart"),
                    scar(109128477, "finish", 2., 40.),
                ),
            Stage::new(384).rate(rate).on(
                When::Marker("createFinish"),
                scar(109128478, "attack1", 1., 20.),
            ),
        ];
    }
    let mut stages = vec![];
    if r.variant == 0 {
        stages.push(
            Stage::new(188)
                .frame(0, Effect::new("ragestartcast_00"))
                .frame(5, Effect::new("ragestartfront_00"))
                .exit(Spawn::new(26724, 1).x(80.).radius(160.)),
        );
    }
    for n in 0..4 {
        let mut stage = Stage::new(189 + n)
            .enter(Spawn::new(26720 + n, 2).x(85.).radius(165.).pulses(2, 65.))
            .frame(
                2,
                Effect::new(format!("rageloop0{}shadow_00", n + 1)).behind(),
            );
        if r.variant == 1 {
            stage.reduction = 0.5;
        }
        stages.push(stage);
    }
    let mut last = Stage::new(193)
        .strike(Strike::new(116, "finish").pulses(2, 65.))
        .frame(2, Effect::new("rageendfront_06"));
    if r.variant == 1 {
        last.reduction = 0.5;
    }
    stages.push(last);
    stages
}

fn slash(n: u32, slot: u32, key: u32) -> Stage {
    let stage = Stage::new(n).hit(slot, key);
    let (prefix, suffix) = match n {
        267 | 410 | 411 => ("1hit", "04"),
        268 => ("2hit", "02"),
        269 => ("3hit", "07"),
        270 => ("3hitfail", "04"),
        _ => return stage,
    };
    // Only the second rising slash skips the seven windup frames.
    let vp = if n == 411 { "vp" } else { "" };
    let layer = |name| {
        let e = Effect::new(name);
        if matches!(slot, 216 | 217) {
            e.attach()
        } else {
            e
        }
    };
    stage
        .frame(0, layer(format!("{prefix}back{vp}_00")).behind())
        .frame(0, layer(format!("{prefix}front{vp}_{suffix}")))
}

fn vp_slash(motion: u32) -> Stage {
    let horizontal = motion == 268;
    let mut stage = if horizontal {
        slash(motion, 217, 2).frame(
            0,
            Effect::new("character/swordman/effect/animation/fatalblood/2hitfrontb_00.ani")
                .at(0., 2., 0.),
        )
    } else {
        slash(motion, 216, 1)
    };
    stage.reduction = 0.8;
    stage.whole().on(
        When::Marker("createDust"),
        Effect::new("fatalbloodvp1dashdust_00").at(0., 5., 0.),
    )
}

fn advance_slash(w: &World, t: &Track, ops: &mut Vec<Command>) {
    let Some(marker) = t.motion.markers.iter().find(|m| m.tag == "move") else {
        return;
    };
    let elapsed = t.elapsed - t.frame_start(marker.frame as usize);
    if elapsed <= 0. {
        return;
    }
    let data = record(t.request().key);
    let field_index = if t.value("forward") > 0. { 4 } else { 2 };
    let speed = (field(data, field_index) * t.rate).trunc();
    let acceleration = (field(data, field_index + 1) * t.rate).trunc();
    let seconds = elapsed / 1000.;
    let dx = ((speed + 0.5 * acceleration * seconds) * seconds).round();
    let x = t.from.x + t.pose.dir as f64 * dx;
    ops.push(Command::Position([x, t.pose.y, t.pose.z]));
    pull(w, ops);
}
pub(super) fn plan(w: &World, r: Request) -> Vec<Stage> {
    if r.key.id == 278 {
        return rage(w, r);
    }
    match r.variant {
        1 => [410, 268, 411, 268].into_iter().map(vp_slash).collect(),
        2 => {
            let speed = blood_rate(w, r);
            let fraction = field(record(r.key), 26) / 100.;
            vec![
                Stage::new(387)
                    .rate(speed)
                    .enter(Command::Hp(-((w.actor().hp as f64 * fraction) as i64))),
                Stage::new(388)
                    .rate(speed)
                    .strike(Strike::new(218, 3).pause(0.)),
            ]
        }
        _ => vec![
            slash(267, 167, 1),
            slash(268, 168, 2),
            slash(269, 169, 3).exit(Command::StopAfter),
            slash(270, 170, 3),
        ],
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, ops: &mut Vec<Command>) {
    match (t.skill(), t.variant(), s) {
        (278, 2, Signal::Contact(i)) if t.object == Some(109128477) => {
            if t.count == 1 {
                ops.push(Command::Schedule(
                    w.next_world_update(),
                    vec![Command::Hp(w.actor().max_hp / 20)],
                ));
            }
            let mut secondary = Strike::new("-1", "finish").pause(40.).window(0.001, 65.);
            secondary.sound = t.table.as_ref().and_then(|a| a.sound.clone());
            ops.push(
                Spawn::new(30582, "finish")
                    .hide()
                    .strike(secondary)
                    .life(65.)
                    .lock(i)
                    .into(),
            );
        }
        (318, 0, Signal::Contact(_)) => ops.push(Command::Local("touched", 1.)),
        (318, 0, Signal::Exit) if t.index == 1 && t.value("touched") == 0. => {
            ops.push(Command::Goto(3))
        }
        (318, 1, Signal::Frame(f)) if t.marker(f, "keyDownCheck").is_some() => {
            ops.push(Command::Local(
                "forward",
                f64::from(w.x_axis() == t.pose.dir),
            ));
        }
        (318, 1, Signal::Update) => advance_slash(w, t, ops),
        (318, 2, Signal::Contact(_)) if t.stage.motion == "388" => {
            if t.strike().is_some_and(|s| !s.key.is_empty()) {
                ops.push(Command::Hp(w.actor().max_hp * 15 / 100));
            }
            ops.push(Command::ContinueMotion("389".into()));
            for name in [
                "fatalbloodvpscreenwave_00",
                "fatalbloodvpslashhit_00",
                "fatalbloodvpeffectfronthit_03",
                "fatalbloodvpeffectbackhit_08",
                "fatalbloodvpeffectbottomhit_00",
            ] {
                ops.push(Effect::new(name).depth(2).into());
            }
        }
        (318, 2, Signal::Frame(f)) if t.marker(f, "4hit").is_some() => {
            let mut hit = Strike::new(219, "")
                .pause(100.)
                .window(t.elapsed + 0.001, f64::INFINITY);
            hit.sound = w.weapon_cue(t.request().key, 2).map(str::to_owned);
            ops.push(Command::Install(hit));
        }
        _ => {}
    }
}
