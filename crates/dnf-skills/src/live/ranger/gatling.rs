//! M-137 uses one continuous fire timer, even when changing elevation.
use super::*;

const READY: &str = "character/gunner/animation/gatlingready.ani";
const HIGH_READY: &str = "character/gunner/animation/gatlingupready.ani";
const FRONT: &str = "character/gunner/animation/gatlingshoot.ani";
const HIGH: &str = "character/gunner/animation/gatlingupshoot.ani";

fn muzzle(up: bool) -> Command {
    let name = if up {
        "character/gunner/effect/animation/gatlinggunshootup.ani"
    } else {
        "character/gunner/effect/animation/gatlinggunshootfront2.ani"
    };
    let mut fx = Effect::new(name).rate(1.).depth(1).attach();
    fx.group = Some(12);
    fx.life = Some(2000.);
    fx.into()
}

fn bullet(w: &World, t: &Track, up: bool, round: u32) -> Spawn {
    let [spread, step] = w.effect_samples::<2>();
    // The centre, high and low barrels alternate. The height and slope
    // vary within each side barrel's cone.
    let sign = match round % 3 {
        1 => 1.,
        2 => -1.,
        _ => 0.,
    };
    let dz = sign * (1. + (spread * if up { 7. } else { 5. }).floor());
    let (id, path, slot, x, z, area, velocity, life) = if up {
        (
            22202,
            "passiveobject/character/gunner/animation/subweaponbulletgatlingup.ani",
            "passiveobject/character/gunner/attackinfo/subweaponbulletgatlingup.atk",
            148.,
            155.,
            [-13., -15., -22., 80., 35., 96.],
            [566. - sign * 20., 0., 566. + sign * 20.],
            1000.,
        )
    } else {
        (
            22200,
            "passiveobject/character/gunner/animation/subweaponbulletgatlingfront.ani",
            "passiveobject/character/gunner/attackinfo/subweaponbulletgatlingfront.atk",
            175.,
            57.,
            [-25., -15., -40., 110., 35., 80.],
            [1000., 0., sign * 20.],
            if t.pose.dir < 0 {
                (t.pose.x - 350.).clamp(1., 604.)
            } else {
                604.
            },
        )
    };
    let mut hit = Strike::new(slot, "").area(area).pause(10.);
    hit.stagger = Some(0.3);
    let mut b = Spawn::new(id, "")
        .path(path)
        .at(x, 0., z + dz)
        .life(life)
        .strike(hit);
    // The first collision query already includes one movement step.
    // At point-blank range a difference of one pixel can clear a target.
    let first = if step < 0.02 {
        2.
    } else if step < 0.19 {
        3.
    } else if step < 0.81 {
        4.
    } else if step < 0.97 {
        5.
    } else {
        6.
    };
    let travel = |ms: f64| velocity.map(|speed| (speed * ms / 1000.).round());
    b.waypoints = vec![(w.dt() + 1e-7, travel(first)), (life, travel(life))];
    b
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let up = w.held("up");
    let age = w.now() - t.start;
    match (t.index, s) {
        (0 | 1, Signal::Button("X")) => {
            out.push(Command::Local("presses", t.value("presses") + 1.))
        }
        (0, Signal::Update) => {
            let name = if up { HIGH_READY } else { READY };
            if t.stage.motion != name {
                out.extend([Command::ContinueMotion(name.into()), Command::Limit(114.7)]);
            }
        }
        (1, Signal::Enter) => {
            if up {
                out.push(Command::ContinueMotion(HIGH.into()));
            }
            out.extend([Command::Limit(2000.), muzzle(up)]);
        }
        (1, Signal::Button("jump")) => out.push(Command::Next),
        (1, Signal::Update) => {
            let duration = 1000. + (t.value("presses") - 1.).clamp(0., 9.) * 1000. / 9.;
            if age >= duration {
                out.push(Command::Next);
                return;
            }
            let name = if up { HIGH } else { FRONT };
            if t.stage.motion != name {
                out.extend([
                    Command::ContinueMotion(name.into()),
                    Command::Limit(2000.),
                    Command::ClearLayers(Some(12)),
                    muzzle(up),
                ]);
            }
            if t.elapsed >= 200. {
                out.push(Command::LoopClip);
            }
            let rounds = t.value("rounds") as u32;
            // Quantize to the closest update on the continuous 66 ms clock.
            if rounds < 30 && age + 0.5 * w.dt() >= f64::from(rounds) * 66. {
                out.extend([
                    // The shot due on a change of aim leaves the old barrel.
                    bullet(w, t, t.stage.motion == HIGH, rounds).into(),
                    Command::ConsumeSamples(2),
                    Command::Local("rounds", f64::from(rounds + 1)),
                ]);
            }
        }
        (1, Signal::Exit) => {
            out.extend([
                Command::ClearLayers(Some(12)),
                Command::Local("cooldown", age * 0.3),
                Command::Local("highFinish", if t.stage.motion == HIGH { 1. } else { 0. }),
            ]);
        }
        (2, Signal::Enter) => {
            let ms = t.value("cooldown");
            if t.value("highFinish") > 0. {
                out.push(Command::ContinueMotion(HIGH.into()));
            }
            out.push(Command::Limit(ms));
            for (name, depth) in [
                (
                    "character/gunner/effect/animation/gatlinggunoverheat.ani",
                    1,
                ),
                ("character/gunner/effect/animation/gatlingoverheat.ani", 2),
            ] {
                let mut fx = Effect::new(name).depth(depth).rate(1.).attach();
                fx.life = Some(ms);
                out.push(fx.into());
            }
        }
        _ => {}
    }
}
