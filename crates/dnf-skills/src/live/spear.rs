//! Each of Dragon Spear's six independent target lists owns one contact
//! effect. A miss cannot shift the effects assigned to the later attacks.
use super::{Layer, Phase, Strike, after_hit};
use dnf_catalog::SkillKey;

const ADD_HIT: &str = "character/mage/effect/animation/dragonspear/addattack/addhit.ani";

pub(super) fn valid(key: SkillKey, phase: &Phase, stages: usize) -> bool {
    let indexed = |l: &&Layer| l.hit_index.is_some() || l.angle.is_some();
    let mut layers = phase.fx.iter().filter(indexed).peekable();
    if layers.peek().is_none() {
        return true;
    }
    key == SkillKey::new(3, 3, 69)
        && stages == 1
        && phase.motion == "character/mage/animation/dragonspearnew_body.ani"
        && phase.attacks.len() == 6
        && phase.attacks.iter().enumerate().all(|(i, a)| {
            a.slot == if i == 5 { "33" } else { "32" }
                && a.pulses.unwrap_or(1) == 1
                && layers.next().is_some_and(|l| {
                    l.hit_index == Some(i + 1)
                        && l.motion == ADD_HIT
                        && l.on_hit
                        && !l.target
                        && !l.follow
                        && !l.reverse
                        && l.depth == Some(1)
                        && l.rate == Some(198.)
                        && l.angle.is_some_and(f64::is_finite)
                        && l.scale.is_some_and(|v| v.is_finite() && v > 0.)
                        && l.ms.is_some_and(|v| v.is_finite() && v > 0.)
                        && l.pos.iter().all(|v| v.is_finite())
                })
        })
        && layers.next().is_none()
        && !phase
            .fx
            .iter()
            .any(|l| l.motion == ADD_HIT && l.hit_index.is_none())
}

pub(super) fn attach(strike: &mut Strike, fx: &[Layer], index: usize) {
    for layer in fx.iter().filter(|l| l.hit_index == Some(index + 1)) {
        after_hit(&mut strike.on_hit, layer.at, layer.draw(None));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live::{Command, on_hit_fx};
    use serde_json::json;

    fn phase() -> Phase {
        let attacks: Vec<_> = (1..=6)
            .map(|i| json!({"at":i,"slot":if i == 6 {"33"} else {"32"}}))
            .collect();
        let layers: Vec<_> = (1..=6)
            .map(|i| {
                json!({
                    "motion":ADD_HIT,"hit_index":i,"on_hit":true,"depth":1,
                    "ms":146,"rate":198,"scale":0.7,"angle":f64::from(i)*0.25
                })
            })
            .collect();
        serde_json::from_value(json!({
            "motion":"character/mage/animation/dragonspearnew_body.ani","attacks":attacks,"fx":layers
        })).unwrap()
    }

    #[test]
    fn only_the_matching_strike_emits_each_angle() {
        let p = phase();
        let mut shared = vec![];
        on_hit_fx(&p.fx, 0, &mut shared);
        assert!(shared.is_empty());
        for i in [2, 4, 5] {
            let mut s = Strike::new("32", "");
            attach(&mut s, &p.fx, i);
            assert!(matches!(&s.on_hit[..], [Command::Effect(fx)]
                if fx.name == ADD_HIT && fx.angle_rad == (i+1) as f64 * 0.25));
        }
    }

    #[test]
    fn indexes_cannot_cross_skills_or_originating_windows() {
        let key = SkillKey::new(3, 3, 69);
        let mut p = phase();
        assert!(valid(key, &p, 1));
        assert!(!valid(SkillKey::new(3, 3, 303), &p, 1));
        assert!(!valid(key, &p, 2));
        p.fx[1].hit_index = Some(1);
        assert!(!valid(key, &p, 1));
        p.fx[1].hit_index = Some(2);
        p.attacks[5].slot = "32".into();
        assert!(!valid(key, &p, 1));
        p.attacks[5].slot = "33".into();
        p.fx[2].angle = None;
        assert!(!valid(key, &p, 1));
        p.fx.clear();
        assert!(valid(key, &p, 1));
    }
}
