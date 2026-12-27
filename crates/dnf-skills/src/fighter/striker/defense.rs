//! Defensive training, sustained buffs and recovery actions.
use super::*;
use crate::common::cost::cost;
use serde_json::Value;

fn data(w: &World, r: Request) -> &'static Value {
    let m = &record(r.key).manifest;
    if (w.flag("pvp") || r.variant == 1) && m["duel"].is_object() {
        &m["duel"]
    } else {
        m
    }
}
fn at(m: &Value, key: &str, i: usize) -> f64 {
    m[key][i].as_f64().unwrap_or(0.)
}
fn stat(m: &Value, level: u32, i: usize) -> f64 {
    m["levelRows"][level.saturating_sub(1) as usize][i]
        .as_f64()
        .unwrap_or_default()
}
fn interpolate(m: &Value, key: &str, r: Request) -> f64 {
    let a = at(m, key, 0);
    let b = m[key][1].as_f64().unwrap_or(a);
    a + (b - a) * r.level.saturating_sub(1) as f64
        / record(r.key).maximum.saturating_sub(1).max(1) as f64
}
pub(super) fn auto_armor(w: &World, stage: Stage) -> Stage {
    let r = linked(w, 20, Some(0)).unwrap();
    if learned(w, 20) == 0 || w.cooldown(20) > 0. {
        return stage;
    }
    stage
        .enter(Command::Buff("superArmor", row(record(r.key), r.level, 0)))
        .enter(Command::Cooldown(20, cost(w, r).cooldown))
}
pub(crate) fn setup(w: &World, r: Request, p: &mut Plan) {
    if matches!(r.key.id, 20 | 37 | 175) && (r.variant == 1 || w.flag("pvp")) {
        let m = data(w, r);
        p.cost.cooldown = interpolate(m, "cooldown", r).trunc();
        p.cost.mp = interpolate(m, "cost", r) as i64;
    }
    if matches!(r.key.id, 17 | 58) && w.active().is_some_and(|t| t.skill() == 0) {
        p.cancel_reason = "airCancel";
    }
    shift::setup(w, p);
    if r.key.id == 82 {
        p.cost.cooldown = (p.cost.cooldown * [1., 0.5, 1.5][r.variant as usize]).trunc();
        if r.variant == 1 {
            p.cost.charges = 2;
            if w.active().is_some_and(|t| t.stage.name == "barrage") {
                p.interrupt = true;
                p.cancel_reason = "recast";
            }
        }
    }
    if r.key.id == 190 {
        p.interrupt = true;
        p.cancel_reason = "recover";
    }
}
pub(super) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    if r.key.id == 169 {
        return Ok(vec![backstep(r)]);
    }
    if r.key.id == 190 {
        if w.active()
            .is_none_or(|a| a.stage.name != "knocked" || a.frame < 2)
        {
            return Err("state");
        }
        let m = record(r.key);
        return Ok(vec![
            Stage::new("sit")
                .named("rebound")
                .rate(1.)
                .ms(row(m, r.level, 0))
                .whole()
                .invincible()
                .enter(voice("FT_SIT"))
                .exit(Command::Buff("rising", row(m, r.level, 1))),
        ]);
    }
    let m = data(w, r);
    let (name, wav) = match r.key.id {
        20 => ("213", "FT_SUPERARMOR"),
        37 => ("character/fighter/animation/buff.ani", "FT_STRONG_FIST"),
        175 => ("buff", "FT_LEAP_BUFF"),
        _ => unreachable!(),
    };
    let raw = w.library().motion(r.key, name, 1.).ok_or("missingMotion")?;
    let cast = if w.var("castSpeed") > 0. {
        w.var("castSpeed")
    } else {
        150.8
    };
    let rate = (raw.clock.duration_ms * cast * 10. / at(m, "castTime", 0)).trunc() / 1000.;
    let mut a = Stage::new(name).rate(rate).whole().enter(voice(wav));
    if r.key.id != 37 {
        for (i, suffix) in [(0, "start"), (5, "loop")] {
            a = a.frame(
                i,
                Effect::new(format!(
                    "common/commoneffect/animation/selfbuff_{suffix}.ani"
                ))
                .attach()
                .at(0., 0., 136.),
            );
        }
    }
    let duration = stat(m, r.level, 0);
    a = match r.key.id {
        20 => a
            .exit(Command::Buff("superArmor", duration))
            .exit(voice("BUFF_SUPERARMOR")),
        37 => a
            .exit(Command::Buff(
                "powerFist",
                if duration == 0. { -1. } else { duration },
            ))
            .exit(Command::Set("upkeep", interpolate(m, "maintenance", r)))
            .exit(Command::Set("paidTicks", 0.))
            .exit(Command::Set("fistSlow", at(m, "static", 0)))
            .exit(Effect::new("character/fighter/effect/animation/gangcast.ani").rate(1.)),
        175 => a
            .exit(Command::Buff("leap", duration))
            .exit(Command::Set("leapHeight", 1. + at(m, "static", 0) / 1000.)),
        _ => unreachable!(),
    };
    Ok(vec![a])
}
fn backstep(r: Request) -> Stage {
    Stage::new("backstep")
        .whole()
        .rate(1.)
        .enter(voice("FT_BACKSTEP"))
        .enter(Command::Local("distance", field(record(r.key), 0)))
}
fn knock(w: &World, ready: bool, hurt: bool) -> Plan {
    let mut r = w.selection();
    r.key.id = 0;
    let mut stage = Stage::new(if hurt { "hurt" } else { "down" })
        .whole()
        .rate(1.)
        .named(if hurt { "hurt" } else { "knocked" })
        .ms(if ready {
            f64::INFINITY
        } else if hurt {
            500.
        } else {
            1600.
        });
    if ready {
        stage.start_frame = 3;
        stage = stage.enter(Command::Local("ready", 1.));
    } else if w.selection().key.id == 170 {
        stage = stage.enter(voice("R_FT_DMG"));
    }
    let mut p = Plan::new(r, "受击", 1., vec![stage]);
    p.free = true;
    p.reaction = true;
    p
}
fn escape(w: &World) -> Option<InputAction> {
    let r = linked(w, 169, Some(0))?;
    let m = record(w.selection().key);
    if learned(w, 169) == 0 {
        return Some(InputAction::Refuse("state"));
    }
    if w.actor().pose.z > 0. || w.active().is_some_and(|a| a.skill() == 169) {
        return Some(InputAction::Refuse("busy"));
    }
    let hurt = w.now() < w.var("hurtUntil")
        || w.active()
            .is_some_and(|a| matches!(a.stage.name.as_str(), "knocked" | "hurt"));
    if !hurt
        && !w
            .active()
            .is_some_and(|a| a.skill() > 0 && a.skill() != 174)
    {
        return Some(InputAction::Cast(r));
    }
    if w.flag("pvp")
        || w.active()
            .is_some_and(|a| matches!(a.skill(), 71 | 48 | 124 | 17))
    {
        return Some(InputAction::Refuse("state"));
    }
    if w.cooldown(170) > 0. {
        return Some(InputAction::Refuse("cooldown"));
    }
    let a = backstep(r)
        .enter(Command::Buff("escape", field(m, 0)))
        .enter(Command::Local("distance", field(m, 3)))
        .enter(Command::Set("hurtUntil", 0.))
        .enter(Command::Cooldown(170, field(m, if hurt { 2 } else { 1 })));
    let mut p = Plan::new(r, "强化后跳", 1., vec![a]);
    p.interrupt = true;
    p.cancel_reason = "escape";
    p.cost = cost(w, r);
    Some(InputAction::Play(p))
}
pub(super) fn input(w: &World, key: &str) -> Option<InputAction> {
    let r = w.selection();
    match (r.key.id, key) {
        (7, "A") | (20, "linked") => Some(InputAction::Incoming(500)),
        (27, "linked") => linked(w, 20, Some(0)).map(InputAction::Cast),
        (175, "A") if w.has("leap") => Some(InputAction::Apply(vec![Command::RemoveBuff("leap")])),
        (169 | 175, "jump") if r.key.id == 175 || !w.held("down") => {
            Some(InputAction::Play(basic::jump(w, false)))
        }
        (169 | 190, "jump") => Some(InputAction::Cast(r)),
        (170, "A") => escape(w),
        (170, "jump") if w.held("down") => escape(w),
        (170, "linked") if r.variant == 0 => linked(w, 5, Some(0)).map(InputAction::Cast),
        (170 | 190, "linked") => {
            if w.actor().pose.z > 0. {
                return Some(InputAction::Refuse("state"));
            }
            if w.has("escape") || w.active().is_some_and(|a| a.stage.invincible) {
                return Some(InputAction::Ignore);
            }
            if w.has("rising") || w.active().is_some_and(|a| a.stage.armor) {
                return Some(InputAction::Incoming(100));
            }
            let mut p = knock(w, false, r.key.id == 170 && r.variant == 1);
            p.interrupt = true;
            p.cancel_reason = "interrupted";
            Some(InputAction::Apply(vec![
                Command::Hp(-100),
                Command::Begin(Box::new(p)),
            ]))
        }
        _ => None,
    }
}
pub(super) fn init(w: &World) -> Vec<Command> {
    let r = w.selection();
    match r.key.id {
        20 => vec![Command::Cooldown(20, at(data(w, r), "initial", 0))],
        190 if w.flag("down") || r.variant == 0 && !w.flag("explicitState") => {
            vec![Command::Begin(Box::new(knock(w, true, false)))]
        }
        511 => vec![Command::Set("pieces", [5., 3., 0., 5.][r.variant as usize])],
        _ => vec![],
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if s != Signal::Update {
        return;
    }
    match t.skill() {
        0 if t.stage.name == "knocked" && t.value("ready") > 0. => {
            out.push(Command::ClockAt(t.frame_start(3)))
        }
        169 if t.value("landed") == 0. => {
            let u = (t.elapsed / 320.).min(1.);
            out.push(Command::Position([
                t.from.x - t.from.dir as f64 * (t.value("distance") * u).round(),
                t.from.y,
                (144. * u * (1. - u)).round(),
            ]));
            if u == 1. {
                out.extend([Command::Local("landed", 1.), Command::Seek(3)]);
            }
        }
        190 if t.elapsed >= field(record(t.request().key), 0)
            && !w.held("A")
            && !w.held("jump") =>
        {
            out.push(Command::Next)
        }
        _ => {}
    }
}
pub(crate) fn tick(w: &World, out: &mut Vec<Command>) {
    let amount = w.var("upkeep");
    if let Some(b) = w.buffs().get("powerFist")
        && amount > 0.
    {
        let n = w.var("paidTicks");
        if w.now() - b.start >= (n + 1.) * 1000. {
            let paid = |x: f64| (x * amount + 1e-7).floor() as i64;
            let due = paid(n + 1.) - paid(n);
            if w.has_mp(due) {
                out.extend([Command::Mp(-due), Command::Add("paidTicks", 1.)]);
            } else {
                out.push(Command::RemoveBuff("powerFist"));
            }
        }
    }
}
pub(crate) fn incoming(w: &World, amount: i64, magic: bool, out: &mut Vec<Command>) -> i64 {
    if w.active()
        .is_some_and(|t| matches!(t.skill(), 48 | 71 | 124))
        || w.has("standGuard")
        || w.has("escape")
    {
        return 0;
    }
    let r = w.selection();
    let mut defense = 0.;
    if r.key.id == 7 && r.variant != 1 {
        let m = &record(r.key).manifest;
        let arena = r.variant == 2 || w.flag("pvp");
        if !magic {
            defense = m[if arena { "pvpRows" } else { "levelRows" }][r.level as usize - 1][0]
                .as_f64()
                .unwrap_or_default();
        }
        let key = if arena { "pvpStatic" } else { "static" };
        if at(m, key, 0) > 0. {
            out.push(Command::Chance(
                at(m, key, 0) / 100.,
                vec![Command::Buff("iron", at(m, key, 1)), voice("SUPERARMOR")],
            ));
        }
    }
    if r.key.id == 20 && w.has("superArmor") {
        defense = stat(data(w, r), r.level, if magic { 4 } else { 1 });
    }
    if r.key.id == 170 && w.active().is_none_or(|a| !a.stage.armor) {
        out.push(Command::Set("hurtUntil", w.now() + field(record(r.key), 4)));
    }
    let value = defense.max(0.) as f32;
    if amount == 500 {
        ((amount as f32 * (1. - value / (value + 20000.))).trunc() as i64).max(1)
    } else {
        amount
    }
}
