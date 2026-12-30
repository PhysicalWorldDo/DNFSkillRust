//! Jack-O'-Lantern. The launch, flight and explosion belong to one object.
use super::*;
use dnf_sim::rule::InputAction;
const JUMP: &str = "character/mage/animation/jump.ani";
const DIR: &str = "passiveobject/character/mage/animation/basicelement/jackolantern";

pub(crate) fn jump(mut r: Request) -> InputAction {
    r.key.id = 0;
    r.level = 0;
    r.variant = 0;
    let mut plan = Plan::new(r, "mageJump", 1., vec![Stage::new(JUMP).named("mageJump")]);
    plan.free = true;
    InputAction::Play(plan)
}

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let air = w.actor().pose.z > 0.;
    let [_, shot] = p.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    let unit = shot
        .cues
        .iter_mut()
        .find_map(|(_, op)| match op {
            Command::Spawn(u) if u.id == 26220 => Some(u),
            _ => None,
        })
        .ok_or("invalidRule")?;
    unit.waypoints.clear();
    unit.velocity = [0.; 3];
    unit.stage.duration = Some(3300.);
    unit.stage.cues.retain_mut(|(_, op)| match op {
        Command::Hide => false,
        Command::Effect(fx) if fx.name.ends_with("/jol_explosion_boom.ani") => false,
        Command::Effect(fx) => {
            fx.scale = 1.;
            true
        }
        Command::Install(hit) => {
            if !hit.slot.ends_with("/lanternfireattack.atk") {
                return false;
            }
            hit.contact_only = true;
            hit.close = f64::INFINITY;
            true
        }
        _ => true,
    });
    if air {
        p.air = true;
        p.interrupt = w.active().is_some_and(|t| t.stage.name == "mageJump");
        shot.name = "lanternRecoil".into();
        unit.offset = [68., 2., 20.];
        unit.stage.scale = 1.;
        unit.stage
            .cues
            .push((When::Enter, Command::Local("downward", 1.)));
        let mut fall = Stage::new(JUMP).named("lanternFall").rate(1.);
        fall.start_frame = 13;
        p.stages.push(fall);
    }
    Ok(())
}

pub(super) fn event(w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    if t.object == Some(26220) && signal == Signal::Update {
        flight(w, t, out);
        return;
    }
    if t.origin.entity != 0 || signal != Signal::Travel {
        return;
    }
    let p = t.from;
    let age = w.now() - t.start;
    match t.stage.name.as_str() {
        "mageJump" => {
            let u = (age - 80.).max(0.);
            // The Battle Mage's jump after Practical Phase Shift peaks
            // at 120 and touches down 830 ms after takeoff.
            let z = if t.request().key.branch == 3 {
                480. * (u / 830.) * (1. - u / 830.)
            } else {
                u * (0.45 - 0.00043 * u)
            };
            if u > 0. && t.frame < 7 {
                out.push(Command::Seek(7));
            }
            if u > 0. && z <= 0. && t.frame < 14 {
                out.push(Command::Seek(14));
            }
            out.push(Command::Position([p.x, p.y, z.max(0.)]));
        }
        "lanternRecoil" => {
            let u = (t.elapsed - 8.).clamp(0., 202.);
            out.push(Command::Position([
                p.x - 0.6 * u * f64::from(p.dir),
                p.y,
                p.z + u * (0.12 - 0.00038 * u),
            ]));
        }
        "lanternFall" => {
            let z = p.z - age * (0.052 + 0.00038 * age);
            if z <= 0. && t.frame < 14 {
                out.push(Command::Seek(14));
            }
            out.push(Command::Position([p.x, p.y, z.max(0.)]));
        }
        _ => {}
    }
}

fn flight(w: &World, t: &Track, out: &mut Vec<Command>) {
    let p = t.from;
    if t.value("exploded") != 0. {
        out.push(Command::Position([t.value("jackX"), p.y, t.value("jackZ")]));
        return;
    }
    let air = t.value("downward") != 0.;
    let (vx, vz) = if air { (0.328, 0.229) } else { (0.4, 0.) };
    let ms = w.now() - t.start;
    let x = p.x + vx * ms * f64::from(p.dir);
    let z = p.z - vz * ms;
    let pos = [x.clamp(175., 1392.), p.y, z.max(-1.)];
    out.push(Command::Position(pos));
    if t.count == 0 && (175.0..1392.).contains(&x) && z > -1. {
        if ms >= 160. && t.value("flying") == 0. {
            out.extend([
                Command::Local("flying", 1.),
                Command::ObjectMotion(format!("{DIR}/jol_move_jack.ani"), 1.),
                Command::Limit(3000.),
            ]);
        }
        return;
    }
    // Contact only arms the explosion. It must not consume the target's
    // opportunity to be hit by the following area attack.
    let hit = Strike::new(
        "passiveobject/character/mage/attackinfo/lanternfireexplosion.atk",
        "",
    )
    .area([-60., -34., -60., 120., 68., 120.])
    .pause(100.)
    .window(3., 203.);
    out.extend([
        Command::Local("exploded", 1.),
        Command::Local("jackX", pos[0]),
        Command::Local("jackZ", pos[2]),
        Command::ObjectMotion(format!("{DIR}/jol_explosion_boom.ani"), 1.),
        Command::Limit(920.),
        Command::Install(hit),
    ]);
}
