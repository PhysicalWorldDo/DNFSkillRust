use crate::profile::*;
use dnf_sim::{
    rule::*,
    world::{Track, World},
};

fn gore_cross(w: &World, r: Request, id: u32, key: &str) -> Spawn {
    let wave = Spawn::new(id, key);
    match (r.key.branch, w.actor().weapon.as_str(), id) {
        // Both frame-zero attacks become eligible on the first substep
        // after registration. Keep the prior schedule for other routes.
        (1, "light", 20028) | (3, "heavy", 109057296) => wave,
        _ => wave.next_update(),
    }
}

pub(crate) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    let k = r.key;
    let s = record(k);
    let v = r.variant;
    let data = |i| field(s, i);
    let value = |i| row(s, r.level, i);
    let slide = |i| Travel::Slide {
        speed: data(i),
        duration: -1000. * data(i) / data(i + 1),
    };
    let blade = k.branch == 5 && learned(w, 281) > 0;
    let weapon = w.actor().weapon.as_str();
    Ok(match k.id {
        5 | 11 | 25 | 77 => return super::slashes::slashes(w, r),
        16 | 17 => return super::air::plan(w, r),
        1 => {
            let mut stage = Stage::new(0)
                .rate(1.)
                .armor()
                .on(When::Block, Command::Voice("SWD_GUARDED".into()))
                .exit(Command::Voice("SWD_GUARD_END".into()));
            stage.guard = value(0) / 1000.;
            if v > 0 {
                stage = stage.at(95., Command::Incoming(500));
            }
            if weapon == "short" && learned(w, 12) >= 5 || weapon == "heavy" && learned(w, 14) >= 5
            {
                let tag = if weapon == "short" {
                    "guard_s"
                } else {
                    "guard_h"
                };
                stage = stage.on(When::Block, Spawn::new(20039, tag).x(45.).speed(250.));
            }
            vec![stage]
        }
        8 if blade => (0..3)
            .flat_map(|n| {
                let mut strike = Strike::new(158 + n, n + 4);
                strike.trail = data(4);
                let mut end = Stage::new(240 + n * 2)
                    .strike(strike)
                    .travel(Travel::ToFrame {
                        dx: data(4),
                        frame: 2,
                    });
                if v == 0 {
                    end = end.repeat();
                }
                [Stage::new(239 + n * 2).steer(), end]
            })
            .collect(),
        8 => {
            let extended = k.branch == 1
                && matches!(weapon, "light" | "katana")
                && super::super::weaponmaster::mastery(w) >= 5;
            let seq: &[i32] = if extended {
                &[0, 1, 2, 3, 0, 1, 4]
            } else {
                &[0, 1, 2, 3, 4]
            };
            seq.iter()
                .enumerate()
                .map(|(i, n)| {
                    let key = if i == 6 {
                        3
                    } else if i == seq.len() - if extended { 2 } else { 1 } {
                        2
                    } else {
                        1
                    };
                    let mut stage = Stage::new(3 + n)
                        .hit(if i == 6 { 7 } else { 2 + n }, key)
                        .steer()
                        .travel(slide(0));
                    // Asura's first moving box overlaps the rear bag by
                    // only two units at cel 1. A 5 ms step can skip it.
                    if k.branch == 4 && i == 0 {
                        stage.contact_interval = 2.;
                    }
                    if v == 0 { stage.repeat() } else { stage }
                })
                .collect()
        }
        31 | 58 => return super::grab::plan(w, r),
        65 => return super::landing::plan(w, r),
        20 => {
            let mut wave = Stage::new(10).ms(data(0)).travel(slide(1));
            wave.first_delay = Some(0.);
            let id = if learned(w, 230) > 0 { 38008 } else { 20001 };
            vec![
                wave.on(
                    When::Marker("Create Wave"),
                    Spawn::new(id, "attack")
                        .scale(value(1) / 100.)
                        .map_hit(|h| h.pause(10.)),
                ),
            ]
        }
        46 => {
            let motion = if w.has("keiga") {
                "432"
            } else if blade {
                "254"
            } else {
                "attack3"
            };
            let mut upper = Stage::new(motion)
                .hit(if blade { 126 } else { 10 }, 1)
                .armor();
            // The 7142 lightsabre uses the skill's 100 / -250 slide,
            // including the pause on contact. Keep other weapon presets.
            upper = if k.branch == 1 && weapon != "light" {
                upper.dx(34.)
            } else {
                upper.travel(slide(0))
            };
            if w.has("brand") {
                upper = upper.frame(
                    3,
                    Spawn::new(
                        if learned(w, 230) > 0 { 38016 } else { 21069 },
                        "basicattack6",
                    )
                    .motion(2)
                    .speed(250.),
                );
            }
            if weapon == "short" && learned(w, 12) >= 3 {
                if v == 0 {
                    upper = upper.repeat();
                }
                vec![upper, Stage::new(17).hit(18, 2).armor()]
            } else {
                vec![upper]
            }
        }
        64 if k.branch == 1 && weapon == "light" => {
            // The slash advances through body hit stop. It disappears when
            // the travelling cross takes over, even on an empty-field cast.
            let mut slash = Effect::new("slash_02");
            slash.group = Some(64);
            let mut wave = gore_cross(w, r, 20028, "finish")
                .at(85., 0., 82.)
                .scale(data(1) / 100.)
                // Child 10001 is already on frame zero before the first
                // passive update. Collision still waits for that update.
                .draw_first()
                .cue_on_spawn()
                .map_hit(|s| s.pause(60.));
            wave.stage.substep_while_idle = true;
            vec![
                Stage::new(291).hit(22, "attack").enter(slash),
                Stage::new(292)
                    .hit(23, "attack")
                    .on(When::Marker("create cross"), Command::ClearLayers(Some(64)))
                    .on(When::Marker("create cross"), wave),
            ]
        }
        64 if k.branch == 3 && learned(w, 340) > 0 => vec![Stage::new(294)],
        64 => vec![
            Stage::new(291)
                .hit(22, "attack")
                .enter(Effect::new("slash_02")),
            Stage::new(292).hit(23, "attack").on(
                When::Marker("create cross"),
                gore_cross(
                    w,
                    r,
                    20028,
                    if learned(w, 63) > 0 {
                        "finish_bs"
                    } else {
                        "finish"
                    },
                )
                .at(85., 0., 82.)
                .scale(data(1) / 100.)
                .map_hit(|s| s.pause(60.)),
            ),
        ],
        169 => vec![super::air::backstep()],
        175 if k.branch == 1 => vec![
            Stage::new("buff")
                .rate(1.52)
                .enter(Effect::new("selfbuff_start"))
                .exit(Command::Buff("leap", value(0))),
        ],
        175 => vec![
            Stage::new("buff")
                .enter(Effect::new("selfbuff_start"))
                .enter(Command::Buff("leap", value(0))),
        ],
        190 => {
            let mut a = vec![];
            if v != 0 {
                a.push(Stage::new("down").ms(380.));
            } else if !w.active().is_some_and(|t| t.stage.name == "倒地") {
                return Err("先按 Q 模拟倒地");
            }
            a.push(
                Stage::new("sit")
                    .invincible()
                    .ms(value(0))
                    .exit(Command::Buff("rebound", value(1))),
            );
            a
        }
        _ => return Err("unimplemented"),
    })
}
pub(crate) fn event(w: &World, t: &Track, signal: Signal<'_>, commands: &mut Vec<Command>) {
    if matches!(t.skill(), 31 | 58) {
        super::grab::event(w, t, signal, commands);
    }
    if t.skill() == 65 {
        super::landing::event(w, t, signal, commands);
    }
    if t.object.is_some() {
        if t.object == Some(20028)
            && t.request().key == dnf_core::SkillKey::new(0, 1, 64)
            && w.actor().weapon == "light"
            && signal == Signal::Update
        {
            // 7142: x=698 -> 754 or 528 -> 472. The first update counts
            // towards travel, and the object's own hit stop freezes both
            // travel and scale. The last scale before End Scale Up persists.
            let u = (t.active_ms / 280.).min(1.);
            let dx = (56. * (1. - (1. - u).powi(2))).floor();
            commands.push(Command::Move([dx, 0., 0.]));
            if t.active_ms < t.frame_start(1) {
                commands.push(Command::Scale(t.stage.scale * (1. + 0.30 * u)));
            }
        }
        return;
    }
    if matches!(t.skill(), 0 | 16 | 17 | 49 | 169) {
        super::air::event(w, t, signal, commands);
    }
    match (t.skill(), signal) {
        (64, Signal::Frame(f)) if t.stage.motion == "294" => {
            if let Some(m) = t
                .motion
                .markers
                .iter()
                .find(|m| m.frame == f && m.tag == "start" && m.values.len() >= 3)
            {
                let d = &m.values;
                commands.push(
                    gore_cross(w, t.request(), 109057296, "finish_bs_n")
                        .at(d[0], d[1], d[2])
                        .scale(field(record(t.request().key), 1) / 100. + 0.1)
                        .map_hit(|s| s.pause(40.))
                        .into(),
                );
            }
        }
        // Guard.skl static[0] is the minimum stance time from entry. A held
        // shortcut keeps Guard active after this point, including in the demo.
        (1, Signal::Update) if !w.held("A") && t.elapsed >= field(record(t.request().key), 0) => {
            commands.push(Command::Finish)
        }
        (190, Signal::Update)
            if t.stage.motion == "sit"
                && !w.held("A")
                && t.elapsed >= field(record(t.request().key), 0) =>
        {
            commands.push(Command::Finish)
        }
        _ => {}
    }
}
