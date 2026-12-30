//! The Gate. Direction is a choice made after entering the casting pose.
//! The selection-free VP2 has its own forward-facing area in the catalog.
use super::*;

const DIR: &str = "passiveobject/character/mage/animation/thegate";
const ATK: &str = "passiveobject/character/mage/attackinfo/thegate";

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    if !w.targets().iter().any(|t| t.hp > 0 && t.mode != "immune") {
        return Err("noTarget");
    }
    let [cast] = p.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    cast.name = "elementalGate".into();
    Ok(())
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match s {
        Signal::Update if t.value("gateChoice") == 0. => {
            // Holding a direction from the initial key press is not a
            // selection. Wait for a new direction, even after a long pause.
            let choice = match (w.x_axis(), w.y_axis()) {
                (-1, 0) => 1.,
                (0, -1) => 2.,
                (1, 0) => 3.,
                (0, 1) => 4.,
                _ => 0.,
            };
            if t.frame < 5 || choice == 0. {
                out.push(Command::Local("gateHeld", choice));
            }
            if t.frame >= 5 {
                if choice != 0. && choice != t.value("gateHeld") {
                    out.extend([Command::Local("gateChoice", choice), Command::Seek(6)]);
                } else {
                    out.push(Command::HoldPose);
                }
            }
        }
        Signal::Frame(14) if t.value("gateChoice") > 0. => {
            let element = t.value("gateChoice") as usize - 1;
            for (i, target) in w.targets().iter().enumerate() {
                if target.hp <= 0 || target.mode == "immune" {
                    continue;
                }
                let gate = if t.variant() == 1 {
                    crystal(i, element)
                } else {
                    stream(i, element)
                };
                out.push(gate.into());
            }
        }
        _ => {}
    }
}

fn stream(target: usize, element: usize) -> Spawn {
    let e = ["fire", "ice", "dark", "light"][element];
    let mut body = Effect::new(format!("{DIR}/{e}/loop/{e}_magic.ani"));
    body.follow = true;
    body.life = Some(1860.);
    let mut gate = Spawn::new(26100, "")
        .target(target)
        .path(format!("{DIR}/{e}/start/{e}_magic.ani"))
        .life(2825.)
        .on(When::Time(965.), Command::Hide)
        .on(When::Time(965.), Command::Effect(body));
    for n in 0..10 {
        let mut hit = Strike::new(format!("{ATK}.atk"), "").pause(0.);
        hit.direct = Some(target);
        gate = gate.on(When::Time(466. + 155. * n as f64), Command::Install(hit));
    }
    gate
}

fn crystal(target: usize, element: usize) -> Spawn {
    let (color, kind, debuff, ms) = [
        ("red", "fire", "burn", 5000.),
        ("blue", "water", "slow", 3000.),
        ("purple", "dark", "blind", 3000.),
        ("yellow", "light", "shock", 5000.),
    ][element];
    let dir = format!("{DIR}/talisman/magiccircle{color}");
    let mut line = Effect::new(format!("{dir}/magiccircle{color}_line_00.ani")).rate(1.);
    line.life = Some(1000.);
    line.follow = true;
    let suffix = if color == "purple" { "05" } else { "04" };
    let mut hit = Strike::new(format!("{ATK}explosion{kind}.atk"), "").pause(0.);
    // These are status lifetimes, not additional direct hits. The bag
    // trace does not supply a damage formula for periodic effects.
    hit.on_hit.extend([
        Command::Status(target, "overpower", 3000.),
        Command::Status(target, debuff, ms),
    ]);
    let impact = Spawn::new(109064042, "")
        .path(format!("{dir}/explosion{color}_{suffix}.ani"))
        .life(972.)
        .strike(hit)
        .lock(target);
    Spawn::new(109064041, "")
        .path(format!("{dir}/magiccircle{color}_01.ani"))
        .rate(1.5)
        .life(998.)
        .target(target)
        .at(0., 0., 342.)
        .on(When::Enter, Command::Effect(line))
        .on(When::Time(738.), impact)
}
