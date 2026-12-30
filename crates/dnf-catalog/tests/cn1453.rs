use dnf_catalog::{SkillKey, SkillKind, six_profession_catalog};
use serde_json::json;

#[test]
fn trial_passives_retain_learned_levels_and_growth_without_cast_routes() {
    let catalog = six_profession_catalog();
    let profession = catalog.profession(14, 5).unwrap();
    let mut learned = profession
        .skills
        .iter()
        .filter(|s| s.kind == SkillKind::Passive && s.level > 0)
        .map(|s| (s.skill, s.level))
        .collect::<Vec<_>>();
    learned.sort_unstable();
    assert_eq!(
        learned,
        [
            (170, 1),
            (174, 1),
            (284, 10),
            (285, 1),
            (289, 1),
            (296, 10),
            (306, 23),
            (310, 14),
            (314, 7)
        ]
    );
    for (id, expected) in [
        (284, json!([150])),
        (285, json!([100, 100, 100, -100])),
        (296, json!([100, 1000, 250])),
        (306, json!([420, 480])),
        (310, json!([500])),
        (314, json!([320])),
    ] {
        let s = catalog.find(SkillKey::new(14, 5, id)).unwrap();
        let rows = s.manifest["levelRows"].as_array().unwrap();
        assert_eq!(rows.len(), s.maximum as usize);
        assert_eq!(rows[s.level as usize - 1], expected);
        assert_eq!(s.manifest["route"], "passive");
        assert!(s.manifest.get("live").is_none());
        assert!(s.icon.0.starts_with("cn/"));
    }
    // Basic Training uses a shared icon. Its implicit learned rank is
    // distinct from the character level used to look up basic attacks.
    let basic = catalog.find(SkillKey::new(14, 5, 174)).unwrap();
    assert_eq!(basic.manifest["route"], "passive");
    assert_eq!(basic.manifest["preset"], "implicit");
    assert!(basic.manifest.get("live").is_none());
    assert_eq!(basic.icon.0, "character/common/skillicon.img");
    let growth = basic.manifest["levelRows"].as_array().unwrap();
    assert_eq!(growth.len(), 200);
    assert_eq!(growth[114], json!([16047, 16047, 16047]));
    let tension = catalog.find(SkillKey::new(14, 5, 285)).unwrap();
    assert_eq!(tension.manifest["static"][8], 5000);
    let recovery = catalog.find(SkillKey::new(14, 5, 310)).unwrap();
    assert_eq!(recovery.manifest["static"], json!([3000, 200]));
}
