//! A registration in the native log and an ANI draw command can describe
//! the very same instance. Never suppress a whole motion or sibling layer.
use super::{Layer, Phase};
use dnf_catalog::SkillKey;
use dnf_sim::rule::{ObjectDrawRule, Spawn};
use serde::Deserialize;

const PARENT: &str = "passiveobject/character/thief/animation/verticalspiralex/exp_dodge.ani";
const BOTTOM: &str = "passiveobject/character/thief/animation/verticalspiralex/bottom_broken.ani";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DrawRule {
    parent: String,
    frame: i32,
    rule: i32,
    index: usize,
}

pub(super) fn valid(key: SkillKey, phase: &Phase) -> bool {
    if phase.fx.iter().any(|l| l.replaces_draw.is_some()) {
        return false;
    }
    for obj in &phase.objects {
        let mut replacements = obj
            .fx
            .iter()
            .filter_map(|l| l.replaces_draw.as_ref().map(|s| (l, s)));
        let Some((fx, rule)) = replacements.next() else {
            continue;
        };
        if key != SkillKey::new(6, 1, 75)
            || obj.id != 26129
            || obj.layer.motion != PARENT
            || rule.parent != PARENT
            || (rule.frame, rule.rule, rule.index) != (0, 2, 2)
            || fx.motion != BOTTOM
            || fx.follow
            || fx.target
            || fx.on_hit
            || fx.reverse
            || fx.pos != [0.; 3]
            || fx.depth != Some(1)
            || fx.rate != Some(100.)
            || !fx.ms.is_some_and(|ms| ms.is_finite() && ms > 0.)
            || !obj.layer.ms.is_some_and(|ms| fx.at >= 0. && fx.at < ms)
            || replacements.next().is_some()
        {
            return false;
        }
    }
    true
}

pub(super) fn bind(obj: &mut Spawn, first: usize, fx: &[Layer]) {
    for (i, layer) in fx.iter().filter(|l| !l.on_hit).enumerate() {
        if let Some(rule) = &layer.replaces_draw {
            // The simulator checks the original command, including its
            // arguments and the loaded template slot, again at draw time.
            obj.replace_draw_only_object(
                first + i,
                ObjectDrawRule {
                    object: 26129,
                    parent: &rule.parent,
                    frame: rule.frame,
                    slot: rule.index,
                    child: &layer.motion,
                    args: [0., 0., -1000.],
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_a_single_emitted_layer_can_replace_its_exact_template() {
        let key = SkillKey::new(6, 1, 75);
        let layer = json!({"motion":BOTTOM,"at":0.55,"ms":1046,"depth":1,"rate":100,
            "replaces_draw":{"parent":PARENT,"frame":0,"index":2,"rule":2}});
        let mut value = json!({"motion":"spin.ani","objects":[
            {"id":26129,"motion":PARENT,"ms":803,"fx":[layer.clone()]}]});
        let parse = |x: &serde_json::Value| serde_json::from_value::<Phase>(x.clone()).unwrap();
        assert!(valid(key, &parse(&value)));
        assert!(!valid(SkillKey::new(6, 2, 75), &parse(&value)));
        for (field, bad) in [
            ("index", json!(1)),
            ("parent", json!(BOTTOM)),
            ("frame", json!(1)),
            ("rule", json!(0)),
        ] {
            let mut wrong = value.clone();
            wrong["objects"][0]["fx"][0]["replaces_draw"][field] = bad;
            assert!(!valid(key, &parse(&wrong)));
        }
        value["objects"][0]["fx"][0]["on_hit"] = json!(true);
        assert!(!valid(key, &parse(&value)));
        value["objects"][0]["fx"] = json!([layer.clone(), layer]);
        assert!(!valid(key, &parse(&value)));
        value["objects"][0]["fx"][1]
            .as_object_mut()
            .unwrap()
            .remove("replaces_draw");
        assert!(valid(key, &parse(&value)));
    }
}
