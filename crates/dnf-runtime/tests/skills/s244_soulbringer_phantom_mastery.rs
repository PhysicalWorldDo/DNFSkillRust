//! 7142 exposed Phantom Mastery at Lv14 (480) in the four-source vector.
//! Other ranks and both passive demos are Rust controls. Damage inputs
//! precede HP resolution on the locked bag.
use dnf_catalog::SkillKind;
use dnf_core::SkillKey;
use dnf_runtime::{Input, Scenario, Session};
use dnf_sim::{
    rule::{Request, Rules},
    world::EventKind,
};
use dnf_skills::registry::{REGISTRY, linked, registered};
use serde_json::json;

const MASTERY: SkillKey = SkillKey::new(0, 2, 244);
const SLASH: SkillKey = SkillKey::new(0, 2, 5);
const FLASH: SkillKey = SkillKey::new(0, 2, 60);
const CARRIERS: [(u32, u32); 6] = [(5, 0), (36, 0), (60, 0), (60, 1), (60, 2), (77, 0)];

fn scene(key: SkillKey, variant: u32) -> Scenario {
    let mut sc = Scenario::new(key, variant).unwrap();
    sc.options["targets"] =
        json!([{"x":713,"y":255,"z":0,"dir":1,"mode":"lock","hp":4675375616_i64}]);
    if key == FLASH {
        // The default VP1 demo starts with Ghost Whip. The recordings did not.
        sc.inputs = vec![Input::new(0., "A", true), Input::new(39., "A", false)];
        sc.options["prepared"] = true.into();
    }
    sc
}

#[test]
fn preset_keeps_the_four_recorded_sources_and_saya_divisor() {
    let mastery = registered(MASTERY).unwrap();
    assert_eq!(mastery.kind, SkillKind::Passive);
    assert_eq!(mastery.controls().tags.len(), 2);
    for variant in [0, 1] {
        assert_eq!(mastery.controls().demonstration(variant), Some(SLASH.id));
    }
    for (id, rank, column, value) in [
        (25, 11, 2_usize, 150),
        (89, 23, 3, 450),
        (244, 14, 8, 480),
        (341, 7, 0, 320),
    ] {
        let skill = registered(SkillKey::new(0, 2, id)).unwrap();
        assert_eq!(skill.level, rank);
        assert_eq!(
            skill.manifest["levelRows"][rank as usize - 1][column],
            value
        );
    }
    let saya = registered(SkillKey::new(0, 2, 36)).unwrap();
    let row = &saya.manifest["groups"][0]["multi"][0];
    assert_eq!(row[0], saya.manifest["damageKeys"][0]["key"]);
    assert_eq!(row[2], 20);
}

// Use the observed untruncated computation as the reference. Replace only
// 244's factor before the final -100 and integer conversion.
fn projected(observed: f64, value: u32) -> i64 {
    ((observed + 100.) * (1000. + f64::from(value)) / 1480. - 100.) as i64
}

fn check_group(s: &Session, r: Request, value: u32) {
    let (group, observed): (usize, &[(&str, f64)]) = match r.key.id {
        174 => (0, &[("attack", 4786.44238)]),
        5 => (
            3,
            &[("awakeattack", 92284.9219), ("awakedrive", 82253.4609)],
        ),
        36 => (0, &[("attack", 17999.0527)]),
        60 => (r.variant as usize, &[("attack", 388834.75)]),
        77 => (
            3,
            &[
                ("awakeattack1", 34241.082),
                ("awakeattack2", 38687.2891),
                ("awakeattack3", 54351.3828),
            ],
        ),
        _ => unreachable!(),
    };
    let data = &registered(r.key).unwrap().manifest;
    let row = &data["groups"][group];
    assert_eq!(row["group"], group);
    assert_eq!(row["selector"], r.variant);
    assert_eq!(row["weights"].as_object().unwrap().len(), observed.len());
    let expected: Vec<_> = observed
        .iter()
        .map(|&(key, raw)| {
            assert!(row["weights"].get(key).is_some());
            (key, projected(raw, value))
        })
        .collect();
    // Probe every declared key so a surviving pre-Crown group is visible.
    let actual: Vec<_> = data["damageKeys"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|desc| {
            let key = desc["name"].as_str().unwrap();
            let input = REGISTRY.damage_input(s.world(), r, key, 0.)?;
            assert!(input.power.is_none());
            Some((key, input.attack))
        })
        .collect();
    assert_eq!(actual, expected, "{r:?}, 244 column 8 = {value}");
}

#[test]
fn changing_only_mastery_scales_each_input_once_without_changing_groups() {
    let media = crate::media();
    let mastery = registered(MASTERY).unwrap();
    for (id, variant) in CARRIERS {
        let key = SkillKey::new(0, 2, id);
        let base = scene(key, variant);
        // Isolate the four sources. Explicit reinforcement has its own check below.
        assert!(base.options.get("intension").is_none());
        let preset = Session::new(media.clone(), base.clone()).unwrap();
        let levels = &preset.world().actor().passives;
        assert_eq!([25, 89, 244, 341].map(|i| levels[&i]), [11, 23, 14, 7]);
        assert_eq!(
            [174, 5, 36, 60, 77].map(|i| levels[&i]),
            [1, 59, 44, 38, 52]
        );

        for (rank, value) in [(14, 480), (0, 0), (13, 460), (15, 500)] {
            if rank > 0 {
                assert_eq!(mastery.manifest["levelRows"][rank as usize - 1][8], value);
            }
            let mut sc = base.clone();
            if rank != 14 {
                sc.options["passives"] = json!({"244":rank});
            }
            let s = Session::new(media.clone(), sc).unwrap();
            let w = s.world();
            let mut expected = levels.clone();
            expected.insert(MASTERY.id, rank);
            assert_eq!(w.actor().passives, expected);
            let p = w.targets()[0].pose;
            assert_eq!((p.x, p.y, p.z), (713., 255., 0.));
            let selected = w.selection();
            assert_eq!((selected.key, selected.variant), (key, variant));
            assert_eq!(selected.level, levels[&id]);
            check_group(&s, selected, value);
            // 174 was nested in each carrier's computation, not a separate cast.
            check_group(&s, linked(w, 174, Some(0)).unwrap(), value);
            assert!(s.report().begin.is_empty());
        }
    }
}

#[test]
fn selected_flash_with_recorded_intension_matches_the_native_attack() {
    let media = crate::media();
    let selected_attacks = |manual: Option<u32>| {
        [0, 1, 2].map(|variant| {
            let mut sc = scene(FLASH, variant);
            assert!(sc.options.get("intension").is_none());
            if let Some(value) = manual {
                sc.options["intension"] = value.into();
            }
            let s = Session::new(media.clone(), sc).unwrap();
            let w = s.world();
            let r = w.selection();
            assert_eq!((r.key, r.variant, r.level), (FLASH, variant, 38));
            assert!(!r.linked);
            assert_eq!(w.actor().passives[&MASTERY.id], 14);

            // A manual choice on Flash must leave its nested 174 input alone.
            let basic = linked(w, 174, Some(0)).unwrap();
            assert_eq!(
                REGISTRY
                    .damage_input(w, basic, "attack", 0.)
                    .unwrap()
                    .attack,
                4786
            );
            REGISTRY.damage_input(w, r, "attack", 0.).unwrap().attack
        })
    };

    // For Lv14 mastery, 7142 variation.selector = 2 left 388934.75 unchanged
    // on all three Flash VPs. After the -100 offset, raw_6 was 388834.
    assert_eq!(selected_attacks(None), [388834; 3]);

    // Manual reinforcement is a Rust practice control. The recordings do
    // not establish a native toggle or a general selector conversion.
    assert_eq!(selected_attacks(Some(0)), [388834; 3]);
    assert_eq!(selected_attacks(Some(2)), [536629; 3]);

    // Conversely, selecting Ghost Slash must keep its manual choice off Flash.
    let mut sc = scene(SLASH, 0);
    sc.options["intension"] = 2.into();
    let s = Session::new(media, sc).unwrap();
    let w = s.world();
    assert_eq!(w.selection().key, SLASH);
    assert_eq!(w.actor().passives[&MASTERY.id], 14);
    let linked_attacks = [0, 1, 2].map(|variant| {
        let flash = linked(w, FLASH.id, Some(variant)).unwrap();
        assert!(flash.linked);
        assert_eq!(
            (flash.key, flash.variant, flash.level),
            (FLASH, variant, 38)
        );
        REGISTRY
            .damage_input(w, flash, "attack", 0.)
            .unwrap()
            .attack
    });
    assert_eq!(linked_attacks, [388834; 3]);
}

#[test]
fn triple_slash_does_not_receive_the_mastery_factor() {
    let media = crate::media();
    let base = scene(SkillKey::new(0, 2, 8), 0);
    let inputs = |rank: u32| {
        let mut sc = base.clone();
        sc.options["passives"] = json!({"244":rank});
        let s = Session::new(media.clone(), sc).unwrap();
        let w = s.world();
        assert_eq!(w.actor().passives[&MASTERY.id], rank);
        ["attack1", "attack2"].map(|key| {
            REGISTRY
                .damage_input(w, w.selection(), key, 0.)
                .unwrap()
                .attack
        })
    };
    let off = inputs(0);
    assert!(off.iter().all(|&n| n > 0));
    for rank in [13, 14, 15] {
        assert_eq!(inputs(rank), off, "244 Lv{rank}");
    }
}

#[test]
fn passive_buttons_do_nothing_and_both_demos_cast_ghost_slash() {
    let media = crate::media();
    for (variant, rank, body, drive) in [(0, 14, 92284, 82253), (1, 0, 62322, 55544)] {
        let mut s = Session::new(media.clone(), scene(MASTERY, variant)).unwrap();
        assert_eq!(s.world().actor().passives[&MASTERY.id], rank);
        let before = s.events().len();
        assert!(!s.press_skill(MASTERY, variant));
        assert_eq!(s.events().len(), before);
        assert!(!s.world().held("A") && s.world().last_cast().is_none());

        s.play_to(1000.);
        let report = s.report();
        assert!(report.refused.is_empty() && report.missing.is_empty());
        assert_eq!(report.begin, [(0., SLASH.id)]);
        let r = s.world().last_cast().unwrap().0;
        assert!(r.linked && r.key == SLASH && r.level == 59);
        assert_eq!(report.costs.len(), 1);
        assert!(s.world().ready_at(SLASH.id).is_some());
        assert_eq!(s.world().ready_at(MASTERY.id), None);
        let writes: Vec<_> = s
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Write {
                    key, damage_input, ..
                } => {
                    assert_eq!(e.skill, SLASH);
                    Some((key.as_str(), damage_input.unwrap().attack))
                }
                _ => None,
            })
            .collect();
        assert_eq!(writes, [("awakeattack", body), ("awakedrive", drive)]);
    }
}
