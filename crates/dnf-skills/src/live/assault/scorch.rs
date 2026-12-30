//! Scorched-Earth Policy has separate ground and airborne VP1 launches.
use super::*;

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    if p.request.variant != 1 {
        if w.x_axis() != 0 && w.x_axis() == w.actor().pose.dir {
            let first = &mut p.stages[0];
            first.motion = "character/gunner/animation/scorchtactics_start_move_body.ani".into();
            for (_, op) in &mut first.cues {
                if let Command::Effect(fx) = op {
                    fx.name = fx.name.replace("start_front", "start_move_front");
                }
            }
        }
        return Ok(());
    }
    if w.actor().pose.z > 0. {
        p.air = true;
        p.interrupt = w.active().is_some_and(|t| t.stage.name == "mechanicJump");
        for (i, stage) in p.stages.iter_mut().enumerate() {
            stage.motion = stage.motion.replace("talisman_body", "jumptalisman_body");
            stage.duration = Some([85., 528., 56.][i]);
            for (when, op) in &mut stage.cues {
                match op {
                    Command::Spawn(obj) => {
                        obj.offset[2] = -220.;
                        *when = When::Time(if i == 1 { 188. } else { 15. });
                    }
                    Command::Effect(fx) if fx.name.starts_with("character/") => {
                        fx.name = fx
                            .name
                            .replace("talismanfront", "jumptalismanfront")
                            .replace("talismanback", "jumptalismanback");
                        if fx.offset[1] > 0. {
                            fx.life = Some(if i == 1 { 701. } else { 431. });
                        }
                    }
                    Command::Effect(fx) => {
                        fx.offset[2] = -220.;
                        *when = When::Time(if i == 1 { 189. } else { 16. });
                    }
                    _ => {}
                }
            }
        }
        for (name, ms) in [("fall", 180.), ("land", 200.)] {
            p.stages.push(
                Stage::new(format!(
                    "character/gunner/animation/scorchtactics{name}talisman_body.ani"
                ))
                .rate(1.804)
                .ms(ms)
                .manual_media(),
            );
        }
    }
    for stage in &mut p.stages {
        stage.reduction = 0.9;
        w.library()
            .timed_motion(p.request.key, &stage.motion, 1.804, stage.duration)
            .ok_or("missingMotion")?;
    }
    Ok(())
}

pub(super) fn travel(t: &Track, out: &mut Vec<Command>) {
    let p = t.from;
    let u = (t.elapsed / t.limit).clamp(0., 1.);
    if t.stage.motion.ends_with("_start_move_body.ani") {
        // Forward travel and height share the takeoff curve.
        for op in out {
            if let Command::Position(pos) = op {
                pos[0] = p.x + f64::from(p.dir) * pos[2] * 250. / 180.;
            }
        }
    } else if t.stage.motion.ends_with("readyjumptalisman_body.ani") {
        out.push(Command::Position([
            p.x,
            p.y,
            220. - (220. - p.z) * (1. - u).powi(2),
        ]));
    } else if t.stage.motion.ends_with("falltalisman_body.ani") {
        out.push(Command::Position([p.x, p.y, p.z * (1. - u * u)]));
    }
}
