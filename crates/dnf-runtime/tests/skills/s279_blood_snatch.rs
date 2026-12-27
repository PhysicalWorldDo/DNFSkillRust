use dnf_runtime::{Scenario, Session};

#[test]
fn blood_snatch_vp2_faces_the_locked_bag_when_catch_starts() {
    let media = crate::media();
    for (initial, x, facing) in [(-1, 713, 1), (1, 713, 1), (1, 513, -1)] {
        let mut scene = Scenario::new("0:3:279".parse().unwrap(), 2).unwrap();
        scene.options["dir"] = initial.into();
        scene.options["targets"] = serde_json::json!([{"x":x,"mode":"lock"}]);
        let mut s = Session::new(media.clone(), scene).unwrap();
        s.play_to(50.);
        assert_eq!(s.world().actor().pose.dir, initial);
        s.play_to(150.);
        let pose = s.world().actor().pose;
        assert_eq!((pose.x, pose.dir), (613., facing));
        s.play_to(1500.);
        let r = s.report();
        assert!(r.refused.is_empty() && r.missing.is_empty());
        assert_eq!(r.contacts.len(), 2);
        assert_eq!(r.actor[0], 613. + 80. * f64::from(facing));
        assert!(matches!(r.objects.as_slice(), [(_, 26725)]));
    }
    let mut scene = Scenario::new("0:3:279".parse().unwrap(), 2).unwrap();
    scene.options["targets"] = serde_json::json!([]);
    let mut empty = Session::new(media, scene).unwrap();
    empty.play_to(1500.);
    let r = empty.report();
    assert!(!r.refused.is_empty());
    assert!(r.costs.is_empty() && r.begin.is_empty() && r.objects.is_empty());
}
