//! Pre-refactor limits. Keep historical claims and positive tests separate.
//! New coverage is measured by executing the profession-specific scenarios.
use dnf_skills::{SkillKey, six_profession_catalog};
use std::collections::BTreeSet;

#[test]
fn legacy_prototypes_and_unverified_reuse_are_accounted_for_by_full_key() {
    let mut tested = BTreeSet::new();
    let mut unverified = BTreeSet::new();
    for id in [1, 5, 8, 11, 16, 17, 20, 46, 64, 65, 77, 169, 175, 190] {
        tested.insert(SkillKey::new(0, 2, id));
    }
    for id in [1, 5, 46] {
        tested.insert(SkillKey::new(1, 2, id));
    }
    for branch in 3..=5 {
        for id in [1, 8, 11, 20, 46, 64, 65, 169, 175, 190] {
            if branch != 5 || id != 11 {
                unverified.insert(SkillKey::new(0, branch, id));
            }
        }
    }
    assert_eq!((tested.len(), unverified.len()), (17, 29));
    let catalog = six_profession_catalog();
    assert!(tested.is_disjoint(&unverified));
    for key in tested.union(&unverified) {
        let record = catalog.find(*key).unwrap();
        assert_eq!(record.kind, dnf_skills::SkillKind::Active);
        if key.job == 0 {
            assert!(record.scenario_count() > 0);
        }
    }
    assert!(catalog.find(SkillKey::new(0, 5, 11)).is_none());
}
