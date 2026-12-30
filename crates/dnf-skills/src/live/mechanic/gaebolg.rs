//! The portal belongs to 22228 and outlives the control lock and strike.
use super::*;

const GATE: &str = "passiveobject/character/gunner/animation/gaebolgpunchgate.ani";
const LIGHT: &str = "passiveobject/character/gunner/animation/gaebolgpunchgatedodge.ani";
const SHOT: &str = "passiveobject/character/gunner/animation/gaebolgpunchshoot.ani";

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let unit = p
        .stages
        .iter_mut()
        .flat_map(|s| s.cues.iter_mut())
        .find_map(|(_, op)| match op {
            Command::Spawn(unit) if unit.id == 22228 => Some(unit),
            _ => None,
        })
        .ok_or("invalidRule")?;
    let actor = w.actor().pose;
    let close = match w.targets().iter().find(|b| b.hp > 0 && b.mode != "immune") {
        None => 3005.,
        Some(b) if (b.pose.x - actor.x) * f64::from(actor.dir) < 0. => 3108.,
        _ => 3058.,
    };
    unit.stage.duration = Some(close + 800.);
    let mut layer = |path: &str, depth: i32, start: f64, frame: usize, life: f64| {
        let mut e = Effect::new(path).rate(1.).depth(depth).attach();
        e.life = Some(life);
        e.sync_frame = Some((frame, 0.));
        let when = if start == 0. {
            When::Enter
        } else {
            When::Time(start)
        };
        unit.stage.cues.push((when, Command::Effect(e)));
    };
    // Frame 7 of the gate is an indefinite hold. The separate additive
    // layer loops 6..=8, then skips its own hold and closes first.
    layer(GATE, -2, 0., 0, close + 560.);
    layer(LIGHT, -1, 0., 0, 940.);
    let mut start = 940.;
    while start < close {
        layer(LIGHT, -1, start, 6, (close - start).min(240.));
        start += 240.;
    }
    layer(SHOT, 1, 1500., 0, 500.);
    layer(LIGHT, -1, close, 10, 560.);
    layer(GATE, -2, close + 560., 8, 240.);
    Ok(())
}
