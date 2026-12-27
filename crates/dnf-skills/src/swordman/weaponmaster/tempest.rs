//! Tempest uses a single collision ring. Sword stations are relative to
//! the caster, mirrored before clamping to the training room.
use super::*;
use crate::common::group::multi;
use dnf_sim::{
    Pose,
    world::{edge, lane},
};
use std::f64::consts::PI;

// Weapon, angular sector, upper tier and relative facing.
const PICKS: [(u32, u32, bool, i32); 24] = [
    (5, 13, true, 1),
    (1, 6, false, 1),
    (2, 23, true, -1),
    (4, 9, true, 1),
    (3, 2, false, -1),
    (5, 17, true, -1),
    (2, 12, false, 1),
    (4, 0, false, -1),
    (2, 7, true, 1),
    (2, 19, true, 1),
    (3, 20, false, -1),
    (2, 14, false, 1),
    (5, 21, true, -1),
    (4, 16, false, -1),
    (1, 15, true, -1),
    (1, 10, false, 1),
    (4, 3, true, 1),
    (3, 22, false, -1),
    (3, 11, true, 1),
    (5, 8, false, 1),
    (3, 5, true, 1),
    (1, 1, true, -1),
    (5, 4, false, -1),
    (1, 18, false, -1),
];

fn station(t: &Track, i: usize, ms: f64) -> Pose {
    let (_, sector, high, face) = PICKS[i];
    let m = record(t.request().key);
    let theta = (((sector as f64 + 0.5) * 360. / PICKS.len() as f64).floor()) * PI / 180.;
    let dir = t.value("direction");
    let center = edge(t.value("homeX") + dir * field(m, 0));
    Pose {
        x: edge(center + dir * (theta.cos() * field(m, 2)).trunc()),
        y: lane(t.value("homeY") - 1. + (theta.sin() * field(m, 2) * 0.29).trunc()),
        z: if high {
            150. + (5. + 5. * ((ms - 300.) * PI / 1400.).sin()).trunc().min(9.)
        } else {
            40.
        },
        dir: face * dir as i32,
    }
}
fn layer(name: &str) -> Effect {
    Effect::new(format!(
        "character/swordman/effect/animation/hundredsword/{name}.ani"
    ))
}

// The rising lights and the travelling swords are draws, not contact
// objects. Reuse the same groups when the swords settle on the ring.
const LIGHTS: u32 = 30;
const BURST: u32 = 40;
const ECHO: u32 = 50;

fn gather(t: &Track, out: &mut Vec<Command>) {
    let dir = t.value("direction");
    let center = edge(t.value("homeX") + dir * field(record(t.request().key), 0));
    let at = Pose {
        x: center,
        y: t.value("homeY"),
        z: 150.,
        dir: dir as i32,
    };
    // The eight lights close around the raised cluster. Their lifetime is
    // tied to the ready motion, independent of each effect's own ANI loop.
    if t.elapsed < t.frame_start(12) {
        let u =
            ((t.elapsed - t.frame_start(9)) / (t.frame_start(12) - t.frame_start(9))).clamp(0., 1.);
        for i in 0..8 {
            let theta = (i as f64 + u) * PI / 4.;
            let radius = 150. * (1. - u);
            let pos = Pose {
                x: center + dir * radius * theta.cos(),
                y: at.y + radius * theta.sin() * 0.29,
                ..at
            };
            out.push(Command::PlaceLayers(LIGHTS + i, pos));
        }
    }
    if t.elapsed >= t.frame_start(11) {
        let u = ((t.elapsed - t.frame_start(12)) / (t.frame_start(16) - t.frame_start(12)))
            .clamp(0., 1.);
        for i in 0..PICKS.len() {
            let target = station(t, i, 0.);
            let pos = Pose {
                x: center + (target.x - center) * (0.15 + 0.85 * u),
                y: at.y + (target.y - at.y) * u,
                z: at.z,
                dir: target.dir,
            };
            out.push(Command::PlaceLayers(i as u32 + 1, pos));
        }
    }
}

fn sweep(t: &Track, i: usize, age: f64, out: &mut Vec<Command>) {
    let from = t.pose;
    let next = if i + 1 < PICKS.len() {
        station(t, i + 1, age)
    } else {
        Pose {
            x: t.value("homeX"),
            y: t.value("homeY"),
            z: 0.,
            dir: t.value("direction") as i32,
        }
    };
    // The dash meets the next station. The long bright line is parallel
    // to the projected travel vector but crosses the middle of the field.
    let dx = next.x - from.x;
    let dy = (next.y - next.z) - (from.y - from.z);
    let face = if dx < 0. { -1 } else { 1 };
    let angle = (-dy).atan2(dx.abs());
    let mut dash = layer("dash").depth(-2);
    dash.angle_rad = angle;
    dash.group = Some(BURST);
    out.push(Command::EffectAt(Pose { dir: face, ..next }, dash));
    let mut slash = layer("slash").depth(3);
    slash.angle_rad = angle;
    slash.group = Some(BURST);
    let center = t.value("homeX") + t.value("direction") * field(record(t.request().key), 0);
    out.push(Command::EffectAt(
        Pose {
            x: edge(center),
            y: t.value("homeY"),
            z: 75.,
            dir: face,
        },
        slash,
    ));
    // A fading pose is visual only. Playing it as a new actor motion
    // would introduce an extra action and change collision timing.
    let mut echo = Effect::new(format!(
        "character/swordman/animation/hundredswordmoveslash{}.ani",
        PICKS[i].0
    ))
    .behind();
    echo.life = Some(300.);
    echo.group = Some(ECHO);
    let ghost = Pose {
        x: from.x + dx * 0.65,
        y: from.y + (next.y - from.y) * 0.65,
        z: from.z + (next.z - from.z) * 0.65,
        dir: face,
    };
    out.push(Command::EffectAt(ghost, echo));
    out.push(Command::LayerAlpha(ECHO, 110));
    for name in ["sworddisappear1", "sworddisappear2"] {
        let mut flash = layer(name).depth(2);
        flash.group = Some(BURST);
        out.push(Command::EffectAt(next, flash));
    }
    if next.z == 40. {
        let mut dust = layer("dust").behind();
        dust.group = Some(BURST);
        out.push(Command::EffectAt(Pose { z: 0., ..next }, dust));
    }
}

pub(super) fn plan(w: &World, r: Request) -> Vec<Stage> {
    let m = record(r.key);
    let mut seq = vec![
        Stage::new(76)
            .manual_media()
            .invincible()
            .rate((rate(w, r.key) - 0.108).max(0.1))
            .enter(layer("ready").attach()),
    ];
    let start = field(m, 1);
    let n = multi(w, r, "attack2").0 as usize;
    for (i, &(blade, _, _, _)) in PICKS.iter().take(n).enumerate() {
        let rate = if i == 0 {
            start / 100.
        } else {
            (start + (250. - start) * (i as f64 / 19.).min(1.)).floor() * 0.015
        };
        let mut a = Stage::new(76 + blade)
            .rate(rate)
            .manual_media()
            .invincible();
        if blade == 5 {
            a = a.enter(layer("weaponready5dodge").depth(2).attach());
            if i == 0 {
                a = a.enter(voice("W_WEAPON_MOVING"));
            }
        }
        seq.push(a);
    }
    seq.push(
        Stage::new(87)
            .manual_media()
            .invincible()
            // Finish F2 to F3 is 70 ms on the bag and on a miss. The
            // weapon's default 50 ms hit stop would delay only the former.
            .strike(Strike::new(60, 3).pause(0.))
            .rate(1.),
    );
    seq
}

fn create_ring(w: &World, t: &Track, out: &mut Vec<Command>) {
    let center = field(record(t.request().key), 0);
    let mut ring = Spawn::new(20051, 1)
        .path("hundredswordhit")
        .life(f64::INFINITY)
        .depth(-3)
        .on(When::Enter, Command::Local("homeX", t.from.x))
        .on(When::Enter, Command::Local("homeY", t.from.y))
        .on(When::Enter, Command::Local("direction", t.from.dir as f64));
    // The ring IMG contains just the upper-left quadrant. Its reflection
    // belongs to the 20051 instance and persists through its fade motion.
    let cx = edge(t.from.x + t.from.dir as f64 * center);
    ring.origin = Some(Pose { x: cx, ..t.from });
    ring.draw_flip = [true; 2];
    out.push(ring.into());
    out.push(Command::Local("formed", w.now()));
    let mut floor = Effect::new("hundredswordhitlayer")
        .rate(1.)
        .at(
            (cx - t.pose.x) * t.pose.dir as f64,
            t.from.y - t.pose.y,
            -t.pose.z,
        )
        .depth(-2);
    floor.group = Some(0);
    floor.hold_last = true;
    floor.draw_flip = [true; 2];
    out.push(floor.into());
    // The scene orders equal-depth effects by creation. Keep each sword's
    // stack together, drawing the far stations first regardless of pick order.
    let mut stations: Vec<_> = (0..PICKS.len()).map(|i| (i, station(t, i, 0.))).collect();
    stations.sort_by(|(_, a), (_, b)| a.y.total_cmp(&b.y));
    for (i, p) in stations {
        let high = PICKS[i].2;
        let depth = if p.y < t.from.y { -2 } else { 2 };
        let mut add = |name: &str, hold_last: bool| {
            let mut e = layer(name).depth(depth).rate(1.).at(
                (p.x - t.from.x) * t.from.dir as f64,
                p.y - t.from.y,
                if high { p.z } else { 0. },
            );
            e.face = Some(p.dir);
            e.group = Some((i + 1) as u32);
            e.hold_last = hold_last;
            out.push(e.into());
        };
        if high {
            // Slots 7 (-1), 5 and 6 (+1) float and release as one unit.
            add("swordairglow", true);
            add("swordair1", true);
            add("swordair2", true);
        } else {
            // Slots 11 (-1) and 10 play once behind the persistent pair 8/9.
            add("swordlandglow2", false);
            add("swordlandglow1", false);
            add("swordland1", true);
            add("swordland2", true);
        }
    }
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if let Signal::Contact(i) = s
        && t.strike().is_some_and(|a| a.key != "attack3")
        && !w.targets()[i].fixed
    {
        out.extend([
            Command::PullTarget(
                i,
                [
                    t.value("homeX") + 140. * t.value("direction"),
                    t.value("homeY"),
                    w.targets()[i].pose.z,
                ],
            ),
            Command::Status(i, "overpower", 1050.),
        ]);
    }
    if t.object.is_some() {
        return;
    }
    let finish = t.stage.motion == "87";
    let ring = || {
        w.objects()
            .iter()
            .find(|o| o.track.origin.cast == t.origin.cast && o.track.object == Some(20051))
            .map(|o| o.track.origin.entity)
    };
    let restore = |out: &mut Vec<Command>| {
        out.extend([
            Command::Position([t.value("homeX"), t.value("homeY"), 0.]),
            Command::Face(t.value("direction") as i32),
        ])
    };
    if s == Signal::Interrupt || finish && s == Signal::Exit {
        if let Some(id) = ring() {
            out.push(Command::RemoveEntity(id));
        }
        out.push(Command::ClearLayers(None));
        if finish && s == Signal::Exit {
            out.push(Command::Set("tempestReturnAt", w.now()));
        }
        restore(out);
        return;
    }
    if s == Signal::Update && t.value("formed") > 0. && !finish {
        for (i, &(_, _, high, _)) in PICKS.iter().enumerate().skip(t.index) {
            if high {
                out.push(Command::PlaceLayers(
                    (i + 1) as u32,
                    station(t, i, w.now() - t.value("formed")),
                ));
            }
        }
    }
    if !finish && matches!(s, Signal::Button("X" | "A")) {
        out.push(Command::Local("haste", t.value("haste") + 1.));
    }
    if t.index == 0 {
        match s {
            Signal::Enter => out.extend([
                Command::Local("homeX", t.from.x),
                Command::Local("homeY", t.from.y),
                Command::Local("direction", t.from.dir as f64),
            ]),
            Signal::Frame(9) => {
                for i in 0..8 {
                    let mut light = layer("light3").rate(1.);
                    light.group = Some(LIGHTS + i);
                    light.hold_last = true;
                    out.push(light.into());
                }
            }
            Signal::Frame(11) => {
                for i in 0..PICKS.len() {
                    for name in ["swordspread1", "swordspread2"] {
                        let mut blade = layer(name).rate(1.);
                        blade.hold_last = true;
                        blade.group = Some(i as u32 + 1);
                        out.push(blade.into());
                    }
                }
            }
            Signal::Frame(12) => {
                for i in 0..8 {
                    out.push(Command::ClearLayers(Some(LIGHTS + i)));
                }
                for name in ["flash1", "flash2", "flash3"] {
                    let mut flash =
                        layer(name)
                            .rate(1.)
                            .at(field(record(t.request().key), 0), 0., 150.);
                    flash.group = Some(BURST);
                    out.push(flash.into());
                }
            }
            Signal::Update if (9..18).contains(&t.frame) => gather(t, out),
            Signal::Frame(18) => {
                for i in 0..PICKS.len() {
                    out.push(Command::ClearLayers(Some(i as u32 + 1)));
                }
                create_ring(w, t, out);
            }
            Signal::Travel if t.elapsed >= t.frame_start(22) => {
                let start = t.frame_start(22);
                let u = ((t.elapsed - start) / (t.limit - start)).min(1.);
                let p = station(t, 0, 0.);
                out.push(Command::Position([
                    (t.from.x + (p.x - t.from.x) * u).trunc(),
                    (t.from.y + (p.y - t.from.y) * u).trunc(),
                    (110. * u).round(),
                ]));
            }
            _ => {}
        }
    } else if finish {
        match s {
            Signal::Enter => {
                restore(out);
                out.push(voice("R_SM_HUNDREDSWORD_FIN"));
            }
            Signal::Frame(2) => {
                out.push(Command::ClearLayers(None));
                if let Some(id) = ring() {
                    let mut fade = Effect::new("hundredswordhitdisappear2").attach();
                    fade.draw_flip = [true; 2];
                    out.push(Command::Object(
                        id,
                        vec![
                            Command::Close,
                            Command::ObjectMotion("hundredswordhitdisappear1".into(), 1.),
                            fade.into(),
                        ],
                    ));
                }
                for (name, depth) in [
                    ("finishslash", 1),
                    ("finishflash", 2),
                    ("finishfloor", 3),
                    ("finishcircle1", 2),
                    ("finishcircle2", 3),
                    ("finishcircle3", 4),
                    ("finishcircle4", 5),
                ] {
                    out.push(layer(name).depth(depth).attach().into());
                }
            }
            _ => {}
        }
    } else {
        let i = t.index - 1;
        let blade = PICKS[i].0;
        match s {
            Signal::Enter => {
                let p = station(t, i, w.now() - t.value("formed"));
                out.extend([
                    Command::ClearLayers(Some(t.index as u32)),
                    Command::Position([p.x, p.y, p.z]),
                    Command::Face(p.dir),
                    // The state-1 controller configures a 250 ms interval.
                    // Keep its fractional overrun across all 24 stations.
                    Command::Limit(250. / t.rate - t.value("bladeCarry")),
                    layer(&format!("weaponready{blade}normal")).attach().into(),
                ]);
            }
            Signal::Update if t.value("haste") > 0. => out.push(Command::Limit(
                (t.motion.clock.duration_ms / (1. + 0.08 * t.value("haste"))).max(44.),
            )),
            Signal::Exit => {
                out.push(Command::Local("bladeCarry", (t.elapsed - t.limit).max(0.)));
                out.push(
                    layer(&format!("weaponslash{blade}normal"))
                        .rate(1.)
                        .behind()
                        .into(),
                );
                if blade == 5 {
                    out.push(layer("weaponslash5dodge").rate(1.).depth(2).into());
                }
                sweep(t, i, w.now() - t.value("formed"), out);
                out.push(voice(if i % 2 == 0 {
                    "W_MOVING_ATK_01"
                } else {
                    "W_MOVING_ATK_02"
                }));
                if let Some(id) = ring() {
                    let cmd = if i == 0 {
                        Command::Install(
                            Strike::new(w.library().object_attack(20051, 0).unwrap_or(""), 2)
                                .pause(0.),
                        )
                    } else {
                        Command::Clear
                    };
                    out.push(Command::Object(id, vec![cmd]));
                }
            }
            _ => {}
        }
    }
}
