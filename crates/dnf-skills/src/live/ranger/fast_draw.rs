//! Fast Draw. Each hand has a close strike followed by six shots.
//! VP2 installs one six-pulse field per hand at the current shot rate.
use super::*;
const BULLET: &str = "passiveobject/character/gunner/animation/fastdraw/fastdraw_bullet_normal.ani";
const FIELD: &str = "passiveobject/character/gunner/animation/fastdraw/rangeattack.ani";

fn shoot(w: &World, t: &Track, out: &mut Vec<Command>) {
    let (x, z) = if t.index / 7 % 2 == 0 {
        (64., 115.)
    } else {
        (110., 108.)
    };
    if t.variant() == 2 {
        if t.index % 7 == 1 {
            let field = Spawn::new(109128975, "")
                .path(FIELD)
                .at(x, 0., z)
                .rate(t.rate)
                .life(600. / t.rate)
                .strike(
                    Strike::new(-1, "")
                        .area([-38., -50., -97., 313., 100., 200.])
                        .pulses(6, 100. / t.rate)
                        .pause(0.),
                );
            out.push(field.into());
        }
        return;
    }
    let mut bullet = Spawn::new(22021, "").path(BULLET).at(x, 0., z).strike(
        Strike::new(
            "passiveobject/character/gunner/attackinfo/fastdrawbullet.atk",
            "",
        )
        .area([-12., -16., -36., 25., 32., 40.])
        .pause(0.),
    );
    let [yaw, pitch] = w.effect_samples::<2>();
    bullet.velocity = [1390., (yaw - 0.5) * 56., (pitch - 0.5) * 290.];
    let distance = if t.pose.dir > 0 {
        1393. - t.pose.x - x
    } else {
        t.pose.x - x - 175.
    };
    out.extend([
        bullet.life((distance / 1.39).clamp(1., 326.)).into(),
        Command::ConsumeSamples(2),
    ]);
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let shot = t.index % 7 != 0;
    match s {
        Signal::Button("X") => {
            // The opening hand still uses its normal rate. Changes on a
            // shot take effect when the following motion begins.
            let fast = t.variant() != 1 && t.index > 0;
            out.push(Command::Local("fastDraw", if fast { 1. } else { 0. }));
        }
        Signal::Button("Z" | "linked") => out.push(Command::Local("fastDraw", t.value("fastDraw"))),
        _ if t.variant() == 1 => {}
        Signal::Enter if t.value("fastDraw") > 0. => {
            out.extend([
                Command::Retime(0, 1.9596),
                Command::Limit(if shot { 41. } else { 53. }),
            ]);
        }
        // The registration follows the motion change. Sample the rate
        // after Enter, so an existing field keeps its independent clock.
        Signal::Update if shot && t.value("fastDrawShot") != t.index as f64 => {
            shoot(w, t, out);
            out.push(Command::Local("fastDrawShot", t.index as f64));
        }
        _ => {}
    }
}
