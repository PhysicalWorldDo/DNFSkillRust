use dnf_catalog::{SkillKind, SkillRecord, six_profession_catalog};
use dnf_core::{ProfessionKey, SkillKey};
use dnf_sim::{
    rule::Request,
    world::{Actor, World},
};
use std::{collections::BTreeMap, sync::LazyLock};

pub use crate::live::infighter::damage::panel_attack as infighter_panel_attack;

pub(crate) const fn legacy(p: ProfessionKey) -> bool {
    matches!((p.job, p.branch), (0, 1..=5) | (1, 2))
}

// Weapon keys identify the training character in the media library. Keep
// them independent of whether a particular preset has a usable cast yet.
fn training_weapon(p: ProfessionKey) -> Option<&'static str> {
    static WEAPONS: LazyLock<BTreeMap<ProfessionKey, String>> = LazyLock::new(|| {
        let mut weapons = BTreeMap::new();
        for job in 1..=16 {
            let branches = match job {
                9 => 0..=0,
                10 => continue,
                2 | 3 | 5 | 8 | 11 | 14 | 16 => 1..=5,
                _ => 1..=4,
            };
            for branch in branches {
                let key = ProfessionKey::new(job, branch);
                if !legacy(key) {
                    weapons.insert(key, format!("job{job}.{branch}"));
                }
            }
        }
        weapons
    });
    WEAPONS.get(&p).map(String::as_str)
}

#[derive(Debug, Clone, Copy)]
pub struct Profile {
    pub weapon: &'static str,
    pub speed: f64,
    pub grab: f64,
    pub cast: f64,
    pub physical: i64,
    pub strength: i64,
}
pub fn profile(p: ProfessionKey) -> Option<Profile> {
    let (weapon, speed, grab, cast, physical, strength) = match (p.job, p.branch) {
        (0, 1) => ("light", 162.9, 162.9, 162.9, 705, 5130),
        (0, 2) => ("katana", 148.5, 139.4, 148., 708, 5172),
        (0, 3) => ("heavy", 169.5, 173.3, 105.5, 819, 5178),
        (0, 4) => ("short", 142.2, 139.3, 194.3, 726, 5213),
        (0, 5) => ("katana", 160.5, 152.1, 108.6, 627, 5130),
        (1, 2) => ("glove", 167.8, 167.8, 167.8, 593, 5182),
        // No panel stats in the role receipt. The neutral clock is replaced
        // by each live stage's own measured rate. No damage is inferred.
        _ => (training_weapon(p)?, 100., 100., 100., 0, 0),
    };
    Some(Profile {
        weapon,
        speed,
        grab,
        cast,
        physical,
        strength,
    })
}

/// A scenario may supply the final critical chance explicitly to make a
/// damage comparison deterministic. Otherwise apply the profession's passive.
pub fn critical_chance(actor: &Actor, key: SkillKey) -> f64 {
    match (key.job, key.branch) {
        (14, 5) => crate::live::infighter::passive::critical(actor),
        _ => 0.,
    }
}

pub fn prepare_actor(a: &mut Actor, r: Request) {
    let c = six_profession_catalog();
    let k = r.key;
    let id = k.id;
    let b = k.branch;
    let v = r.variant;
    // Keep the configured rank when the player switches away and back.
    // The other learned levels, including explicit zeroes, stay independent.
    if (k.job, b) == (14, 5) {
        if c.find(k).is_some_and(|s| s.kind == SkillKind::Active) {
            a.passives.insert(id, r.level);
        }
        // CN 56.8.12.0 room 7142, menu int107/int108. Skill icons 35,
        // 51 and 52 all occupy the left column. Each skill owns its rate.
        a.intensions = [(300, 1), (311, 1), (312, 1)].into();
    }
    for entry in c
        .skills()
        .filter(|s| s.key().profession() == k.profession())
    {
        a.passives.entry(entry.skill).or_insert(entry.level);
        if (k.job, b) == (14, 5)
            && entry.kind == SkillKind::Active
            && entry.controls().tags.len() > 1
        {
            a.variants
                .insert(entry.skill, if entry.skill == id { v } else { 0 });
        }
    }
    if !legacy(k.profession()) {
        return;
    }
    a.passives.insert(id, r.level);
    let passive = c.find(k).is_some_and(|s| s.kind == SkillKind::Passive);
    if (k.job, b) == (1, 2) && passive {
        if matches!(id, 27 | 34 | 39 | 70 | 85 | 122) && v == 1
            || matches!(id, 91 | 186) && v == 2
            || id == 39 && v == 3
        {
            a.passives.insert(id, 0);
        }
        if matches!(id, 237 | 241 | 245) {
            a.passives
                .insert(id, if v >= 2 { r.level.max(1) } else { 0 });
            if v > 0 {
                a.passives.insert(122, 0);
            }
        }
        if id == 501 {
            let (hp, mp, speed) = match v {
                1 => (600, 600, 3.),
                2 => (950, 900, 4.),
                3 => (1500, 1300, 4.),
                _ => (0, 0, 0.),
            };
            a.max_hp -= hp;
            a.max_mp -= mp;
            a.hp = a.hp.min(a.max_hp);
            a.mp = a.mp.min(a.max_mp);
            a.speed -= speed;
        }
    }
    if k.job == 0 && passive {
        let weapon = match id {
            4 => Some("light"),
            12 => Some("short"),
            13 => Some("katana"),
            14 => Some("heavy"),
            15 => Some("blunt"),
            286 => Some(if v == 2 { "short" } else { "katana" }),
            _ => None,
        };
        if let Some(w) = weapon {
            a.weapon = w.into();
        }
        if b == 1 && matches!(id, 319 | 324 | 329) {
            a.passives
                .insert(id, if v >= 2 { r.level.max(1) } else { 0 });
            if v > 0 {
                a.passives.insert(112, 0);
            }
        } else if b == 1 && matches!(id, 37 | 246) {
            if id == 37 {
                a.passives.insert(246, 0);
            }
            if (id, v) == (37, 1) || (id, v) == (246, 2) {
                a.passives.insert(id, 0);
            }
        } else if b >= 2 && [318 + b, 323 + b, 328 + b].contains(&id) {
            a.passives
                .insert(id, if v >= 2 { r.level.max(1) } else { 0 });
            if v > 0 {
                a.passives.insert([0, 0, 341, 340, 334, 336][b as usize], 0);
            }
        } else if id == 170 && v == 2
            || id == 501 && v == 3
            || !matches!(id, 170 | 501 | 511) && v == 1
        {
            a.passives.insert(id, 0);
        }
        if id == 501 {
            let base = record(k);
            let (hp, mp, speed) = match v {
                1 => (600, 600, 30.),
                2 => (950, 900, 40.),
                3 => (
                    950 + field(base, 14) as i64,
                    900 + field(base, 15) as i64,
                    40. + field(base, 10),
                ),
                _ => (0, 0, 0.),
            };
            a.max_hp -= hp;
            a.max_mp -= mp;
            a.hp = a.hp.min(a.max_hp);
            a.mp = a.mp.min(a.max_mp);
            a.speed -= speed / 10.;
        }
        if id == 19 && v == 2 {
            a.hp = 5000;
        }
    }
    if k.job == 0 && k.branch == 1 {
        if id == 27 {
            let skill = record(k);
            // Both an unlearned skill and the disabled demo have no bonus row.
            let level = a.passives[&id];
            for col in 0..5 {
                let master = field(skill, col) as u32;
                let current = record(k.profession().skill(master));
                let add = if level == 0 {
                    0.
                } else {
                    row(skill, level, col)
                };
                let base = current
                    .level
                    .saturating_sub(row(skill, skill.level, col) as u32);
                a.passives
                    .insert(master, (base + add as u32).min(current.maximum));
            }
        }
        if a.weapon == "light" && a.passives.get(&33) == Some(&0) {
            a.weapon = "short".into();
        }
        if a.weapon != "light" {
            let license = record(k.profession().skill(33));
            a.speed -= row(license, license.level, 1) / 10.;
        }
    }
    if k.job == 0 && k.branch == 5 {
        let s = record(k.profession().skill(289));
        let rank = a.passives.get(&289).copied().unwrap_or_default();
        a.speed += ((if rank > 0 { row(s, rank, 1) } else { 0. }) - row(s, s.level, 1)) / 10.;
    }
    if k.job == 0 && k.branch == 2 && a.passives.get(&35) == Some(&0) {
        let master = record(k.profession().skill(35));
        for i in 0..7 {
            if let Some(rank) = a.passives.get_mut(&(field(master, i) as u32)) {
                *rank = rank.saturating_sub(field(master, i + 7) as u32);
            }
        }
    }
}
pub(crate) fn rate(w: &World, k: SkillKey) -> f64 {
    let base = profile(k.profession()).unwrap();
    let id = k.id;
    let speed = if k.job == 0 && k.branch >= 2 {
        let cast = matches!(id, 25 | 58 | 77)
            || k.branch == 3 && matches!(id, 40 | 76)
            || k.branch == 4
                && matches!(
                    id,
                    22 | 32 | 47 | 50 | 57 | 62 | 74 | 99 | 100 | 234 | 241 | 335
                );
        if id == 31 {
            base.grab
        } else if cast {
            base.cast
        } else {
            base.speed
        }
    } else {
        base.speed
    };
    let bonus = if k.job == 0 && k.branch == 3 && id != 40 {
        blood_speed(w)
    } else {
        0.
    };
    ((w.actor().speed
        + bonus
        + (speed - base.speed)
        + w.var("haste")
        + if w.has("weaponSwitch") {
            w.var("switchSpeed")
        } else {
            0.
        }
        + if w.has("phantomWind") {
            w.var("windHaste")
        } else {
            0.
        }
        + if w.has("phantoms") { 10. } else { 0. }
        + if w.has("swamp") { 15. } else { 0. }
        + if let Some(b) = w.buffs().get("hellbenter") {
            row(record(b.origin.request.key), b.origin.request.level, 7) / 10.
        } else {
            0.
        }
        + if w.has("crusher") { 10. } else { 0. })
        / 100.)
        .max(0.1)
}
pub(crate) fn tier_speed(w: &World) -> f64 {
    let key = w.selection().key.profession();
    let cross = record(key.skill(19));
    let n = learned(w, 19);
    let hp = w.actor().hp as f64 * 100. / w.actor().max_hp as f64;
    let col = if w.has("bloodCross") || hp <= field(cross, 10) {
        10
    } else if hp <= field(cross, 9) {
        6
    } else if hp <= field(cross, 0) {
        2
    } else {
        19
    };
    let add = if n > 0 { row(cross, n, col) } else { 0. };
    (add - row(cross, cross.level, 19)) / 10.
}
pub(crate) fn blood_speed(w: &World) -> f64 {
    let derange = record(w.selection().key.profession().skill(40));
    let buff = if w.has("derange") {
        row(derange, learned(w, 40), 5)
    } else {
        0.
    };
    tier_speed(w) + (buff - row(derange, derange.level, 5)) / 10.
}

pub(crate) fn weapon_pause(weapon: &str) -> f64 {
    match weapon {
        "heavy" => 120.,
        "short" => 90.,
        "katana" => 70.,
        "blunt" => 100.,
        "glove" => 80.,
        _ => 60.,
    }
}
pub(crate) fn learned(w: &World, k: u32) -> u32 {
    w.actor().passives.get(&k).copied().unwrap_or(0)
}
pub(crate) fn record(k: SkillKey) -> &'static SkillRecord {
    six_profession_catalog().find(k).expect("registered rule")
}
pub(crate) fn field(s: &SkillRecord, index: usize) -> f64 {
    s.manifest["static"][index].as_f64().unwrap_or(0.)
}
pub(crate) fn row(s: &SkillRecord, l: u32, index: usize) -> f64 {
    s.manifest["levelRows"][l.saturating_sub(1) as usize][index]
        .as_f64()
        .unwrap_or(0.)
}

/// Reinforcement on the training loadout. A manual choice applies only to
/// the chosen skill, so linked attacks retain their own modifiers.
pub(crate) fn reinforcement(w: &World, id: u32) -> u32 {
    if w.selection().key.id == id && w.var("intension") > 0. {
        return w.var("intension") as u32 - 1;
    }
    match id {
        240 | 263 | 264 | 237 | 318 | 100 | 234 | 241 | 292 | 295 => 1,
        279 | 302 => 2,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fifth_female_priest_uses_its_own_training_weapon() {
        assert_eq!(
            profile(ProfessionKey::new(14, 5)).unwrap().weapon,
            "job14.5"
        );
        assert!(profile(ProfessionKey::new(14, 6)).is_none());
        assert!(profile(ProfessionKey::new(15, 5)).is_none());
    }
}
