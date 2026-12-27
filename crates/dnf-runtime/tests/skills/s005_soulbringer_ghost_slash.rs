use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const SLASH: SkillKey = SkillKey::new(0, 2, 5);
const PHANTOM: u32 = 109054641;
const SMOKE: &str = "bladepantomsmoke_bladepantomsmoke.ani";

#[test]
fn crown_smokes_play_through_hit_stop_and_release_independently() {
    let media = crate::media();
    for (dir, empty) in [(1, false), (-1, false), (1, true)] {
        let mut scene = Scenario::new(SLASH, 0).unwrap();
        scene.options["dir"] = dir.into();
        // The bag stays to the right. The extra left-facing scenery contact
        // in 7142 has no HP request and is not a second bag.
        scene.options["targets"] = if empty {
            json!([])
        } else {
            json!([{"x":713,"y":255,"dir":1,"mode":"lock","hp":4675375616_i64}])
        };
        let mut s = Session::new(media.clone(), scene).unwrap();
        s.play_to(234.);
        let smoke: Vec<_> = s
            .world()
            .effects()
            .iter()
            .map(|fx| &fx.track)
            .filter(|t| t.motion.clock.path.ends_with(SMOKE))
            .collect();
        assert_eq!(smoke.len(), 2);
        let ids = [smoke[0].origin.entity, smoke[1].origin.entity];
        assert_ne!(ids[0], ids[1]);
        for t in smoke {
            let p = t.pose;
            assert_eq!((p.x, p.y, p.z, p.dir), (613., 256., 0., dir));
            assert_eq!((t.start, t.rate, t.frame), (0., 1.485, 7));
        }
        s.play_to(1000.);
        let r = s.report();
        assert!(r.missing.is_empty() && r.refused.is_empty());
        assert_eq!(r.begin, [(0., 5)]);
        assert_eq!(r.motions.len(), 1);
        assert!(r.motions[0].1.ends_with("hardattackmain_body.ani"));
        assert_eq!((r.effects.len(), r.releases.len()), (4, 4));
        for id in ids {
            let lifetime: Vec<_> = s
                .events()
                .iter()
                .filter(|e| e.entity == id)
                .filter_map(|e| match &e.kind {
                    EventKind::FxCreate { path } if path.ends_with(SMOKE) => Some((true, e.time)),
                    EventKind::FxRelease { path } if path.ends_with(SMOKE) => Some((false, e.time)),
                    _ => None,
                })
                .collect();
            assert_eq!(lifetime, [(true, 0.), (false, 521.625)]);
        }
        assert_eq!(r.objects, [(102.375, PHANTOM)]);
        assert_eq!(r.removals, [(if empty { 780. } else { 819. }, PHANTOM)]);
        let mut hits = Vec::new();
        if !empty {
            if dir == 1 {
                hits.push((102.375, "1".to_owned(), "awakeattack".to_owned(), 0));
            }
            hits.push((107.25, "1".to_owned(), "awakedrive".to_owned(), 0));
        }
        assert_eq!(r.contacts.len(), hits.len());
        assert_eq!(r.hits, hits);
        let end = if !empty && dir == 1 { 663. } else { 560.625 };
        assert_eq!(r.end, [(end, 5, "complete".into())]);
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
}

#[test]
fn both_crown_smokes_inherit_the_current_slash_rate() {
    let media = crate::media();
    // Practice speed override, independent of the recorded 148.5% preset.
    let mut scene = Scenario::new(SLASH, 0).unwrap();
    scene.options["speed"] = 120.into();
    let mut s = Session::new(media, scene).unwrap();
    s.play_to(39.);
    let rates: Vec<_> = s
        .world()
        .effects()
        .iter()
        .filter(|fx| fx.track.motion.clock.path.ends_with(SMOKE))
        .map(|fx| fx.track.rate)
        .collect();
    assert_eq!(rates, [1.2, 1.2]);
}

#[test]
fn non_crown_groups_and_other_branches_never_draw_crown_smoke() {
    let media = crate::media();
    // Passive changes are injected practice controls.
    for (branch, passives) in [
        (2, json!({"341":0,"6":1})),
        (2, json!({"341":0,"6":0})),
        (2, json!({"341":7,"6":0})),
        (1, json!({})),
        (3, json!({})),
        (4, json!({})),
        (5, json!({})),
    ] {
        let mut scene = Scenario::new(SkillKey::new(0, branch, 5), 0).unwrap();
        scene.options["passives"] = passives;
        let mut s = Session::new(media.clone(), scene).unwrap();
        s.play_to(2000.);
        let r = s.report();
        assert!(r.refused.is_empty());
        assert_eq!(r.begin, [(0., 5)]);
        let body = if branch == 5 {
            "ghostslashbs_body.ani"
        } else {
            "hardattacksoulbringer_body.ani"
        };
        assert!(r.motions.last().unwrap().1.ends_with(body), "{}", r.key);
        assert!(!r.objects.iter().any(|&(_, id)| id == PHANTOM));
        assert!(
            !r.effects
                .iter()
                .chain(&r.releases)
                .any(|(_, p)| p.ends_with(SMOKE))
        );
    }
}
