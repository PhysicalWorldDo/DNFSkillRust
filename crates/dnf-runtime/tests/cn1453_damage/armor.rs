use super::*;

fn hit(s: &mut Session) -> i64 {
    let hp = s.world().actor().hp;
    assert!(s.input("damage", true));
    s.input("damage", false);
    hp - s.world().actor().hp
}

#[test]
fn frame_armor_prevents_stagger_without_overriding_reduction_or_invulnerability() {
    for id in [302, 303, 304, 305, 308, 309, 311, 312] {
        for vp in 0..=2 {
            let mut s = start(controlled(id, vp));
            assert!(s.press_skill(s.scene().key, vp));
            s.input("A", false);
            s.advance(72.);
            let track = s.world().active().unwrap();
            assert!(track.stage.armor, "{id} VP{vp} {}", track.stage.motion);
            assert!(!s.world().has("superArmor"));
            let net = match (id, vp) {
                (303, 2) => 0,
                (305 | 308, 1) => 30,
                (312, 1) => 50,
                _ => 100,
            };
            assert_eq!(hit(&mut s), net, "{id} VP{vp}");
            assert_eq!(s.world().active().unwrap().skill(), id);
            assert!(!s.world().has("infighterHurt"));
        }
    }
}

#[test]
fn armor_uses_the_current_body_frame_without_stamping_a_permanent_buff() {
    let mut s = start(controlled(315, 0));
    assert!(s.press_skill(s.scene().key, 0));
    s.input("A", false);
    for wanted in [4, 5] {
        while s.world().now() < 2000. && s.world().active().unwrap().frame < wanted {
            s.advance(4.);
        }
        let track = s.world().active().unwrap();
        assert_eq!(track.frame, wanted);
        assert_eq!(track.stage.armor, wanted == 5);
        assert!(!s.world().has("superArmor"));
    }
    // The 1170 ms actor/object boundary was measured with 299 active.
    let mut scene = controlled(305, 0);
    scene.options["prepared"] = true.into();
    let mut s = start(scene);
    assert!(s.press_skill(s.scene().key, 0));
    s.input("A", false);
    for ms in [200., 300., 300.] {
        s.advance(ms);
        assert_eq!(hit(&mut s), 100);
        assert!(s.world().active().unwrap().stage.armor);
    }
    s.advance(370.);
    assert!(s.world().active().is_none());
    assert!(!s.world().objects().is_empty());
    assert_eq!(hit(&mut s), 100);
    assert!(s.world().has("infighterHurt"));
}

#[test]
fn lethal_incoming_damage_ends_armored_cast_before_the_dash() {
    let mut sc = controlled(305, 1);
    sc.options["hp"] = 30.into();
    let mut s = start(sc);
    assert!(s.press_skill(s.scene().key, 1));
    s.advance(200.);
    assert!(s.world().active().unwrap().stage.armor);
    assert_eq!(hit(&mut s), 30);
    assert_eq!(s.world().actor().hp, 0);
    assert!(s.world().active().is_none());
    s.advance(1200.);
    assert!(s.report().objects.is_empty());
    assert!(
        s.events()
            .iter()
            .any(|e| matches!(e.kind, EventKind::End { reason: "dead" }))
    );
    assert!(strikes(&s).is_empty());
}
