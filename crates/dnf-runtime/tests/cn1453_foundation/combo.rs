use super::*;

const ARC: &str = "/atgorgeouscombination_05.ani";

fn scene(hit: bool, id: u32) -> Session {
    let mut sc = Scenario::new(SkillKey::new(14, 5, id), 0).unwrap();
    sc.options["x"] = 600.into();
    sc.options["stepMs"] = 1.into();
    if !hit {
        sc.options["targets"] = json!([]);
    }
    Session::new(Arc::clone(&MEDIA), sc).unwrap()
}

fn press(s: &mut Session, id: u32) -> bool {
    let ok = s.press_skill(SkillKey::new(14, 5, id), 0);
    s.input("A", false);
    ok
}

fn arc(s: &Session) -> Option<i32> {
    s.world()
        .effects()
        .iter()
        .find(|e| e.track.motion.clock.path.ends_with(ARC))
        .map(|e| e.track.frame)
}

#[test]
fn the_visible_fist_arcs_inherit_body_frames_and_contact_stops() {
    // K204 comboD/Long and K205 comboD/Long. Cell 5 to cell 9 is
    // about 166 ms either way. Two 30 ms stops delay the first arc.
    for hit in [false, true] {
        let mut s = scene(hit, 292);
        assert!(press(&mut s, 292));
        let mut start = [None; 2];
        for i in 1..=650 {
            s.advance(1.);
            let Some(f) = arc(&s) else { continue };
            if f == 5 || f == 9 {
                start[usize::from(f == 9)].get_or_insert(i);
            }
        }
        let [a, b] = start.map(Option::unwrap);
        let first = if hit { 265i32 } else { 205 };
        assert!((a - first).abs() <= 10, "{a} {b}");
        assert!((b - a - 166).abs() <= 10, "{a} {b}");
        assert_eq!(arc(&s), None);
        s.advance(200.);
        assert_eq!(s.report().contacts.len(), if hit { 3 } else { 0 });
    }
}

#[test]
fn weaving_drops_unplayed_arcs_and_attacks_but_keeps_prior_contacts() {
    // K204/K205 swipeD: D -> A, standing. The second arc never starts.
    for (hit, at) in [(false, 245.), (true, 239.)] {
        let mut s = scene(hit, 292);
        assert!(press(&mut s, 292));
        s.advance(at);
        assert!(arc(&s).is_some());
        assert!(press(&mut s, 288));
        assert_eq!(arc(&s), None);
        assert!(s.world().active().unwrap().stage.invincible);
        s.advance(800.);
        assert_eq!(s.world().actor().pose.x, 600.);
        assert_eq!(s.report().contacts.len(), if hit { 2 } else { 0 });
        assert!(s.world().cooldown(292) > 0.);
    }
}

#[test]
fn weaving_into_the_combo_releases_immunity_without_clipping_the_punches() {
    // K204/K205 cancelD: A -> D. Neither leaves a second weaving pose.
    for (hit, at) in [(false, 94.), (true, 86.)] {
        let mut s = scene(hit, 288);
        assert!(press(&mut s, 288));
        s.advance(at);
        assert!(s.world().active().unwrap().stage.invincible);
        assert!(press(&mut s, 292));
        assert!(!s.world().active().unwrap().stage.invincible);
        s.advance(300.);
        assert!(arc(&s).is_some());
        s.advance(600.);
        assert_eq!(s.report().contacts.len(), if hit { 3 } else { 0 });
        assert_eq!(s.report().begin.len(), 2);
        assert_eq!(s.world().actor().pose.x, 600.);
    }
}

#[test]
fn the_sway_can_break_combo_hit_stop_but_keeps_the_victims_stop() {
    // K209. Even a rearward arrow may be held throughout the hand-off.
    // Right-facing shoulders, blue motion to the left and no third hit.
    for (at, contacts) in [
        (39., 0),
        (70., 1),
        (183., 1),
        (199., 2),
        (212., 2),
        (225., 2),
    ] {
        let mut s = scene(true, 292);
        assert!(press(&mut s, 292));
        s.advance(at - 34.);
        s.input("left", true);
        s.advance(34.);
        let victim_stop = s.world().targets()[0].freeze;
        if at == 199. || at == 212. {
            assert!(victim_stop > 0.);
            assert!(s.world().active().unwrap().freeze > 0.);
        }
        assert!(press(&mut s, 288), "{at}");
        let body = s.world().active().unwrap();
        assert!(body.stage.motion.ends_with("atweavingsway_body.ani"));
        assert_eq!(body.pose.dir, 1);
        assert_eq!(body.freeze, 0.);
        assert_eq!(s.world().targets()[0].freeze, victim_stop);
        assert!(arc(&s).is_none());
        s.advance(60.);
        s.input("left", false);
        s.advance(840.);
        assert_eq!(s.world().actor().pose.x, 370., "{at}");
        assert_eq!(s.report().contacts.len(), contacts, "{at}");
    }
}

#[test]
fn an_unrelated_skill_or_a_second_combo_cannot_break_the_punches() {
    // frontD is a repeated D, not an extra fist or an acceleration.
    for (at, next) in [
        (60., 287),
        (206., 287),
        (237., 287),
        (287., 292),
        (290., 292),
    ] {
        let mut s = scene(true, 292);
        assert!(press(&mut s, 292));
        s.advance(at);
        assert!(!press(&mut s, next));
        assert!(arc(&s).is_some());
        s.advance(800.);
        let r = s.report();
        assert_eq!(r.contacts.len(), 3);
        assert_eq!(r.begin.len(), 1);
        assert!((r.end[0].0 - 720.27).abs() <= 10.);
    }
}
