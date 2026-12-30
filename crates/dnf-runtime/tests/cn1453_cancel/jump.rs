use super::{json, start};

#[test]
fn hurricane_distinguishes_a_jump_finisher_from_a_down_jump_escape() {
    // Prior H + G in the paired samples account for 857 hundredths.
    // At 615 ms G has hit three times. Only plain C adds the finisher.
    for escape in [false, true] {
        let mut s = start(302, 0, false, json!({"310":0}));
        let x = s.initial_pose().x;
        s.advance(568.);
        if escape {
            assert!(s.input("down", true));
        }
        s.advance(47.);
        let mp = s.world().actor().mp;
        assert_eq!(s.report().hits.len(), 3);
        let paid = s.world().cooldown(302);
        assert!(s.input("jump", true));
        s.input("jump", false);
        s.input("down", false);
        assert_eq!(s.world().cooldown(302), paid);
        if escape {
            assert_eq!(s.world().active().unwrap().skill(), 170);
            assert!(s.world().has("invincible"));
            assert_eq!(s.world().cooldown(170), 40000.);
            assert_eq!(s.world().actor().mp, mp - 1);
        } else {
            s.advance(8.);
            assert_eq!(s.world().active().unwrap().index, 2);
            assert_eq!(s.world().cooldown(170), 0.);
            assert_eq!(s.world().actor().mp, mp);
        }
        s.advance(840.);
        let expected = if escape { 3 } else { 4 };
        assert_eq!(s.report().hits.len(), expected);
        assert_eq!(s.world().var("infighterTension"), expected as f64 * 40.);
        assert_eq!(s.world().actor().pose.x, x - if escape { 153. } else { 0. });
        assert!(s.world().active().is_none());
    }
}

#[test]
fn storm_fist_and_hurricane_vp_do_not_start_both_a_finisher_and_an_escape() {
    for (id, v) in [(302, 1), (302, 2), (308, 0), (308, 1), (308, 2)] {
        let mut s = start(id, v, false, json!({}));
        s.advance(188.);
        let writes = s.report().hits.len();
        assert!(s.input("down", true));
        assert!(s.input("jump", true));
        s.input("jump", false);
        s.input("down", false);
        assert_eq!(s.world().active().unwrap().skill(), 170);
        s.advance(1200.);
        assert!(s.world().active().is_none());
        assert_eq!(s.report().hits.len(), writes);
    }
}

#[test]
fn emergency_backstep_keeps_directional_travel_and_never_falls_through_to_a_finisher() {
    // K05-GDC600 (ordinary) and K08a-QDC600 (release). Only Hurricane
    // steers along the Y axis in the gap between down and C.
    for (id, released, down, jump) in [(302, false, 568.18, 615.29), (308, true, 585.4, 646.8)] {
        let other = if id == 302 { 308 } else { 302 };
        let mut s = start(id, 0, released, json!({}));
        let from = s.world().actor().pose;
        s.advance(down);
        assert!(s.input("down", true));
        s.advance(jump - down);
        let at = s.world().actor().pose;
        if id == 302 {
            assert!((at.y - from.y - 2.92).abs() < 1.);
        } else {
            assert_eq!(at.y, from.y);
        }
        let hits = s.report().hits.len();
        let mp = s.world().actor().mp;
        let paid = s.world().cooldown(id);
        assert!(s.input("jump", true));
        s.advance(60.);
        s.input("jump", false);
        s.input("down", false);
        assert_eq!(s.world().active().unwrap().skill(), 170);
        assert_eq!(s.world().actor().mp, mp - 1);
        s.advance(144.);
        assert!((s.world().actor().pose.z - 30.83).abs() < 1.);
        s.advance(220.);
        assert!(s.world().active().is_none());
        assert_eq!(s.world().actor().pose.y, at.y);
        assert_eq!(s.world().actor().pose.z, 0.);
        let travel = if released { 162.08 } else { 152.92 };
        assert!((at.x - s.world().actor().pose.x - travel).abs() < 1.);
        assert_eq!(s.world().flag("infighterAggressive"), released);
        assert!((s.world().cooldown(id) + 424. - paid).abs() <= 4.);
        assert_eq!(s.report().hits.len(), hits);
        assert!(super::press(&mut s, other, 0));
        s.advance(140.);
        let before = s.world().actor().mp;
        let cooldown = s.world().cooldown(170);
        assert!(s.input("down", true));
        assert!(!s.input("jump", true));
        s.input("jump", false);
        s.input("down", false);
        assert_eq!(s.world().cooldown(170), cooldown);
        assert_eq!(s.world().actor().mp, before);
        s.advance(16.);
        let active = s.world().active().unwrap();
        assert_eq!(active.skill(), other);
        assert_eq!(active.index, 0);
    }
}
