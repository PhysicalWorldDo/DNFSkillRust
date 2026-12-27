use super::*;
use crate::profile::{field, learned, rate, record, row};

fn payment(w: &World, n: f64) -> Command {
    Command::Hp(-(n as i64).min((w.actor().hp - 1).max(0)))
}

fn frenzy_layer(name: &str) -> Effect {
    Effect::new(format!(
        "character/swordman/effect/animation/frenzy/{name}.ani"
    ))
    .attach()
}

pub(crate) fn frenzy_swing(mut stage: Stage, swing: usize) -> Stage {
    // The blade alternates between the back and front cels. Keep its last
    // cel through recovery. Only one of the two trail ANIs contains images.
    let trail = if swing <= 2 { 4 } else { 2 };
    for layer in [1, 3, trail] {
        let mut effect = frenzy_layer(&format!("sword{swing}-{layer}"));
        effect.hold_last = layer != trail;
        stage = stage.enter(if layer < 3 { effect.behind() } else { effect });
    }
    stage
}

pub(super) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    let skill = record(r.key);
    let data = |i| row(skill, r.level, i);
    Ok(match r.key.id {
        76 => {
            // FrenzyCast1 fills the cast bar (300 ms of animation in 500 ms).
            // Blast uses the unmodified casting speed and ends before the
            // long recovery cels of FrenzyCast2.
            let speed = rate(w, r.key);
            let motion = w
                .library()
                .motion(r.key, "265", 1.)
                .ok_or("missingMotion")?;
            let cast = skill.manifest["castTime"][0].as_f64().unwrap_or(500.);
            vec![
                Stage::new(265)
                    .rate(speed * motion.clock.duration_ms / cast)
                    .enter(frenzy_layer("cast")),
                Stage::new(266)
                    .ms(field(skill, 0) / speed)
                    .enter(frenzy_layer("blast"))
                    .enter(Command::Set("frenzyTicks", 0.))
                    .enter(Command::Buff("frenzy", -1.)),
            ]
        }
        34 => {
            if w.actor().hp as f64 > field(skill, 0) * 100. {
                return Err("生命值未低于死亡抗拒阈值");
            }
            vec![
                Stage::new(367),
                Stage::new(368)
                    .enter(Command::Set("healed", 0.))
                    .enter(Command::Buff("diehard", data(4)))
                    .enter(Effect::new("pinchhpregen")),
            ]
        }
        40 => {
            let motion = w
                .library()
                .motion(r.key, "369", 1.)
                .ok_or("missingMotion")?;
            let cast = skill.manifest["castTime"][0].as_f64().unwrap_or(500.);
            vec![
                Stage::new(369)
                    .rate(rate(w, r.key) * motion.clock.duration_ms / cast)
                    .enter(Command::Buff(
                        "derange",
                        if data(0) > 0. { data(0) } else { -1. },
                    )),
            ]
        }
        249 => vec![
            Stage::new("buff")
                .enter(Command::Buff("safeguard", field(skill, 0)))
                .enter(Effect::new("berserk")),
        ],
        _ => return Err("unknown"),
    })
}
pub(super) fn enter(w: &World, t: &Track, out: &mut Vec<Command>) {
    if t.skill() == 76 && t.index == 1 && !w.has("frenzy") {
        out.push(payment(
            w,
            row(record(t.request().key), t.request().level, 0),
        ));
    }
}
pub(crate) fn tick(w: &World, out: &mut Vec<Command>) {
    let p = w.selection().key.profession();
    if w.actor().hp <= 0 {
        return;
    }
    super::advanced::absorb(w, out);
    if w.flag("bloodSwordArmed")
        && !w.has("hellbenter")
        && w.active().is_none_or(|t| t.stage.name == "basic")
        && let Some(mut r) = crate::registry::linked(w, 85, Some(0))
    {
        r.finish = true;
        out.push(Command::Cast(r));
    }
    if let Some(f) = w.buffs().get("frenzy") {
        let skill = record(p.skill(76));
        let ticks = w.var("frenzyTicks");
        if w.now() - f.start >= (ticks + 1.) * field(skill, 1) {
            out.extend([
                Command::Add("frenzyTicks", 1.),
                payment(w, row(skill, learned(w, 76), 1)),
            ]);
        }
    }
    if let Some(b) = w.buffs().get("diehard") {
        let skill = record(p.skill(34));
        let lv = b.origin.request.level;
        let total = (w.actor().max_hp as f64 * row(skill, lv, 0) / 1000.).floor();
        let paid = (total * ((w.now() - b.start) / row(skill, lv, 1)).min(1.)).floor();
        let diff = paid - w.var("healed");
        if diff > 0. {
            out.extend([Command::Set("healed", paid), Command::Hp(diff as i64)]);
        }
    }
}
pub(crate) fn guard(w: &World, amount: i64, out: &mut Vec<Command>) -> i64 {
    if let Some(b) = w.buffs().get("safeguard") {
        let r = b.origin.request;
        let data = |i| row(record(r.key), r.level, i);
        let floor = (w.actor().max_hp as f64 * data(0) / 100.) as i64;
        if w.actor().hp - amount < floor {
            out.extend([
                Command::RemoveBuff("safeguard"),
                Command::Buff("barrier", data(1)),
            ]);
            return (w.actor().hp - floor).max(0);
        }
    }
    amount
}
