use crate::{common::group::select, profile::*};
use dnf_sim::{rule::*, world::World};

pub(super) fn slashes(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    let k = r.key;
    let v = r.variant;
    let m = record(k);
    let wm = k.branch == 1;
    let group = select(w, m, v);
    let has = |name: &str| group.is_some_and(|g| g["weights"].get(name).is_some());
    let d = |i| field(m, i);
    match k.id {
        5 if learned(w, 281) > 0 => Ok(vec![Stage::new(224).hit(143, "attack")]),
        5 if has("awakeattack") => Ok(vec![
            Stage::new(297)
                .hit(186, "awakeattack")
                // 7142 draws a second smoke alongside the ANI's frame-zero
                // layer. Both inherit the slash rate and play through hit stop.
                .frame(
                    0,
                    Effect::new("bladepantomsmoke_bladepantomsmoke").at(0., 1., 0.),
                )
                .on(
                    When::Marker("createPhatomObject"),
                    Spawn::new(109054641, "awakedrive")
                        .at(0., 1., 1.)
                        .rate(1240. / 680.)
                        .speed(300. / 0.68)
                        .map_hit(|h| h.pause(30.)),
                ),
        ]),
        5 => {
            let mut stages = Vec::new();
            if has("drivek") {
                stages.push(Stage::new(18).hold(0.55, 550.));
            }
            let mut slash = Stage::new(1).hit(0, "attack");
            // Weapon Master and Asura share rear arc -10003 on motion 1.
            // Restarting it on its first visible frame draws a second arc.
            if !matches!(k.branch, 1 | 4) {
                slash = slash.frame(3, Effect::new("hardattacksoulbringer_00"));
            }
            stages.push(slash);
            Ok(stages)
        }
        11 => {
            if v == 0 && !w.active().is_some_and(|t| t.stage.motion == "dashAttack") {
                return Err("dashOnly");
            }
            let mut stages = Vec::new();
            if v != 0 {
                stages.push(Stage::new("dashAttack").hit("dashInfo", 1).dx(80.));
            }
            let mut thrust = Stage::new(12).hit(13, 1).dx(45.);
            if wm && w.actor().weapon == "light" && learned(w, 4) >= 3 {
                thrust = thrust.frame(
                    2,
                    Spawn::new(20020, 2)
                        .path("dashattackmultihitsub")
                        .speed(520.),
                );
            }
            stages.push(thrust);
            Ok(stages)
        }
        25 if k.branch == 2 => Err("鬼泣的卡赞为常驻增益，请用 X 试招"),
        25 => {
            let speed = if wm { 1.055 } else { rate(w, k) };
            let when = if wm {
                // 7142 at 105.5%: twelve submissions across both facings,
                // empty, follow-up and recast span 268.4–271.7 ms. The
                // adjusted cast time (284 ms) is a different event.
                When::Time(270.)
            } else if k.branch == 4 {
                When::Frame(3)
            } else {
                When::Time(m.manifest["castTime"][0].as_f64().unwrap_or(0.) / speed)
            };
            let mut circle = Spawn::new(20011, "")
                .path("newsummoncirclekhazanstart_00")
                .x(d(0))
                .scale(d(1) / 350.)
                .life(d(3));
            circle.depth = -3;
            let mut stage = Stage::new(424).rate(speed);
            if wm {
                circle = circle.on(When::Exit, Command::ClearLayers(Some(k.id)));
            } else {
                stage = stage.on(when, Command::RemoveObjects(20011));
            }
            stage = stage
                .on(when, circle)
                .on(when, Command::Buff("khazan", d(3)));
            for suffix in ["afront", "b", "aback"] {
                let mut e = Effect::new(format!("newsummonghostkhazanbodyeffect{suffix}_00"))
                    .rate(1.)
                    .at(d(0), 0., 0.);
                if wm {
                    e.hold_last = true;
                    e.group = Some(k.id);
                }
                stage = stage.on(when, if suffix == "aback" { e.behind() } else { e });
            }
            if wm {
                // The prior circle retires after the replacement and all
                // three new draws register, in the same update.
                stage = stage.on(when, Command::Trigger("khazan_replace"));
            }
            Ok(vec![stage])
        }
        77 => {
            let neo = has("awakeattack1");
            let col = if neo { 5 } else { 0 };
            let slide = Travel::Slide {
                speed: d(col),
                duration: -1000. * d(col) / d(col + 1),
            };
            let seq: &[u32] = if neo {
                &[295, 296]
            } else if has("attack3") {
                &[62, 63, 66]
            } else {
                &[62, 63]
            };
            let mut stages = vec![];
            for (i, n) in seq.iter().enumerate() {
                let key = format!("{}attack{}", if neo { "awake" } else { "" }, i + 1);
                let mut stage = Stage::new(n).hit(if neo { 184 + i } else { 52 + i }, key);
                if i == 0 {
                    stage = stage.travel(slide);
                }
                if wm {
                    stage = stage.rate(1.055);
                    if i == 1 {
                        stage = stage.dx(20.);
                    }
                }
                if neo {
                    stage.scale = d(4) / 100.;
                    if k.job == 0 && k.branch == 2 && i == 1 {
                        // 7142 draws a second rear/front pair alongside the ANI pair.
                        // Both inherit the slash rate and outlive the actor motion.
                        for (name, depth) in [("secondslash_00", -1), ("secondslash_01", 1)] {
                            let moon = Effect::new(name)
                                .at(0., f64::from(depth), 0.)
                                .depth(depth)
                                .scale(stage.scale);
                            stage = stage.frame(0, moon);
                        }
                    }
                    stage = stage.on(
                        When::Marker("createExpDummyObject"),
                        Spawn::new(109054640, "awakeattack3")
                            .at(0., -1., 0.)
                            .scale(d(4) / 100.)
                            .rate(rate(w, k)),
                    );
                } else if v == 0 && !r.linked {
                    stage = stage.repeat();
                }
                stages.push(stage);
            }
            Ok(stages)
        }
        _ => Err("unimplemented"),
    }
}
