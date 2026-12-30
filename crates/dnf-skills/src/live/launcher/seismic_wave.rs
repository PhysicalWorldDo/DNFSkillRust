//! Each shockwave starts on the device's clock. Stopping a wave
//! on impact does not delay its siblings.
use super::*;
const DIR: &str = "passiveobject/character/gunner/animation/seismicwave";
pub(super) fn prepare(plan: &mut Plan) -> Result<(), &'static str> {
    let [_, fire] = plan.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    let vp = plan.request.variant == 2;
    let id = if vp { 109129287 } else { 25677 };
    let Some(device) = fire.cues.iter_mut().find_map(|(_, op)| match op {
        Command::Spawn(b) if b.id == id => Some(b),
        _ => None,
    }) else {
        return Err("invalidRule");
    };
    for n in 0..6 {
        let (at, obj, name, life, area) = if vp {
            (
                895. + 196. * n as f64,
                109129288,
                "vp/seismicwavecpattackbottom_00",
                465.,
                [-300., -50., -50., 600., 100., 100.],
            )
        } else {
            (
                1644. + 225. * n as f64,
                25678,
                "loop/loop_seismicwaveground",
                840.,
                [-258.75, -62.5, -62.5, 522.5, 125., 125.],
            )
        };
        let wave = Spawn::new(obj, "")
            .at(0., -1., 0.)
            .path(format!("{DIR}/{name}.ani"))
            .life(life)
            .strike(
                Strike::new(
                    "passiveobject/character/gunner/attackinfo/seismicwaveloop.atk",
                    "",
                )
                .area(area)
                .pause(50.),
            );
        device.stage.cues.push((When::Time(at), wave.into()));
        if !vp {
            for (name, depth) in [("front_frontdust02", 1), ("back_focust01", -1)] {
                let fx = Effect::new(format!("{DIR}/center/{name}.ani"))
                    .depth(depth)
                    .rate(1.);
                device.stage.cues.push((When::Time(at - 4.), fx.into()));
            }
        } else if n == 0 {
            let fx =
                Effect::new(format!("{DIR}/vp/seismicwavecpattackbottomcrack_00.ani")).rate(1.);
            device.stage.cues.push((When::Time(at), fx.into()));
        }
    }
    Ok(())
}
