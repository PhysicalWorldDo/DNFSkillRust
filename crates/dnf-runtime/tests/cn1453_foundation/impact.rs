use super::*;

const BLUE: &str = "atwilloffist/atinfighterhiteffect_01.ani";
const RED: &str = "atwilloffist/atinfightertensionhiteffect_00.ani";

fn sparks(session: &Session, clip: &str) -> Vec<f64> {
    session
        .report()
        .effects
        .into_iter()
        .filter_map(|(t, motion)| motion.ends_with(clip).then_some(t))
        .collect()
}

#[test]
fn one_two_uses_the_hit_box_intersection_and_real_time_animation_per_contact() {
    // BAG191 and FAR196: although the second bag is 109 units farther,
    // the first spark moves only to the edge of the punch volume.
    for (distance, offset) in [(100., 100.5), (209., 158.)] {
        let mut scene = Scenario::new(SkillKey::new(14, 5, 286), 0).unwrap();
        scene.options["targets"] = json!([{"dx":distance,"mode":"lock"}]);
        let mut s = Session::new(MEDIA.clone(), scene).unwrap();
        let origin = s.world().actor().pose;
        s.play_to(72.);
        let fx = s
            .world()
            .effects()
            .iter()
            .find(|v| v.track.motion.clock.path.ends_with(BLUE))
            .expect("first impact");
        let t = &fx.track;
        assert_eq!(t.rate, 1.);
        assert_eq!(t.frame, 0);
        assert!((t.scale - 0.8).abs() < 0.001);
        assert_eq!(t.pose.x, origin.x + offset);
        assert_eq!(t.pose.y, origin.y);
        assert_eq!(t.pose.z, 66.5);
        s.play_to(119.);
        assert_eq!(
            s.world()
                .effects()
                .iter()
                .find(|v| v.track.motion.clock.path.ends_with(BLUE))
                .unwrap()
                .track
                .frame,
            1
        );
        s.play_to(750.);
        let r = s.report();
        assert!(r.missing.is_empty());
        assert_eq!(r.contacts.len(), 2);
        assert_eq!(r.objects.len(), 2);
        assert_eq!(
            sparks(&s, BLUE),
            r.contacts.iter().map(|v| v.0).collect::<Vec<_>>()
        );
        assert!(sparks(&s, RED).is_empty());
        assert!(
            s.world()
                .effects()
                .iter()
                .all(|v| !v.track.motion.clock.path.ends_with(BLUE))
        );
    }
}

#[test]
fn impact_requires_a_landed_attack_and_does_not_replace_an_unrelated_grab() {
    for (id, hit) in [
        (286, false),
        (287, false),
        (291, true),
        (292, false),
        (295, false),
    ] {
        let mut s = start(id, hit);
        s.play_to(900.);
        assert!(sparks(&s, BLUE).is_empty());
        assert!(sparks(&s, RED).is_empty());
    }
    let mut scene = Scenario::new(SkillKey::new(14, 5, 292), 0).unwrap();
    scene.options["targets"] = json!([{"dx":90},{"dx":100},{"dx":96,"mode":"immune"}]);
    let mut s = Session::new(MEDIA.clone(), scene).unwrap();
    s.play_to(60.);
    assert_eq!(sparks(&s, BLUE).len(), 2);
    assert_eq!(
        s.world()
            .effects()
            .iter()
            .filter(|fx| fx.track.motion.clock.path.ends_with(BLUE)
                && (fx.track.scale - 0.9).abs() < 0.001)
            .count(),
        2
    );
    s.play_to(1200.);
    assert_eq!(s.report().contacts.len(), 6);
    assert_eq!(sparks(&s, BLUE).len(), 6);
}

#[test]
fn the_installed_attack_selects_the_hit_palette_even_for_an_already_released_actor() {
    // RED231: Divine Crush uses a Tension ATK. RED237: the three Blow Shot
    // ATKs retain their blue WillOfFist hit while the same buff is active.
    for (id, red, blue) in [(297, 1, 0), (301, 0, 3)] {
        let mut key = Scenario::new(SkillKey::new(14, 5, id), 0).unwrap();
        key.inputs.clear();
        let skill = SkillKey::new(14, 5, id);
        let mut s = Session::new(MEDIA.clone(), key).unwrap();
        s.advance(36000.);
        assert!(s.world().flag("infighterAggressive"));
        assert!(s.press_skill(skill, 0));
        s.advance(1150.);
        assert_eq!(sparks(&s, RED).len(), red);
        assert_eq!(sparks(&s, BLUE).len(), blue);
    }
}

#[test]
fn accel_drive_emits_one_red_burst_per_object_contact_without_replaying_the_body() {
    let mut s = start(315, true);
    s.play_to(3600.);
    let r = s.report();
    assert!(r.missing.is_empty());
    assert_eq!(r.begin.len(), 1);
    assert_eq!(r.contacts.len(), 3);
    assert!(s.world().targets()[0].has_hit_effect);
    assert_eq!(
        sparks(&s, RED),
        r.contacts.iter().map(|r| r.0).collect::<Vec<_>>()
    );
    assert!(sparks(&s, BLUE).is_empty());
}

#[test]
fn delayed_impacts_follow_paid_hits_without_extra_contacts_or_death_echoes() {
    use dnf_sim::world::EventKind;

    // BAG191x03 and BAG219x01: the white centre lights again after the
    // original 60 ms cel. ICE201/202 and ICE238 disambiguate hit counts.
    for (id, groups, count) in [(290, 1, 3), (298, 2, 4)] {
        let mut scene = Scenario::new(SkillKey::new(14, 5, id), 0).unwrap();
        scene.options["targets"] = json!([
            {"dx":100,"mode":"lock"},
            {"dx":105,"mode":"bag","hp":1},
            {"dx":95,"mode":"immune"}
        ]);
        let mut s = Session::new(MEDIA.clone(), scene).unwrap();
        s.play_to(1100.);
        let paid: Vec<_> = s
            .events()
            .iter()
            .filter_map(|e| matches!(e.kind, EventKind::Write { .. }).then_some(e.time))
            .collect();
        assert_eq!(paid.len(), count + 1);
        assert_eq!(paid[0], paid[1]);
        assert_eq!(s.report().contacts.len(), 2 * groups);
        assert_eq!(s.world().targets()[1].hp, 0);
        assert_eq!(sparks(&s, BLUE), paid, "{id}");
        assert!(sparks(&s, RED).is_empty());
        assert!(s.report().missing.is_empty());
    }
}

#[test]
fn awakened_body_blow_draws_two_stationary_dust_groups_even_during_hit_stop() {
    // FAR195x01 and BAG191x06 have separate 50 ms and 60 ms MyWay
    // clocks. The first dust stays at takeoff, 167 or 40 units behind.
    for (dx, rank) in [(227, 1), (100, 1), (-227, 1), (100, 0)] {
        let mut scene = Scenario::new(SkillKey::new(14, 5, 294), 0).unwrap();
        scene.options["x"] = 600.into();
        scene.options["targets"] = json!([{"dx":dx,"mode":"lock"}]);
        scene.options["passives"] = json!({"314":rank});
        let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
        let start = s.world().actor().pose;
        s.play_to(84.);
        let (here, direction) = (s.world().actor().pose, i32::signum(dx));
        let mut groups = Vec::new();
        for fx in s.world().effects() {
            let t = &fx.track;
            let Some((_, name)) = t.motion.clock.path.split_once("atbodyblowlv95") else {
                continue;
            };
            let at = if name.starts_with("start") {
                start
            } else {
                here
            };
            assert_eq!((t.pose.x, t.pose.y, t.pose.z), (at.x, at.y, at.z));
            assert_eq!(t.pose.dir, direction);
            assert_eq!(t.rate, 1.);
            assert_eq!(t.frame, 1);
            groups.push(name);
        }
        groups.sort_unstable();
        if rank == 0 {
            assert!(groups.is_empty());
        } else {
            assert_eq!(
                groups,
                [
                    "endback_00.ani",
                    "endfront_04.ani",
                    "start_00.ani",
                    "start_02.ani"
                ]
            );
        }
        s.play_to(700.);
        assert!(s.report().missing.is_empty());
        assert!(
            s.world().effects().iter().all(|e| !e
                .track
                .motion
                .clock
                .path
                .contains("atbodyblowlv95"))
        );
    }
}

#[test]
fn grab_light_belongs_to_the_originating_fist_only_after_a_successful_pull() {
    const GRAB: &str = "atgrabblowgrabeffect_00.ani";
    for hit in [true, false] {
        let mut s = start(291, hit);
        s.play_to(440.);
        assert!(sparks(&s, GRAB).is_empty());
    }
    for dir in [1, -1] {
        let mut scene = Scenario::new(SkillKey::new(14, 5, 291), 0).unwrap();
        scene.options["x"] = 600.into();
        scene.options["dir"] = json!(dir);
        scene.options["targets"] = json!([{"body":"mechanicalGoblin","dx":100}]);
        let mut s = Session::new(MEDIA.clone(), scene).unwrap();
        let origin = s.world().actor().pose;
        s.play_to(58.);
        let t = &s
            .world()
            .effects()
            .iter()
            .find(|v| v.track.motion.clock.path.ends_with(GRAB))
            .expect("GOB201 spark")
            .track;
        assert_eq!(
            [t.pose.x, t.pose.y, t.pose.z],
            [origin.x, origin.y, origin.z]
        );
        assert_eq!(t.pose.dir, dir);
        assert_eq!(t.frame, 0);
        s.play_to(94.);
        assert_eq!(
            s.world()
                .effects()
                .iter()
                .find(|v| v.track.motion.clock.path.ends_with(GRAB))
                .unwrap()
                .track
                .frame,
            1
        );
        s.play_to(900.);
        assert_eq!(sparks(&s, GRAB).len(), 1);
        assert_eq!(s.report().contacts.len(), 3);
    }
}
