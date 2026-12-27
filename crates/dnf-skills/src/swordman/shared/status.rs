//! Character passives that continue after the current actor animation ends.
use crate::profile::*;
use dnf_sim::{
    rule::*,
    world::{Track, World},
};

pub(crate) fn tick(w: &World, out: &mut Vec<Command>) {
    let k = w.selection().key;
    if k.job != 0 || k.branch < 2 || w.actor().hp == 0 {
        return;
    }
    if k.branch == 2
        && learned(w, 89) > 0
        && !(k.id == 89 && w.selection().variant == 2)
        && w.now() >= w.var("nextAura")
    {
        let aura = record(k.profession().skill(89));
        out.push(Command::Set("nextAura", w.now() + field(aura, 2)));
        for (i, t) in w.targets().iter().enumerate() {
            let p = w.actor().pose;
            if (p.x - t.pose.x).hypot(p.y - t.pose.y) <= field(aura, 0) / 2. {
                out.push(Command::Chance(
                    row(aura, learned(w, 89), 4) / 100.,
                    vec![Command::Status(i, "slow", field(aura, 1))],
                ));
            }
        }
    }
    if w.has("mind") || k.id == 501 {
        let n = w.var("seconds");
        if w.now() >= (n + 1.) * 1000. {
            let inc = |v: f64| ((n + 1.) * v / 60.).floor() as i64 - (n * v / 60.).floor() as i64;
            let latent = record(k.profession().skill(501));
            let bonus = if w.has("mind") {
                row(record(k.profession().skill(53)), learned(w, 53), 2) / 100.
            } else {
                0.
            };
            out.extend([
                Command::Add("seconds", 1.),
                Command::Mp(inc(field(latent, 17) + bonus)),
                Command::Hp(inc(field(latent, 16))),
            ]);
        }
    }
}

fn bremen_duration(w: &World, t: &Track) -> Option<f64> {
    let k = t.request().key;
    (k.branch == 2 && learned(w, 244) > 0 && learned(w, 41) > 0)
        .then(|| field(record(k.profession().skill(41)), 4))
}

// Only Ghost Slash's actor hit bound Bremen before HP review in 7142.
fn first_slash_hit(t: &Track, i: usize) -> bool {
    t.skill() == 5
        && t.origin.entity == 0
        && t.object.is_none()
        && t.contacts(i) == 1
        && t.strike()
            .is_some_and(|s| s.slot == "186" && s.key == "awakeattack")
}

pub(crate) fn bremen_before_damage(w: &World, t: &Track, i: usize) -> Option<(&'static str, f64)> {
    if !first_slash_hit(t, i) {
        return None;
    }
    bremen_duration(w, t).map(|ms| ("bremen", ms))
}

pub(crate) fn contact(w: &World, t: &Track, i: usize, out: &mut Vec<Command>) {
    let k = t.request().key;
    let id = if t.value("stance") > 0. {
        t.value("stance") as u32
    } else {
        k.id
    };
    let damage = t.strike().is_some_and(|s| !s.key.is_empty());
    if id == 20 {
        out.push(Command::Voice("WAVE_HIT".into()));
    }
    if k.branch < 2 || w.targets()[i].hp <= 0 || w.targets()[i].control_immune {
        return;
    }
    if k.branch == 3 && learned(w, 63) > 0 {
        let control = !damage
            && t.object.is_none()
            && (matches!(id, 31 | 65 | 79 | 103 | 348)
                || id == 318 && t.strike().is_some_and(|s| s.slot == "219"));
        let bleeding = matches!(
            id,
            20 | 46
                | 65
                | 64
                | 76
                | 346
                | 31
                | 24
                | 347
                | 278
                | 79
                | 103
                | 81
                | 85
                | 279
                | 348
                | 237
                | 238
                | 318
                | 339
                | 345
        );
        if control || damage && bleeding && !(id == 278 && t.object == Some(30582)) {
            let vigor = record(k.profession().skill(63));
            let duration = field(vigor, 4);
            let mut ops = vec![
                Command::Status(i, "bleed", duration),
                Command::Periodic {
                    target: i,
                    key: "bleed",
                    interval: 500.,
                    delay: None,
                    duration,
                },
            ];
            if learned(w, 90) > 0 {
                ops.push(Command::Buff("memory", 10000.));
            }
            out.push(Command::Chance(field(vigor, 3) / 1000., ops));
        }
    }
    if !damage && !(k.branch == 4 && id == 57) {
        return;
    }
    if k.branch == 4
        && learned(w, 230) > 0
        && matches!(
            id,
            58 | 2 | 20 | 50 | 32 | 21 | 22 | 62 | 57 | 74 | 88 | 100 | 99 | 230
        )
    {
        let thunder = record(k.profession().skill(230));
        let r = |i| row(thunder, learned(w, 230), i);
        out.push(Command::Chance(r(1) / 100., vec![Command::Shock(i, r(3))]));
        if matches!(id, 99 | 100) {
            out.push(Command::Status(
                i,
                "overpower",
                r(if id == 100 { 14 } else { 3 }),
            ));
        }
    }
    if let Some(ms) = bremen_duration(w, t) {
        // The same tick may already have set this deadline before the HP write.
        if first_slash_hit(t, i) && w.targets()[i].statuses.get("bremen") == Some(&(w.now() + ms)) {
            return;
        }
        out.push(Command::Status(i, "bremen", ms));
    }
}
