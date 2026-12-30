//! AT Priest Jump.ani has two wait poses. The actor's flight clock must
//! continue across the transition to JumpAttack and skip both wait poses.
use super::{Command, InputAction, Plan, Signal, Stage, Track, World, passive, request};

pub(super) const JUMP: &str = "infighterJump";
pub(super) const ATTACK: &str = "infighterJumpAttack";
const LAUNCH: &str = "infighterTakeoff";
pub(super) const FALL: &str = "infighterFall";
const LAND: usize = 6;
const DOWN: usize = 4;
// K01-41332-jump: fit the player nameplate relative to the backdrop
// after the takeoff cel. K02-40088-jumpnear confirms the same apex.
const HEIGHT: f64 = 148.;
const FLIGHT: f64 = 888.;
const APEX: f64 = FLIGHT / 2.;

pub(super) fn jump(w: &World) -> InputAction {
    let Some(motion) = w.library().motion(w.selection().key, "jump", 1.) else {
        return InputAction::Refuse("missingMotion");
    };
    let mut r = request(w, 0);
    r.level = 0;
    let launch = w.now() + motion.frame_start(1);
    let stage = Stage::new("jump")
        .frame(1, Command::Voice("R_INFIGHTER_F_VO_JUMP".into()))
        .enter(Command::Local(LAUNCH, launch));
    let mut plan = Plan::new(r, JUMP, 1., vec![stage]);
    plan.free = true;
    InputAction::Play(plan)
}

pub(super) fn attack(w: &World, t: &Track) -> InputAction {
    let stage = Stage::new("jumpAttack")
        .named(ATTACK)
        .hit("jumpAttackInfo", "jump_attack")
        .enter(Command::Local(LAUNCH, t.value(LAUNCH)));
    let mut fall = Stage::new("jump").named(FALL).rate(1.);
    fall.start_frame = LAND - 1;
    let mut plan = Plan::new(
        request(w, 174),
        ATTACK,
        // The ten 60 ms cels take 362.5 / 366.7 ms in the two X samples.
        1.65 * w.actor().speed / 100.,
        vec![stage, fall],
    );
    plan.air = true;
    plan.interrupt = true;
    plan.keep_facing = true;
    plan.free = true;
    InputAction::Play(plan)
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let elapsed = w.now() - t.value(LAUNCH);
    if s == Signal::Enter && t.stage.name == FALL && elapsed >= FLIGHT {
        out.push(Command::Seek(LAND));
    }
    if s != Signal::Travel || elapsed < 0. {
        return;
    }
    // Direction stays live through JumpAttack. Releasing right in K02
    // stops horizontal travel 5 units after launch, well before the apex.
    let step = elapsed.min(FLIGHT) - (elapsed - w.dt()).clamp(0., FLIGHT);
    let dx = f64::from(w.x_axis()) * passive::walk_speed(w) * step / 1000.;
    let u = (elapsed / FLIGHT).min(1.);
    let height = 4. * HEIGHT * u * (1. - u);
    out.push(Command::Position([t.pose.x + dx, t.pose.y, height]));
    if t.stage.name == ATTACK {
        if elapsed >= FLIGHT {
            out.push(Command::Next);
        }
    } else if elapsed >= FLIGHT && t.frame < LAND as i32 {
        out.push(Command::Seek(LAND));
    } else if elapsed >= APEX && t.frame < DOWN as i32 {
        out.push(Command::Seek(DOWN));
    }
}
