//! Overcharge applies to subsequent casts. Keep each spawned round's
//! element fixed even if the gunner selects another element during flight.
use super::*;

pub(super) const ELEMENT: &str = "spitfireElement";

pub(super) fn select(w: &World, t: &Track, out: &mut Vec<Command>) {
    if t.elapsed < 96. {
        return;
    }
    let element = match (w.x_axis(), w.y_axis()) {
        (-1, 0) => 1.,
        (1, 0) => 2.,
        (0, -1) => 3.,
        (0, 1) => 0.,
        _ => {
            // A short tap still waits on the last ready pose. Bound a
            // cancelled selection without committing a default direction.
            out.push(if w.now() - t.start >= t.limit {
                Command::Finish
            } else {
                Command::HoldPose
            });
            return;
        }
    };
    if w.x_axis() != 0 {
        out.push(Command::Face(w.x_axis()));
    }
    out.extend([
        Command::Set(ELEMENT, element),
        Command::Buff("overcharge", -1.),
        Command::Finish,
    ]);
}

pub(super) fn element(w: &World) -> &'static str {
    tag(w.var(ELEMENT))
}

pub(super) fn tag(value: f64) -> &'static str {
    match value as u32 {
        1 => "fire",
        2 => "ice",
        3 => "light",
        _ => "normal",
    }
}

pub(super) fn apply(w: &World, p: &mut Plan) {
    let id = p.request.key.id;
    let tag = element(w);
    if tag == "normal" || !matches!(id, 48 | 53 | 109) || (id == 53 && p.request.variant == 2) {
        return;
    }
    let buster = |path: &str| {
        let dir = match tag {
            "fire" => "02_fire",
            "ice" => "03_ice",
            _ => "04_light",
        };
        path.replace("01_normal", dir)
            .replace("_normal", &format!("_{tag}"))
    };
    for (_, op) in p.stages.iter_mut().flat_map(|stage| &mut stage.cues) {
        match op {
            Command::Spawn(shot) if shot.id == 26303 && shot.offset[1] == 0. => {
                shot.stage.motion = shot.stage.motion.replace("mushoot", &format!("{tag}shoot"));
            }
            Command::Spawn(shot) if (26304..=26306).contains(&shot.id) => {
                shot.stage.motion = shot.stage.motion.replace("_normal01", &format!("_{tag}01"));
            }
            Command::Spawn(shot) if shot.id == 26307 => {
                shot.stage.motion = buster(&shot.stage.motion)
            }
            Command::Effect(fx) if fx.name.contains("/bustershoot/00_ready/") => {
                fx.name = buster(&fx.name)
            }
            _ => {}
        }
    }
}
