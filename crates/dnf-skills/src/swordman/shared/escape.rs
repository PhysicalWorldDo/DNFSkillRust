use crate::profile::*;
use dnf_sim::{rule::*, world::World};

pub(crate) fn input(w: &World, key: &str) -> Option<InputAction> {
    let r = w.selection();
    let k = r.key.profession().skill(170);
    let data = |i| field(record(k), i);
    if key == "linked" && r.key.id == 170 {
        let fallen = r.variant == 1;
        let mut request = r;
        request.key.id = 0;
        let stage = Stage::new(if fallen { "down" } else { "hurt" })
            .named(if fallen { "knocked" } else { "hurt" })
            .ms(if fallen { 1500. } else { data(4) })
            .whole()
            .enter(Command::Hp(-100))
            .enter(Command::Voice("R_SM_DMG".into()));
        let mut p = Plan::new(request, "受击", 1., vec![stage]);
        p.free = true;
        p.reaction = true;
        return Some(InputAction::Play(p));
    }
    if !(key == "jump" && w.held("down") || key == "A" && r.key.id == 170) {
        return None;
    }
    let a = w.active()?;
    if learned(w, 170) == 0
        || learned(w, 169) == 0
        || w.flag("pvp")
        || w.actor().pose.z > 0.
        || matches!(
            a.skill(),
            16 | 17
                | 169
                | 170
                | 86
                | 113
                | 114
                | 87
                | 242
                | 343
                | 85
                | 238
                | 345
                | 88
                | 243
                | 338
                | 297
                | 303
                | 344
        )
    {
        return Some(InputAction::Refuse("state"));
    }
    if w.cooldown(170) > 0. {
        return Some(InputAction::Refuse("cooldown"));
    }
    if !w.has_mp(1) {
        return Some(InputAction::Refuse("mp"));
    }
    let hurt = matches!(a.stage.name.as_str(), "hurt" | "knocked" | "倒地");
    let duration = w
        .library()
        .motion(k, "jump", 1.)?
        .clock
        .frames
        .into_iter()
        .find(|f| f.duration_ms() >= 10000.)?
        .start_ms;
    let step = Stage::new("jump")
        .named("脱身")
        .ms(duration)
        .whole()
        .travel(Travel::Linear(-data(3)))
        .arc(490. * (duration / 1000.).powi(2) / 4., 0.)
        .enter(Command::Voice("SM_BACKSTEP".into()))
        .enter(Command::Mp(-1))
        .enter(Command::Buff("escape", data(0)))
        .enter(Command::Cooldown(170, data(if hurt { 2 } else { 1 })));
    let mut p = Plan::new(
        Request {
            key: k,
            level: learned(w, 170),
            ..r
        },
        "强化后跳",
        1.,
        vec![step],
    );
    p.free = true;
    p.interrupt = true;
    p.cancel_reason = "escape";
    Some(InputAction::Play(p))
}
