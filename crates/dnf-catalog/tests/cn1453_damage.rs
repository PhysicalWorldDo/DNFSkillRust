use dnf_catalog::{SkillKey, six_profession_catalog};
use serde_json::Value;

/// AT Priest .skl [damage info], checked against the independent
/// [tool Attack List Item Data] rows of the same CN 56.8.12.0 scripts.
/// A group index is not a VP selector. Secondary keys are alternatives.
#[test]
fn cn_damage_tables_retain_group_selectors_and_per_cast_weights() {
    let mut totals = (0, 0);
    for (id, base, selectors) in [
        (294, 12628, &[0][..]),
        (297, 21909, &[0]),
        (298, 14458, &[0]),
        (300, 43883, &[0]),
        (301, 19032, &[0]),
        (302, 27585, &[0, 1, 2]),
        (303, 45519, &[0, 1]),
        (304, 45419, &[0, 1]),
        (305, 118717, &[0, 1, 2]),
        (308, 81533, &[0, 2]),
        (309, 158259, &[0, 1, 2]),
        (311, 178797, &[0, 1, 2]),
        (312, 190597, &[0, 1, 2]),
        (315, 271615, &[0]),
        (316, 880383, &[0]),
    ] {
        let skill = six_profession_catalog()
            .find(SkillKey::new(14, 5, id))
            .unwrap();
        let m = &skill.manifest;
        assert_eq!(m["base"], base);
        assert_eq!(m["growth"], if id == 316 { 5 } else { 2 });
        let keys = m["damageKeys"].as_array().unwrap();
        let groups = m["groups"].as_array().unwrap();
        assert_eq!(groups.len(), selectors.len(), "{id}");
        totals.0 += groups.len();
        for (index, g) in groups.iter().enumerate() {
            assert_eq!(g["group"], index);
            assert_eq!(g["selector"], selectors[index]);
            let weights = g["weights"].as_object().unwrap();
            totals.1 += weights.len();
            let secondary = g["sub"].as_array().map(Vec::as_slice).unwrap_or_default();
            let mut primary = 0.;
            for (key, weight) in weights {
                assert!(keys.iter().any(|k| k["name"] == key.as_str()));
                if !secondary.iter().any(|s| s == key.as_str()) {
                    primary += weight.as_f64().unwrap();
                }
            }
            let per_charge = matches!((id, selectors[index]), (302, 1) | (309, 2));
            let expected = if per_charge { 0.5 } else { 1. };
            assert!((primary - expected).abs() < 1e-6, "{id} group {index}");
            for hit in g["multi"].as_array().into_iter().flatten() {
                let slot = hit[0].as_u64().unwrap() as usize;
                assert_eq!(keys[slot]["key"], slot);
                assert!(weights.contains_key(keys[slot]["name"].as_str().unwrap()));
                assert!(matches!(
                    hit[1].as_str(),
                    Some("default" | "code" | "use object time")
                ));
                for v in [&hit[2], &hit[3]] {
                    assert!(matches!(v, Value::Number(n) if n.as_u64().unwrap() > 0));
                }
            }
        }
    }
    assert_eq!(totals, (28, 62));
}
