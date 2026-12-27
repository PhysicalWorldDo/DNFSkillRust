use super::*;

pub(super) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    let m = record(r.key);
    Ok(match r.key.id {
        3 => vec![
            Stage::new("buff")
                .rate(0.904)
                .exit(Command::Set("guardRank", r.level as f64))
                .exit(Command::Buff("autoGuard", row(m, r.level, 1))),
        ],
        7 => {
            if r.variant == 0 && w.var("counterUntil") <= w.now() {
                return Err("仅背后受击时可反击");
            }
            let mut a = Stage::new(2)
                .hit(1, 1)
                .invincible()
                .enter(Command::Set("counterUntil", 0.));
            if r.variant != 0 {
                a = a.enter(Command::Hp(-500));
            }
            a.turn = true;
            vec![a]
        }
        38 => vec![
            Stage::new(271)
                .rate(1.266)
                .exit(Command::Set("driveRank", r.level as f64))
                .exit(Command::Buff("overdrive", -1.)),
        ],
        49 => {
            let mut seq = vec![];
            if r.variant == 0 {
                seq.push(shared::air::backstep());
            } else if w.active().is_none_or(|a| a.skill() != 169) {
                return Err("先按 Q 后跳");
            }
            let mut slash = Stage::new("airAttack")
                .hit("airInfo", "attack")
                .arc(12., 0.)
                .dx(-62.);
            if w.actor().weapon == "blunt" && mastery(w) >= 3 {
                slash = slash.exit(Spawn::new(20059, 1).x(95.));
            }
            seq.push(slash);
            seq
        }
        _ => unreachable!(),
    })
}

pub(crate) fn incoming(w: &World, amount: i64, behind: bool, out: &mut Vec<Command>) -> i64 {
    if w.has("landing") {
        return 0;
    }
    let mut r = w.selection();
    if behind {
        if r.key.id == 7 {
            out.push(Command::Set("counterUntil", w.now() + 500.));
        }
        return amount;
    }
    if r.key.id != 3 || !w.has("autoGuard") || w.active().is_some() {
        return amount;
    }
    let m = record(r.key);
    r.level = w.var("guardRank") as u32;
    let probability = row(m, r.level, 0) / 100.;
    out.push(Command::Chance(0., vec![]));
    if w.status_sample() >= probability {
        return amount;
    }
    let stage = Stage::new(2)
        .armor()
        .manual_media()
        .hit(1, 1)
        .enter(voice("SWD_GUARDED"))
        .enter(Command::Buff("guardArmor", 700.));
    let mut p = Plan::new(r, "反击", w.actor().speed / 100., vec![stage]);
    p.free = true;
    p.weapon_pause = weapon_pause(&w.actor().weapon);
    out.push(Command::Begin(Box::new(p)));
    (amount as f64 * (1. - row(m, r.level, 2) / 1000.)).round() as i64
}
