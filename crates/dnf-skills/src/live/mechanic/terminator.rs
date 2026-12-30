//! The deployment marker moves while casting. All later events belong to
//! the planted machine, including the missiles and its independent end.
use super::*;

const DASH: &str =
    "passiveobject/character/gunner/animation/dimensionrunner/vp/dash/dimensionrunner_dashbody.ani";
const CHARGE: &str =
    "passiveobject/character/gunner/animation/dimensionrunner/new/dimensionrunnersuicide_body.ani";
const FLASH: &str =
    "passiveobject/character/gunner/animation/dimensionrunner/new/suisideexplosiona_body.ani";
const WALK: &str =
    "passiveobject/character/gunner/animation/dimensionrunner/vp/move/dimensionrunner_movebody.ani";

pub(in crate::live) fn place(
    w: &World,
    r: Request,
    obj: &Object,
    i: usize,
    unit: &mut Spawn,
) -> Result<Option<f64>, &'static str> {
    let v = r.variant;
    let mut base = w.actor().pose;
    // Full left/right hold throughout the half-second targeting window.
    base.x += f64::from(w.x_axis()) * 221.;
    let distance = |b: Pose| (b.x - base.x).hypot(b.y - base.y);
    let target = w
        .targets()
        .iter()
        .filter(|t| {
            t.hp > 0
                && t.mode != "immune"
                && distance(t.pose) <= 850.
                && (v == 2
                    || (t.pose.x - base.x) * f64::from(base.dir) > 0.
                        && (t.pose.y - base.y).abs() <= 90.)
        })
        .min_by(|a, b| distance(a.pose).total_cmp(&distance(b.pose)))
        .map(|t| t.pose);
    if v == 2
        && let Some(b) = target
    {
        base.dir = if b.x < base.x { -1 } else { 1 };
    }
    let face = f64::from(base.dir);
    let mut gun = base;
    if v == 2
        && let Some(b) = target
    {
        gun.x = b.x - 200. * face;
        gun.y = b.y;
    }
    unit.origin = Some(base);
    let mut at = obj.layer.at;
    match unit.id {
        26798 if v == 2 && target.is_some() => {
            unit.waypoints = vec![
                (0., [0.; 3]),
                (2080., [0.; 3]),
                (2390., [(gun.x - base.x) * face, gun.y - base.y, 0.]),
            ];
            for (_, op) in &mut unit.stage.cues {
                if let Command::Effect(e) = op
                    && e.name == DASH
                {
                    e.face = Some(if gun.x < base.x { -1 } else { 1 });
                }
            }
        }
        26798 if v == 2 => {
            // Empty room: wander until gun drop. No shotgun objects.
            unit.stage.duration = Some(16300.);
            for (when, op) in &mut unit.stage.cues {
                if let Command::Effect(e) = op {
                    if e.name == DASH {
                        e.name = WALK.to_owned();
                        e.life = Some(12920.);
                    } else if e.name.ends_with("/dimensionrunner_gundrop.ani") {
                        *when = When::Time(15000.);
                    }
                }
            }
            unit.stage.cues.retain(|(_,op)|!matches!(op,Command::Effect(e) if e.name.ends_with("/dimensionrunner_body.ani")));
            unit.waypoints = vec![
                (0., [0.; 3]),
                (2080., [0.; 3]),
                (3000., [100., -11., 0.]),
                (4100., [-4., 2., 0.]),
                (5200., [72., -6., 0.]),
                (6000., [-10., 18., 0.]),
                (10600., [110., 24., 0.]),
                (15000., [13., -4., 0.]),
            ];
        }
        26798 | 26801 => {}
        26799 => {
            let flight = obj.motion_end.ok_or("invalidRule")?;
            let [x, y, z] = unit.offset;
            let (end_x, end_y, end_z) = if v == 0 {
                let (x, y) = *[
                    (285, -15),
                    (129, -30),
                    (306, -16),
                    (245, 27),
                    (380, -40),
                    (293, 34),
                    (301, 29),
                    (251, 39),
                    (213, -22),
                    (403, -44),
                    (141, 40),
                    (328, -46),
                    (246, 45),
                    (420, -2),
                    (136, 34),
                    (273, -36),
                    (401, 38),
                    (255, 36),
                    (452, -6),
                    (230, 30),
                    (328, 39),
                ]
                .get(i.checked_sub(2).ok_or("invalidRule")?)
                .ok_or("invalidRule")?;
                (f64::from(x), f64::from(y), 0.)
            } else {
                let (x, y) = *[
                    (1, -2),
                    (-80, 2),
                    (-67, -4),
                    (8, 1),
                    (18, 4),
                    (-62, 3),
                    (58, 3),
                    (-55, -4),
                    (66, -5),
                ]
                .get(i.checked_sub(1).ok_or("invalidRule")?)
                .ok_or("invalidRule")?;
                let (x, y) = (f64::from(x), f64::from(y));
                target.map_or((500. + x * 0.25, y, 50.), |b| {
                    ((b.x - base.x) * face + x, b.y - base.y + y, 111.)
                })
            };
            let delta = [end_x - x, end_y - y, end_z - z];
            unit.waypoints = vec![
                (0., [0.; 3]),
                (flight * 0.5, [delta[0] * 0.5, delta[1] * 0.5, 90.]),
                (flight, delta),
            ];
        }
        25717 if target.is_none() => return Ok(None),
        25717 => unit.origin = Some(gun),
        26800 => {
            unit.origin = Some(gun);
            if let Some(b) = target {
                let impact = match v {
                    0 => 310.,
                    1 => 290.,
                    _ => 239.,
                };
                let end = [(b.x - gun.x) * face - 25., b.y - gun.y, 0.];
                unit.waypoints = vec![(0., [0.; 3]), (if v == 2 { impact } else { 90. }, end)];
                charge(unit, impact, v);
            } else if v == 2 {
                at = 16308.;
                unit.offset = [13., -3., 0.];
            }
        }
        _ => return Err("invalidRule"),
    }
    // rect_test gives the final world dimensions. Missile and stationary
    // explosion artwork use different scales, already included in those boxes.
    for (_, op) in &mut unit.stage.cues {
        if let Command::Install(strike) = op {
            strike.scale /= unit.stage.scale;
        }
    }
    Ok(Some(at))
}

fn charge(unit: &mut Spawn, impact: f64, v: u32) {
    let stage = &mut unit.stage;
    let explosion = std::mem::replace(
        &mut stage.motion,
        if v == 2 { DASH.into() } else { CHARGE.into() },
    );
    stage.scale = 1.;
    stage.duration = Some(impact + 1070.);
    for (when, op) in &mut stage.cues {
        if let Command::Install(s) = op {
            s.open += impact;
            s.close += impact;
            *when = When::Time(s.open);
        }
    }
    let hide = if v == 2 { impact } else { impact - 155. };
    stage.cues.push((When::Time(hide), Command::Hide));
    if v != 2 {
        let mut flash = Effect::new(FLASH).attach();
        flash.life = Some(155.);
        stage.cues.push((When::Time(hide), Command::Effect(flash)));
    }
    let mut blast = Effect::new(explosion).scale(1.69).attach();
    blast.life = Some(1070.);
    stage
        .cues
        .push((When::Time(impact), Command::Effect(blast)));
}
