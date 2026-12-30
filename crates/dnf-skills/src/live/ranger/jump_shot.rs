//! Aerial Fire: wind-up in mid-air, one downward shot and recoil.
use super::*;
const JUMP: &str = "character/gunner/animation/jump.ani";
const READY: &str = "character/gunner/animation/jumpattackready.ani";
pub(super) fn jump(mut r: Request) -> InputAction {
    r.key.id = 0;
    r.level = 0;
    r.variant = 0;
    let mut shot = Spawn::new(22003, "")
        .path("passiveobject/character/gunner/animation/bulletpistol.ani")
        .at(62., 4., 79.)
        .life(232.)
        .strike(
            Strike::new(
                "passiveobject/character/gunner/attackinfo/jumpbulletrevolver.atk",
                "",
            )
            .area([-12., -16., -36., 25., 32., 40.])
            .pause(0.)
            .then(Command::Finish),
        );
    shot.velocity = [625., 0., -640.];
    let mut land = Stage::new(JUMP);
    land.start_frame = 13;
    let mut p = Plan::new(
        r,
        "rangerAir",
        1.,
        vec![
            Stage::new(JUMP),
            Stage::new("character/gunner/animation/jumpattack.ani").rate(1.789),
            Stage::new(READY).ms(45.),
            Stage::new("character/gunner/animation/jumpattackright.ani")
                .ms(100.)
                .enter(shot),
            Stage::new(READY),
            land,
        ],
    );
    p.free = true;
    p.weapon_pause = 0.;
    InputAction::Play(p)
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match (t.index, s) {
        (0, Signal::Button("X")) if t.pose.z > 0. => out.push(Command::Next),
        (0, Signal::Travel) if t.elapsed >= 100. => {
            let ms = w.now() - t.start - 100.;
            let z = ms * (0.67 - 0.00059 * ms);
            out.push(Command::Position([t.pose.x, t.pose.y, z.max(0.)]));
            if ms >= 568. && t.frame < 7 {
                out.push(Command::Seek(7));
            }
            if z <= 0. && ms > 0. {
                out.push(Command::Goto(5));
            }
        }
        (3, Signal::Enter) => {
            out.extend([
                Command::Local("recoilAt", w.now()),
                Command::Local("airX", t.pose.x),
                Command::Local("airZ", t.pose.z),
            ]);
        }
        (3 | 4, Signal::Travel) => {
            let ms = w.now() - t.value("recoilAt");
            let z = t.value("airZ") + ms * (0.078 - 0.00059 * ms);
            let x = t.value("airX") - f64::from(t.pose.dir) * 0.08 * ms;
            out.push(Command::Position([x, t.pose.y, z.max(0.)]));
            if z <= 0. {
                out.push(Command::Goto(5));
            }
        }
        _ => {}
    }
}
