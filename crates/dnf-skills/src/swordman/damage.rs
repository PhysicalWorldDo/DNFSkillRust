//! Ordered passive multipliers and post-weight enhancement layers.
use crate::{
    common::damage::{factor, rank},
    profile::*,
};
use dnf_sim::world::World;

pub(crate) fn modifiers(
    w: &World,
    id: u32,
    key: &str,
    object: Option<u32>,
) -> (f32, Vec<f32>, bool) {
    let r = w.selection();
    let b = r.key.branch;
    let basic = if b == 1 {
        matches!(id, 174 | 482 | 46 | 67)
    } else {
        matches!(id, 46 | 174 | 18 | 47 | 76 | 483..=486)
    } || id == 11 && key == "attack1"
        || id == 17 && matches!(key, "attack1" | "attack2");
    let owner = if basic { 174 } else { id };
    let advanced = !match b {
        1 => matches!(owner, 5 | 77 | 65 | 64 | 58 | 20 | 282),
        2 => matches!(owner, 46 | 11 | 16 | 17 | 65 | 58 | 8 | 64 | 20),
        3 => matches!(owner, 5 | 46 | 16 | 11 | 17 | 58 | 8 | 77 | 20),
        4 => matches!(owner, 5 | 16 | 65 | 8 | 64 | 77),
        _ => matches!(owner, 16 | 65 | 58 | 64 | 20 | 77),
    };
    let mut m = 1.;
    let mut extra = vec![];
    let mut add = |id, col| m *= factor(rank(w, id, col));
    match b {
        1 => {
            if !matches!(owner, 11 | 17) {
                add(91, 1);
            }
            if owner == 107 && key == "attack1" && w.actor().weapon == "light" {
                // Clash's four-hit scale is separate from State of Incorporeity.
                // In 7142, 63% times column 20 of Lv7 112 gives 0.831599951.
                let clash = record(r.key.profession().skill(107));
                extra.push(field(clash, 4) as f32 * 0.01);
            }
            if owner == 109 && key == "attack1" && w.actor().weapon == "light" {
                // Both records use attack1 in 7142. The ethereal sword uses
                // its own percent instead of the body's light-sword penalty.
                let percent = if object == Some(109061806) && learned(w, 112) > 0 {
                    rank(w, 112, 15)
                } else {
                    100. + rank(w, 109, 6)
                };
                extra.push(percent as f32 * 0.01);
            }
            if advanced && learned(w, 112) > 0 {
                if matches!(owner, 107..=109) {
                    let col = match (w.actor().weapon.as_str(), owner, key) {
                        ("light", 107, _) => 20,
                        ("light", 108, "attack1") => 14,
                        ("light", 109, "attackn") => 15,
                        ("short", 107, "attack_soi_s1") => 1,
                        ("short", 107, "attack_soi_s2") => 2,
                        ("short", 107, "attack_soi_s_a") => 3,
                        ("short", 108, "attack_soi_s") => 4,
                        ("short", 109, _) => 16,
                        ("katana", 107, _) => 17,
                        ("katana", 108, "attack_soi_b") => 5,
                        ("katana", 109, "attackn2") => 6,
                        ("heavy", 107, "attack1") => 9,
                        ("heavy", 107, "attack2") => 10,
                        ("heavy", 107, "attack_soi_h") => 11,
                        ("heavy", 107, "attack_a") => 12,
                        ("heavy", 108, _) => 19,
                        ("heavy", 109, _) => 13,
                        ("blunt", 107, "attack_soi_b") => 7,
                        ("blunt", 108, "attack4") => 8,
                        ("blunt", 109, _) => 18,
                        _ => 0,
                    };
                    if col != 0 {
                        extra.push(rank(w, 112, col) as f32 * 0.01);
                    }
                } else {
                    add(112, 0);
                }
            }
            if matches!(owner, 9 | 86 | 97 | 98 | 245 | 258 | 113 | 114) {
                add(239, if owner == 9 { 45 } else { 44 });
            }
            if owner == 86 && matches!(key, "attack1" | "attack2" | "attack3") {
                // Tempest reads its own column 6 before the ring is registered.
                // This is the final percent scale on all three keys (1.10 at
                // level 14), separate from the 112/239 modifier vector.
                extra.push(1. + rank(w, 86, 6) as f32 * 0.01);
            }
            if learned(w, 239) > 0 {
                let hidden = match (id, key) {
                    (68, "attack_sol") => Some((13, 14, 100.)),
                    (72, "attack_sol") => Some((14, 17, 100.)),
                    (73, "attack1_sol") => Some((15, 20, 100.)),
                    (73, "attack2_sol") => Some((16, 21, 100.)),
                    (73, "attack6_sol") => Some((38, 31, 100.)),
                    (235, "attack_sol") => Some((17, 26, 100.)),
                    _ => None,
                };
                if let Some((col, index, unit)) = hidden {
                    let base = record(r.key.profession().skill(239));
                    let val = (rank(w, 239, col) + field(base, index)) as f32;
                    extra.push(
                        if matches!((id, key), (72, "attack_sol") | (73, "attack2_sol")) {
                            val / unit
                        } else {
                            val * (1. / unit)
                        },
                    );
                }
            }
            add(261, 0);
            if w.actor().weapon == "short" {
                let (lv, col) = match id {
                    46 => (3, if key == "attack2" { 15 } else { 14 }),
                    8 => (1, 18),
                    68 => (6, 20),
                    72 => (9, 22),
                    _ => (u32::MAX, 0),
                };
                if learned(w, 12) >= lv {
                    add(12, col);
                }
            }
            if id != 31 && (r.key.id != 38 || w.has("overdrive")) {
                add(38, 4);
            }
            if w.has("force") && matches!(id, 107..=109) {
                add(110, (id - 107) as usize);
            }
            if matches!(id, 72 | 235 | 258) {
                extra.insert(0, factor(550.));
            }
        }
        2 => {
            add(25, 2);
            add(89, 3);
            if matches!(
                owner,
                174 | 5
                    | 77
                    | 18
                    | 111
                    | 36
                    | 44
                    | 75
                    | 263
                    | 60
                    | 82
                    | 87
                    | 96
                    | 240
                    | 242
                    | 262
                    | 264
                    | 267
                    | 342
                    | 343
            ) {
                add(244, 8);
            }
            if advanced {
                add(341, 0);
            }
            if id == 5 && matches!(key, "drivek" | "drives" | "driveb") {
                extra.push(1. + rank(w, 6, 0) as f32 * 0.01);
            }
            if id == 5 && key == "awakeattack" && learned(w, 6) > 0 {
                extra.push(1. + rank(w, 5, 2) as f32 * 0.01);
            }
        }
        3 => {
            let blood = matches!(
                owner,
                174 | 65
                    | 64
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
                    | 318
                    | 238
                    | 339
                    | 345
            );
            add(19, 18);
            if blood {
                add(233, 16);
            }
            if advanced {
                add(340, 0);
            }
            if blood && w.has("frenzy") {
                add(76, 25);
            }
            if w.has("derange") {
                add(40, 7);
            }
            if blood && w.has("thirst") {
                add(23, 18);
            }
        }
        4 => {
            if advanced && !w.flag("pvp") && w.has("brand") {
                add(47, 16);
            }
            if matches!(
                owner,
                2 | 50
                    | 32
                    | 21
                    | 52
                    | 22
                    | 62
                    | 57
                    | 74
                    | 88
                    | 100
                    | 99
                    | 230
                    | 234
                    | 241
                    | 243
                    | 335
                    | 338
            ) {
                add(92, 4);
            }
            if matches!(owner, 174 | 58 | 20) {
                add(92, 6);
            }
            add(230, 24);
            if advanced {
                add(334, 0);
            }
            if w.has("mind") {
                add(53, 4);
            }
            if w.has("wave") {
                add(52, 6);
            }
            if id == 50 && key.eq_ignore_ascii_case("chargeattack") {
                extra.push(1. + rank(w, 51, 0) as f32 * 0.01);
            }
        }
        5 if advanced => {
            add(296, 0);
            add(300, 0);
            if !matches!(owner, 17 | 287) {
                add(336, 0);
            }
            if w.has("binity") {
                add(290, 0);
            }
        }
        _ => {}
    }
    if learned(w, [0, 112, 341, 340, 334, 336][b as usize]) == 0 {
        if advanced && !(b == 1 && owner == 31) {
            if b != 5 || !matches!(owner, 5 | 8 | 16 | 31 | 65 | 58 | 64 | 20 | 77) {
                add(318 + b, 0);
            }
            add(328 + b, 0);
        }
        let options = [
            [0; 3],
            [86, 245, 114],
            [87, 242, 343],
            [85, 238, 345],
            [88, 243, 338],
            [297, 303, 344],
        ];
        if r.key.id == 323 + b
            && r.variant >= 2
            && options[b as usize].get((r.variant - 2) as usize) == Some(&owner)
            && (owner != 88 || key == "finish")
        {
            add(323 + b, 0);
        }
    }
    if b != 1 {
        let linked: &[(u32, f64)] = match id {
            57 => &[(234, -330.)],
            283 => &[(292, -250.), (295, -110.)],
            _ => &[],
        };
        for &(key, value) in linked {
            if learned(w, key) > 0 {
                let v = if r.key.id == key {
                    r.variant
                } else {
                    record(r.key.profession().skill(key)).controls().selected
                };
                if v == 2 {
                    extra.push(factor(value));
                }
            }
        }
        let minor = matches!(
            id,
            2 | 8
                | 20
                | 21
                | 24
                | 31
                | 32
                | 36
                | 50
                | 64
                | 77
                | 111
                | 282
                | 283
                | 284
                | 287
                | 288
                | 291
                | 346
                | 347
        );
        match reinforcement(w, id) {
            1 => extra.push(factor(if minor { 600. } else { 550. })),
            2 => extra.push(factor(if minor { 430. } else { 380. })),
            _ => {}
        }
    }
    (m, extra, basic)
}
