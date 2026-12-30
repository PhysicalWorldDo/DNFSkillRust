use super::*;

#[test]
fn infighter_manual_rooms_keep_the_catalog_clock_across_variants_and_restarts() {
    let root = resource_root();
    if !have_test_packs(&root) {
        return;
    }
    let key = SkillKey::new(14, 5, 309);
    let mut game = Practice::load(&root, key, 1).unwrap();
    let profession = six_profession_catalog()
        .professions
        .iter()
        .find(|p| (p.job, p.branch) == (14, 5))
        .unwrap();
    let mut checked = 0;
    for skill in profession
        .skills
        .iter()
        .filter(|s| s.kind == SkillKind::Active)
    {
        for variant in 0..skill.scenario_count() as u32 {
            let scene = Scenario::new(skill.key(), variant).unwrap();
            assert_eq!(scene.options["stepMs"], 4, "{}", skill.key());
            game.enter(skill.key(), variant, false).unwrap();
            assert_eq!(game.session.world().base_step(), 4.);
            assert!(game.session.world().active().is_none());
            checked += 1;
        }
    }
    assert!(checked >= 42);
    game.enter(key, 1, true).unwrap();
    assert_eq!(game.session.world().base_step(), 4.);
    game.restart(false).unwrap();
    game.session.advance(9996.);
    assert_eq!(game.session.world().var("infighterTension"), 4800.);
    game.session.advance(4.);
    assert_eq!(game.session.world().var("infighterTension"), 5000.);
    game.enter(BLOOD_SWORD_KEY, 0, false).unwrap();
    assert_eq!(game.session.world().base_step(), 19.5);
}

#[test]
fn infighter_bar_exposes_other_equipped_vps_to_shortcuts_and_guided_restarts() {
    let root = resource_root();
    if !have_test_packs(&root) {
        return;
    }
    let body = SkillKey::new(14, 5, 294);
    let combination = body.profession().skill(304);
    let crush = body.profession().skill(309);
    let mut game = Practice::load(&root, body, 0).unwrap();
    let mut bar = Bar::preset(body.profession());
    bar.bind(
        0,
        Binding {
            key: body,
            variant: 0,
        },
    );
    assert!(bar.bind(
        1,
        Binding {
            key: combination,
            variant: 2
        }
    ));
    assert!(bar.bind(
        2,
        Binding {
            key: crush,
            variant: 2
        }
    ));
    game.press(&bar, 0, Trigger::Mouse).unwrap();
    game.lift(Trigger::Mouse);
    assert_eq!(game.session.world().active().unwrap().skill(), 294);
    let variants = &game.session.world().actor().variants;
    assert_eq!((variants[&304], variants[&309]), (2, 2));
    assert!(bar.clear(2));
    game.enter(combination, 1, true).unwrap();
    game.sync_variants(&bar).unwrap();
    let variants = &game.session.world().actor().variants;
    assert_eq!((variants[&304], variants[&309]), (1, 0));
    game.enter(body, 0, false).unwrap();
    assert!(bar.clear(1));
    game.press(&bar, 0, Trigger::Mouse).unwrap();
    assert_eq!(game.session.world().actor().variants[&304], 0);
}

#[test]
fn infighter_damage_counts_real_writes_separately_from_contacts_and_restarts_cleanly() {
    let root = resource_root();
    if !have_test_packs(&root) {
        return;
    }
    let key = SkillKey::new(14, 5, 303);
    let mut game = Practice::load(&root, key, 0).unwrap();
    for choice in [2, 0] {
        game.target_type = choice;
        game.enter(key, 0, true).unwrap();
        assert_eq!((game.hits, game.net, game.damage.contacts), (0, 0, 0));
        assert!(!game.damage.active(0.));
        game.session.play_to(700.);
        let target = &game.session.world().targets()[0];
        let lost = target.start_hp - target.hp;
        if choice == 2 {
            assert_eq!(lost, 0);
        }
        game.consume(None, None);
        game.consume(None, None);
        assert_eq!((game.hits, game.damage.contacts), (5, 2));
        assert_eq!(game.net, lost);
        assert!(game.damage.active(game.session.world().now()));
        assert_eq!(
            game.contact_summary(),
            Some(format!("接触 2    命中 5    扣血 {lost}"))
        );
    }
}
