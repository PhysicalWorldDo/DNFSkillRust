use super::*;

// 7142 menu captures int107 and int108 have icons 35, 51 and 52 in the
// first column. Turn off 299 independently to isolate the three slots.
fn equipped(id: u32, vp: u32) -> Scenario {
    let mut scene = controlled(id, vp);
    scene.options["prepared"] = true.into();
    scene.options["passives"]["299"] = 0.into();
    scene
}

fn rates(s: &Session) -> Vec<i64> {
    strikes(s).iter().map(|hit| hit.3).collect()
}

#[test]
fn the_three_trial_slots_are_attached_to_skills_and_all_their_variants() {
    for (id, vp, base, shares) in [
        (311, 0, 178797., vec![0.2, 0.3, 0.5]),
        (311, 1, 178797., vec![0.3, 0.7]),
        // Each VP2 press issues one part, tested separately below.
        (311, 2, 178797., vec![0.2]),
        (312, 0, 190597., vec![0.1, 0.05, 0.85]),
        (312, 1, 190597., vec![0.1, 0.05, 0.85]),
        (312, 2, 190597., vec![1.0]),
    ] {
        let expect = |factor: f32| {
            shares
                .iter()
                .map(|&s| (base * s * factor) as i64)
                .collect::<Vec<_>>()
        };
        let mut setup = equipped(id, vp);
        let active = play(setup.clone());
        setup.options["intension"] = 0.into();
        let disabled = play(setup);
        assert_eq!(rates(&active), expect(1.55), "{id}/VP{vp}");
        assert_eq!(rates(&disabled), expect(1.), "{id}/VP{vp} disabled");
        assert_eq!(active.world().cooldown(id), disabled.world().cooldown(id));
        assert_eq!(active.world().actor().mp, disabled.world().actor().mp);
    }
}

#[test]
fn automatic_mass_pistol_uses_its_own_slot_not_the_cannons() {
    let mut setup = equipped(305, 2);
    setup.options["passives"]["300"] = 1.into();
    let preset = play(setup.clone());
    let expected =
        |cannon: f32, pistol: f32| vec![(118717. * cannon) as i64, (43883. * 2. * pistol) as i64];
    assert_eq!(rates(&preset), expected(1., 1.60));
    setup.options["intension"] = 0.into();
    assert_eq!(rates(&play(setup.clone())), expected(1., 1.));
    setup.options["intension"] = 1.into();
    assert_eq!(rates(&play(setup.clone())), expected(1.55, 1.));
    setup.options["intension"] = serde_json::Value::Null;
    setup.options["intensions"] = json!({"300":2,"305":3,"312":1});
    let mixed = play(setup);
    assert_eq!(rates(&mixed), expected(1.66, 1.43));
    for (id, ms) in [(300, 42500.), (305, 55000.)] {
        assert!((mixed.world().cooldown(id) + mixed.world().now() - ms).abs() <= 10.);
    }
}

#[test]
fn a_second_and_third_press_keep_the_equipped_breakthrough_across_selection_and_reset() {
    let mut s = start(equipped(311, 2));
    let k = s.scene().key;
    let expected = [(300, 1), (311, 1), (312, 1)].into();
    assert_eq!(s.world().actor().intensions, expected);
    s.play_to(150.);
    for _ in 0..2 {
        assert!(s.press_skill(k, 2));
        s.input("A", false);
        s.advance(400.);
    }
    s.advance(1800.);
    assert_eq!(
        rates(&s),
        [0.2_f32, 0.3, 0.5].map(|share| (178797. * share * 1.55) as i64)
    );
    assert!(s.select(SkillKey::new(14, 5, 312), 1));
    assert_eq!(s.world().actor().intensions, expected);
    s.reset();
    assert_eq!(s.world().actor().intensions, expected);
}

#[test]
fn explicit_slots_replace_the_preset_and_reject_invalid_owners_and_columns() {
    let mut config = equipped(312, 0);
    for slots in [
        json!({"300":1,"311":1,"312":1,"309":1}),
        json!({"316":1}),
        json!({"9999":1}),
        json!({"312":0}),
        json!({"311":4}),
        json!({"311":1.5}),
        json!([300, 311, 312]),
    ] {
        config.options["intensions"] = slots;
        assert!(Session::new(MEDIA.clone(), config.clone()).is_err());
    }
    config.options["intensions"] = json!({});
    assert!(start(config.clone()).world().actor().intensions.is_empty());
    config.options["intensions"] = json!({"312":3});
    config.options["intension"] = 1.into();
    assert!(Session::new(MEDIA.clone(), config).is_err());

    let mut bare = controlled(312, 0);
    assert!(start(bare.clone()).world().actor().intensions.is_empty());
    bare.options["intensions"] = json!({"312":3});
    assert_eq!(start(bare).world().actor().intensions, [(312, 3)].into());
    // Other professions retain the existing zero-based choice in World.
    let mut tomb = Scenario::new(SkillKey::new(0, 2, 44), 0).unwrap();
    tomb.options["intension"] = 2.into();
    let s = start(tomb);
    assert!(s.world().actor().intensions.is_empty());
    assert_eq!(s.world().var("intension"), 3.);
}
