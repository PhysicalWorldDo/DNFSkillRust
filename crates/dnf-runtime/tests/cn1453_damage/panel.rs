use super::*;

#[test]
fn awakening_panels_keep_each_group_and_its_own_hit_divisor() {
    // kf189-307p3 and kh206-313p4, CN 7142. The 313 aggressive
    // tooltip combines one opening strike and ten equal object hits.
    let s = start(scene(307, 0));
    for (id, key, pct, count) in [
        (307, "attack1", 27105, 1),
        (307, "attack2", 40658, 2),
        (307, "attack3", 54211, 3),
        (307, "finish", 271055, 1),
        (313, "attack1", 11352, 20),
        (313, "attack2", 37839, 1),
        (313, "attack3", 52974, 1),
        (313, "attack4", 60542, 1),
        (313, "attack5", 378386, 1),
        (313, "AggressiveAttack1", 22703, 1),
        (313, "AggressiveAttack2", 22703, 10),
        (313, "AggressiveAttack3", 52974, 1),
        (313, "AggressiveAttack4", 60542, 1),
        (313, "AggressiveAttack5", 15135, 1),
        (313, "AggressiveAttack6", 378386, 1),
    ] {
        assert_eq!(
            s.infighter_panel_attack(SkillKey::new(14, 5, id), 0, key),
            Some((pct, count)),
            "{id} {key}"
        );
    }
}

#[test]
fn low_rank_panels_distinguish_base_damage_mastery_and_equipment() {
    let s = start(scene(302, 0));
    // ke188-286, ke188-287p2, ke188-290p2, ke188-291p2,
    // kd187-292, ki187-293p1, kc187-294 and kc187-295. Mastery
    // affects combat, but the two applicable tooltips omit its factor.
    for (id, key, percent, count) in [
        (286, "attack1", 14466, 1),
        (286, "attack2", 21699, 1),
        (287, "attack", 458, 1),
        (290, "attack", 13761, 3),
        (291, "attack1", 11752, 1),
        (291, "attack2", 17629, 1),
        (291, "attack3", 29381, 1),
        (292, "attack1", 670, 1),
        (292, "attack2", 1006, 1),
        (292, "attack3", 1676, 1),
        (293, "attack", 46552, 1),
        (294, "attack", 72840, 1),
        (295, "attack1", 14727, 1),
        (295, "attack2", 22091, 1),
        (295, "attack3", 36818, 1),
    ] {
        assert_eq!(
            s.infighter_panel_attack(SkillKey::new(14, 5, id), 0, key),
            Some((percent, count)),
            "{id} {key}"
        );
    }
    assert_eq!(
        s.infighter_panel_attack(SkillKey::new(14, 5, 288), 0, "attack"),
        None
    );
    let mut unprepared = scene(290, 0);
    unprepared.options["prepared"] = false.into();
    assert_eq!(
        start(unprepared).infighter_panel_attack(SkillKey::new(14, 5, 290), 0, "attack"),
        Some((13552, 3))
    );
}

#[test]
fn screw_straight_keeps_the_resident_rank_and_applies_the_equipped_point_once() {
    // CN 7142 window_begin resident_level=56; ke188-290 shows
    // 57 (56+1), 104 MP. Explicit rank controls bypass the bonus.
    let screw = SkillKey::new(14, 5, 290);
    let record = dnf_catalog::six_profession_catalog().find(screw).unwrap();
    assert_eq!(
        (record.level, record.manifest["live"][0]["level"].as_u64()),
        (56, Some(56))
    );
    for (id, ready, other, direct, expected, cost) in [
        (290, true, None, None, 57, 104),
        (290, false, None, None, 56, 103),
        (290, true, None, Some(56), 56, 103),
        (290, true, Some(56), None, 56, 103),
        (290, true, Some(56), Some(57), 57, 104),
        (302, true, None, None, 57, 104),
        (302, false, None, None, 56, 103),
        (302, true, Some(56), None, 56, 103),
    ] {
        let mut case = scene(id, 0);
        case.options["prepared"] = ready.into();
        if let Some(rank) = other {
            case.options["passives"] = json!({"290":rank});
        }
        if let Some(rank) = direct {
            case.options["level"] = json!(rank);
        }
        let mut s = start(case);
        if id != 290 {
            assert!(s.select(screw, 0));
        }
        assert_eq!(s.world().selection().level, expected);
        let mp = s.world().actor().mp;
        assert!(s.press_skill(screw, 0));
        assert_eq!(mp - s.world().actor().mp, cost);
        s.reset();
        assert_eq!(s.world().actor().passives[&290], expected);
    }
}

#[test]
fn panel_and_equipped_shortcuts_match_the_same_captured_7142_tree() {
    // CN 56.8.12.0 / PID 23016. panel*.png shows the base form, bar*.png
    // the equipped VP. The tooltip merges both 6976% portions of 302.
    let s = start(scene(305, 2));
    for (id, vp, key, percent, count) in [
        (302, 0, "attack1", 6976, 1),
        (302, 0, "attack2", 6976, 6),
        (302, 0, "attack3", 90691, 1),
        // ui8k-302p4, ui8k-303p4 and ui8k-312p4.
        (302, 1, "attack1", 6976, 1),
        (302, 1, "attack2", 6976, 2),
        (302, 1, "attack3", 48833, 1),
        // ui9k-302/303/304/308/311p4. The tooltip shows one line
        // per punch and its travelling wind, not two damage writes.
        (302, 2, "attack1", 13952, 3),
        (302, 2, "attack2", 13952, 3),
        (302, 2, "attack3", 18603, 3),
        (302, 2, "attack4", 13952, 3),
        (302, 2, "attack5", 13952, 3),
        (302, 2, "attack6", 18603, 3),
        (303, 0, "attack1", 21638, 4),
        (303, 0, "attack2", 129828, 1),
        (303, 1, "attack1", 54095, 4),
        (303, 2, "attack1", 21638, 4),
        (303, 2, "attack2", 129828, 1),
        (304, 0, "attack1", 43181, 1),
        (304, 0, "attack2", 64771, 1),
        (304, 0, "attack3", 107952, 1),
        (304, 1, "attack1", 43181, 1),
        (304, 1, "attack2", 64771, 1),
        (304, 1, "attack3", 107952, 1),
        (304, 2, "attack1", 43181, 1),
        (304, 2, "attack2", 64771, 1),
        (304, 2, "attack3", 107952, 1),
        (305, 0, "attack", 540248, 1),
        (305, 1, "attack", 540248, 1),
        (305, 2, "attack", 540248, 1),
        (308, 0, "attack", 18292, 10),
        (308, 0, "finish", 121945, 1),
        (308, 1, "attack", 18292, 10),
        (308, 1, "finish", 121945, 1),
        (308, 2, "vpAttack1", 30486, 5),
        (308, 2, "vpAttack2", 30486, 5),
        (309, 0, "attack1", 204590, 1),
        (309, 0, "attack2", 306885, 1),
        (309, 0, "aggressive", 511475, 1),
        (309, 1, "aggressive", 511475, 1),
        (309, 2, "attack2", 255737, 1),
        (309, 2, "aggressive", 255737, 1),
        (311, 0, "attack1", 167888, 1),
        (311, 0, "attack2", 251832, 1),
        (311, 0, "attack3", 419719, 1),
        (311, 1, "attack2", 251832, 1),
        (311, 1, "attack3", 587607, 1),
        (311, 2, "attack1", 167888, 1),
        (311, 2, "attack2", 251832, 1),
        (311, 2, "attack3", 419719, 1),
        (312, 0, "attack1", 80493, 1),
        (312, 0, "attack2", 40246, 1),
        (312, 0, "attack3", 684188, 1),
        (312, 1, "attack1", 80493, 1),
        (312, 1, "attack2", 40246, 1),
        (312, 1, "attack3", 684188, 1),
        (312, 2, "attack3", 804927, 1),
        (315, 0, "attack", 182389, 3),
        (316, 0, "attack1", 2986, 5),
        (316, 0, "attack2", 1044976, 1),
        (316, 0, "attack3", 86584, 5),
    ] {
        assert_eq!(
            s.infighter_panel_attack(SkillKey::new(14, 5, id), vp, key),
            Some((percent, count)),
            "{id} VP{vp} {key}"
        );
    }
}

#[test]
fn equipped_vp_changes_the_related_tooltip_before_display_rounding() {
    // ui8k-297p2 without 309 VP2, kc187-298 (Holy Hammer) and
    // kh206-297p2 with it. Merely inspecting the VP does not equip it.
    let fist = SkillKey::new(14, 5, 309);
    let mut s = start(scene(302, 0));
    let shown = |s: &Session, id| s.infighter_panel_attack(SkillKey::new(14, 5, id), 0, "attack");
    assert_eq!(shown(&s, 297), Some((121928, 1)));
    assert_eq!(
        s.infighter_panel_attack(fist, 2, "attack2"),
        Some((255737, 1))
    );
    assert_eq!(shown(&s, 297), Some((121928, 1)));
    s.configure_variants([(fist, 2)]).unwrap();
    assert_eq!(shown(&s, 297), Some((87057, 1)));
    assert_eq!(shown(&s, 294), Some((72840, 1)));
    s.configure_variants([(fist, 1)]).unwrap();
    assert_eq!(shown(&s, 297), Some((121928, 1)));
    // ui9k-294p4, ui9k-298p3, ui9k-301p3. Only Body Blow changes
    // in the equipped panel, even when no follow-up has been cast.
    let combo = SkillKey::new(14, 5, 304);
    s.configure_variants([(combo, 2)]).unwrap();
    assert_eq!(shown(&s, 294), Some((60676, 1)));
    assert_eq!(shown(&s, 298), Some((20115, 4)));
    assert_eq!(
        s.infighter_panel_attack(SkillKey::new(14, 5, 301), 0, "attack3"),
        Some((50062, 1))
    );
    s.configure_variants([(combo, 0)]).unwrap();
    assert_eq!(shown(&s, 294), Some((72840, 1)));
    let mut disabled = scene(302, 0);
    disabled.options["passives"] = json!({"309":0});
    disabled.options["variants"] = json!({"309":2});
    assert_eq!(shown(&start(disabled), 297), Some((121928, 1)));
}

#[test]
fn the_panel_uses_real_level_and_slot_but_no_actor_or_target_multipliers() {
    let impact = SkillKey::new(14, 5, 312);
    let mut bare = controlled(312, 0);
    let raw = play(bare.clone());
    assert_eq!(
        raw.infighter_panel_attack(impact, 0, "attack1"),
        Some((19060, 1))
    );
    // Display rounding must never feed a rounded panel number back into combat.
    assert_eq!(strikes(&raw)[0].3, 19059);
    bare.options["intension"] = 2.into();
    bare.options["passives"]["284"] = 10.into();
    bare.options["passives"]["306"] = 23.into();
    bare.options["passives"]["310"] = 14.into();
    bare.options["passives"]["314"] = 7.into();
    bare.options["prepared"] = true.into();
    bare.options["criticalChance"] = 1.into();
    let boosted = play(bare);
    let part = (190597.0_f32 * 0.1 * 1.38).round() as i64;
    assert_eq!(
        boosted.infighter_panel_attack(impact, 0, "attack1"),
        Some((part, 1))
    );
    assert!(strikes(&boosted)[0].3 > part);
    assert_eq!(boosted.infighter_panel_attack(impact, 2, "attack1"), None);
    assert_eq!(boosted.infighter_panel_attack(impact, 3, "attack3"), None);
    assert_eq!(boosted.infighter_panel_attack(impact, 0, "unknown"), None);
    let other = SkillKey::new(0, 2, 44);
    assert_eq!(boosted.infighter_panel_attack(other, 0, "attack1"), None);
    let ghost = start(Scenario::new(other, 0).unwrap());
    assert_eq!(ghost.infighter_panel_attack(impact, 0, "attack1"), None);
}
