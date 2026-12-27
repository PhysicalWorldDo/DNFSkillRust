//! Flash Cut changes the room behind both combatants, even on a miss.
use super::SkillKey;
use dnf_sim::world::World;

const KEY: SkillKey = SkillKey::new(0, 1, 258);

pub(super) fn room(w: &World) -> (u8, u8) {
    let Some(t) = w
        .active()
        .filter(|t| t.request().key == KEY && t.from.z == 0.)
    else {
        return (0, 0);
    };
    let since = |tag: &str| {
        t.motion
            .markers
            .iter()
            .find(|m| m.tag == tag)
            .map(|m| w.time() - t.start - t.frame_start(m.frame as usize))
    };
    // 7142 empty and rear-facing samples retain 55/255 of the room.
    // Only the initial fade is shortened by the faster VP1 ready motion.
    let alpha = |u: f64| (200. * u.clamp(0., 1.)).round() as u8;
    match t.stage.motion.as_str() {
        "161" => {
            let fade = if t.variant() == 1 { 60. } else { 150. };
            (alpha(since("darkchange").unwrap_or(0.) / fade), 0)
        }
        "162" => (200, 0),
        "163" => match since("delayAttack") {
            // The white wash replaces the black one for 40 ms and
            // fades for 120 ms. It ends before the last delayed hit.
            Some(ms) if ms >= 0. => (0, alpha((160. - ms) / 120.)),
            _ => (200, 0),
        },
        _ => (0, 0),
    }
}

#[test]
fn ground_cues_are_independent_of_contacts_and_end_with_the_actor() {
    use dnf_runtime::{Media, Scenario, Session};
    let media = std::sync::Arc::new(Media::embedded().unwrap());
    for vp in 0..=2 {
        let fast = vp == 1;
        let white = if fast { 670. } else { 860. };
        for empty in [true, false] {
            let mut sc = Scenario::new(KEY, vp).unwrap();
            if empty {
                sc.options["targets"] = serde_json::json!([]);
            }
            let mut s = Session::new(media.clone(), sc).unwrap();
            s.play_to(20.);
            assert_eq!(room(s.world()), (0, 0));
            s.play_to(if fast { 54. } else { 135. });
            assert_eq!(room(s.world()), (100, 0));
            s.play_to(if fast { 95. } else { 230. });
            assert_eq!(room(s.world()), (200, 0));
            s.play_to(if fast { 200. } else { 400. });
            assert_eq!(room(s.world()), (200, 0));
            s.play_to(white - 30.);
            assert_eq!(room(s.world()), (200, 0));
            s.play_to(white);
            assert_eq!(room(s.world()), (0, 200));
            s.play_to(white + 90.);
            assert!(matches!(room(s.world()), (0, 95..=105)));
            s.play_to(white + 160.);
            assert_eq!(room(s.world()), (0, 0));
            s.play_to(1200.);
            assert_eq!(room(s.world()), (0, 0));
            if !empty && vp == 0 {
                assert!(!s.world().objects().is_empty());
            }
        }
    }
    for ms in [270., 860.] {
        let mut s = Session::new(media.clone(), Scenario::new(KEY, 0).unwrap()).unwrap();
        s.play_to(ms);
        assert_ne!(room(s.world()), (0, 0));
        assert!(s.input("interrupt", true));
        assert_eq!(room(s.world()), (0, 0));
        s.reset();
        assert_eq!(room(s.world()), (0, 0));
        assert!(s.press_skill(SkillKey::new(0, 1, 236), 0));
        s.advance(1600.);
        assert_eq!(room(s.world()), (0, 0));
        assert_eq!(super::meteor::shade(s.world()), 80);
    }
    // A new action can overlap the released receivers. Neither selection
    // nor the lifetime of 26051 should prolong a white flash.
    let mut s = Session::new(media, Scenario::new(KEY, 1).unwrap()).unwrap();
    s.play_to(720.);
    assert!(room(s.world()).1 > 0);
    assert!(s.press_skill(SkillKey::new(0, 1, 9), 0));
    assert!(
        s.world()
            .objects()
            .iter()
            .any(|o| o.track.object == Some(26051))
    );
    assert_eq!(room(s.world()), (0, 0));
}
