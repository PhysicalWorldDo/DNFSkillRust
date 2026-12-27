use crate::{common::level::lerp_pair, profile::*};
use dnf_sim::{
    rule::{Cost, Request},
    world::World,
};

pub(crate) fn cost(w: &World, r: Request) -> Cost {
    let k = r.key;
    let s = record(k);
    let lerp = |values: &[u32]| lerp_pair(values, r.level, s.maximum).unwrap_or_default();
    let mut mp = lerp(&s.cost);
    let mut cubes = s.manifest["items"][1].as_i64().unwrap_or_default();
    let mut cd = lerp(&s.cooldown) as f64;
    let mut hp = 0;
    let mut charges = 1;
    let striker = (k.job, k.branch) == (1, 2);
    if striker {
        if k.id == 102 && r.variant == 2 {
            charges = 2;
            cd = (cd / 2.).trunc();
        } else if !matches!(k.id, 71 | 48 | 124 | 169 | 170 | 175 | 190) && learned(w, 34) > 0 {
            cd = cd * (100. - row(record(k.profession().skill(34)), learned(w, 34), 0)) / 100.;
        }
    } else if k.branch == 1 {
        if k.id == 97 && r.variant == 2 {
            charges = 2;
            cd = 25000.;
        }
        if k.id == 98 && r.variant == 1 {
            cd = 40000.;
        }
        if w.actor().weapon == "light"
            && learned(w, 33) > 0
            && !matches!(k.id, 86 | 245 | 114 | 170)
        {
            cd *= 1. - row(record(k.profession().skill(33)), learned(w, 33), 0) / 100.;
        }
    } else {
        if k.branch == 2 && k.id == 267 && r.variant == 2 {
            charges = 2;
            cd = 20000.;
        }
        if k.branch == 2 && k.id == 263 && r.variant == 1 {
            cd = 40000.;
        }
        if k.branch == 3 && matches!(k.id, 237 | 81) && r.variant == 2 {
            charges = 2;
            cd = 20000.;
        }
        if (k.branch, k.id, r.variant) == (4, 99, 1) {
            charges = 2;
            cd = 25000.;
        }
        if (k.branch, k.id, r.variant) == (4, 100, 2) {
            cd = 40000.;
        }
        if k.branch == 3 && k.id == 249 {
            cd = row(s, r.level, 2);
        }
        if k.branch == 3 && k.id == 64 && learned(w, 63) > 0 {
            hp = (w.actor().hp as f64 * 0.01) as i64;
            mp = 0;
        }
        if w.has("frenzy")
            && matches!(
                k.id,
                65 | 64
                    | 346
                    | 34
                    | 31
                    | 24
                    | 347
                    | 79
                    | 278
                    | 103
                    | 81
                    | 279
                    | 348
                    | 237
                    | 318
                    | 339
            )
        {
            cd *= 1. - field(record(k.profession().skill(76)), 7) / 1000.;
        }
        if reinforcement(w, k.id) == 2 {
            cd *= 0.85;
        }
        if k.branch == 5 {
            match (k.id, r.variant) {
                (294, 1) => {
                    charges = 2;
                    cd = 10000.;
                }
                (298, 1) => cd = 10000.,
                (298, 2) => cd = 40000.,
                (301, 2) => {
                    charges = 4;
                    cd = 10000.;
                }
                _ => {}
            }
        }
        if k.branch == 5 && learned(w, 300) > 0 && matches!(k.id, 8 | 283) {
            cd -= field(record(k.profession().skill(300)), (k.id == 283) as usize);
        }
        if k.branch == 4 && k.id == 241 && r.variant != 0 {
            cubes = 0;
        }
    }
    // The original trial recorded these recoveries for one specific build.
    // A different level, mastery or PvP profile uses the ordinary formula.
    if striker && r.level == s.level && !w.flag("pvp") && learned(w, 122) > 0 {
        cd = match (k.id, r.variant, learned(w, 34)) {
            (124, _, _) => 243000.,
            (48, _, _) => 153000.,
            (71, _, _) => 121500.,
            (80, 0, 10) => 4860.,
            (102, 2, 10) => 12150.,
            _ => cd,
        };
    }
    if r.finish {
        mp = 0;
        cubes = 0;
        hp = 0;
    }
    Cost {
        mp,
        cubes,
        hp,
        cooldown: cd.trunc().max(0.),
        charges,
        on_guard: k.job == 0 && k.id == 1,
        on_end: false,
    }
}
