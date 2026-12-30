//! BackStep.skl and EscapeBackStep.skl share ↓+C. Only the enhanced
//! interrupt uses a cooldown, paid independently from the canceled skill.
use super::{
    Command, Cost, InputAction, Plan, Signal, Stage, Track, World, learned, passive, record,
    request,
};
use crate::profile::field;

const BASE: u32 = 169;
const ESCAPE: u32 = 170;
const HURT: &str = "infighterHurt";

pub(crate) fn after_hurt(w: &World, out: &mut Vec<Command>) {
    if learned(w, ESCAPE) > 0 && learned(w, BASE) > 0 {
        let data = record(request(w, ESCAPE).key);
        out.push(Command::Buff(HURT, field(data, 4)));
    }
}

pub(super) fn input(w: &World) -> InputAction {
    if learned(w, BASE) == 0 {
        return InputAction::Refuse("unlearned");
    }
    let active = w.active();
    let hurt = w.has(HURT) || w.flag("down");
    let enhanced = hurt || active.is_some();
    if w.actor().pose.z > 0.
        || active.is_some_and(|t| matches!(t.skill(), 0 | BASE | ESCAPE | 307 | 313 | 316))
        || enhanced && (learned(w, ESCAPE) == 0 || w.flag("pvp"))
    {
        return InputAction::Refuse("state");
    }
    let base = record(request(w, BASE).key);
    let data = record(request(w, ESCAPE).key);
    let r = request(w, if enhanced { ESCAPE } else { BASE });
    let mut step = Stage::new("jump")
        .named("infighterBackstep")
        .rate(1.)
        .enter(Command::Voice("R_INFIGHTER_F_VO_BACKSTEP".into()));
    // InfighterJump.ani: use the descent hold, skipping ordinary takeoff.
    step.start_frame = 5;
    let mut cost = Cost {
        mp: i64::from(base.cost[0]),
        charges: 1,
        ..Default::default()
    };
    if enhanced {
        cost.cooldown = field(data, if hurt { 2 } else { 1 });
        step = step.enter(Command::Buff("invincible", field(data, 0)));
        if hurt {
            step = step
                .enter(Command::RemoveBuff(HURT))
                .enter(Command::Set("down", 0.));
        }
    }
    let mut plan = Plan::new(r, "infighterBackstep", 1., vec![step]);
    plan.cost = cost;
    plan.interrupt = enhanced;
    plan.keep_facing = true;
    plan.cancel_reason = "escape";
    InputAction::Play(plan)
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if s != Signal::Travel {
        return;
    }
    // K01-41332-back: first stance to idle 408.3 ms, peak 30.75,
    // fitted velocity 380.5 units/s, final horizontal displacement 152.92.
    // K05/K08a: the same ~405 ms slide covers 152.92 before release
    // and 162.08 after, followed by the last grounded pose.
    let ms = w.now() - t.start;
    let dx = (2. * passive::walk_speed(w) * ms.min(405.) / 1000.).floor();
    let u = (ms / 408.).clamp(0., 1.);
    out.push(Command::Position([
        t.from.x - f64::from(t.from.dir) * dx,
        t.from.y,
        (4. * 31. * u * (1. - u)).round(),
    ]));
    if u >= 1. {
        out.push(Command::Finish);
    }
}
