//! In all ten 7142 casts, GhostStepCastEnd frame 1 dispatched AppendGhostStep.
//! The next update linked the effect to the actor before registering the back layer.
//! Interruptions, the preset switch, Ghost Flash and the demo are practice controls.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const KEIGA: SkillKey = SkillKey::new(0, 2, 18);
const UPPER: SkillKey = SkillKey::new(0, 2, 46);
const FLASH: SkillKey = SkillKey::new(0, 2, 60);
const BACK: &str =
    "character/swordman/effect/animation/ghoststep/new/newghoststeponeffectback_00.ani";

fn trial(key: SkillKey, empty: bool) -> Session {
    let mut scene = Scenario::new(key, 0).unwrap();
    scene.options["targets"] = if empty {
        json!([])
    } else {
        json!([{"x":713,"y":255,"dir":1,"mode":"lock"}])
    };
    Session::new(crate::media(), scene).unwrap()
}

fn tap(s: &mut Session, key: SkillKey) {
    assert!(s.press_skill(key, 0));
    s.input("A", false);
}

// At the recorded speed, 429 ms is the last whole step before the marker.
fn before_append(s: &mut Session) {
    tap(s, KEIGA);
    s.advance(429.);
    let t = s.world().active().unwrap();
    assert_eq!((t.stage.motion.as_str(), t.frame), ("431", 0));
    assert!(t.marker(1, "AppendGhostStep").is_some());
    assert!(s.world().effects().is_empty());
}

#[test]
fn append_grants_keiga_before_its_tail_with_or_without_a_bag() {
    for empty in [false, true] {
        let mut s = trial(KEIGA, empty);
        before_append(&mut s);
        assert!(!s.world().has("keiga"));
        s.advance(19.5);
        let buff = s.world().buffs()["keiga"];
        assert_eq!(buff.origin.request.key, KEIGA);
        assert!(buff.until.is_infinite());
        let at_append: Vec<_> = s
            .events()
            .iter()
            .filter(|e| e.cast == buff.origin.cast && e.time == buff.start)
            .filter_map(|e| match &e.kind {
                EventKind::Frame { frame: 1 } => Some("frame"),
                EventKind::Buff { key: "keiga", .. } => Some("buff"),
                EventKind::FxCreate { path } if path == BACK => Some("back"),
                _ => None,
            })
            .collect();
        assert_eq!(at_append, ["frame", "buff", "back"]);
        s.advance(500.);
        assert!(s.world().active().is_none());
        let draws = s.world().effects();
        assert_eq!(draws.len(), 1);
        assert_eq!((draws[0].depth, draws[0].track.rate), (-1, 1.));
        assert_eq!(draws[0].track.origin.cast, buff.origin.cast);
        s.advance(600.);
        let r = s.report();
        assert_eq!(r.begin, [(0., 18)]);
        assert_eq!(r.costs, [(0., 0, 0, Some(5000.))]);
        assert_eq!(r.actor, [613., 255., 0., 10000., 10000., 100.]);
        assert_eq!(r.effects, [(buff.start, BACK.to_owned())]);
        assert_eq!(r.releases.len(), 1);
        assert_eq!(r.releases[0].1, BACK);
        assert!(r.releases[0].0 > r.end[0].0);
        assert!(r.contacts.is_empty() && r.hits.is_empty() && r.objects.is_empty());
        assert!(r.refused.is_empty() && r.missing.is_empty());
        assert!(s.world().effects().is_empty() && s.world().has("keiga"));
        s.reset();
        assert!(!s.world().has("keiga"));
        assert_eq!(s.world().ready_at(18), None);
    }
}

#[test]
fn interruption_before_append_neither_grants_nor_replaces_keiga() {
    for key in [KEIGA, FLASH] {
        let mut s = trial(key, true);
        let previous = s.world().buffs().get("keiga").map(|b| b.origin.cast);
        assert_eq!(previous, (key == FLASH).then_some(0));
        before_append(&mut s);
        assert!(s.input("interrupt", true));
        s.advance(1500.);
        assert_eq!(
            s.world().buffs().get("keiga").map(|b| b.origin.cast),
            previous
        );
        assert_eq!(s.report().end[0].2, "interrupted");
        assert!(s.report().effects.is_empty());
        assert!(!s.events().iter().any(|e| e.cast != 0
            && matches!(
                e.kind,
                EventKind::Buff { key: "keiga", .. } | EventKind::RefreshBuff { key: "keiga", .. }
            )));
    }
}

#[test]
fn preset_and_recast_refresh_at_append_but_a_cooldown_press_does_not() {
    // Free practice starts on Ghost Flash with the profession buffs already enabled.
    let mut s = trial(FLASH, false);
    assert_eq!(s.world().buffs()["keiga"].origin.cast, 0);
    before_append(&mut s);
    assert_eq!(s.world().buffs()["keiga"].origin.cast, 0);
    s.advance(19.5);
    let first = s.world().buffs()["keiga"];
    assert_ne!(first.origin.cast, 0);
    s.advance(1100.);
    assert!(!s.press_skill(KEIGA, 0));
    assert_eq!(s.report().refused[0].1, "cooldown");
    assert_eq!(s.world().ready_at(18), Some(5000.));
    s.advance(5694. - s.world().time());
    before_append(&mut s);
    assert_eq!(s.world().buffs()["keiga"].origin.cast, first.origin.cast);
    s.advance(19.5);
    let second = s.world().buffs()["keiga"];
    assert_ne!(second.origin.cast, first.origin.cast);
    let refresh: Vec<_> = s
        .events()
        .iter()
        .filter(|e| matches!(e.kind, EventKind::RefreshBuff { key: "keiga", .. }))
        .map(|e| (e.cast, e.time))
        .collect();
    assert_eq!(
        refresh,
        [
            (first.origin.cast, first.start),
            (second.origin.cast, second.start)
        ]
    );
    s.advance(1500.);
    let r = s.report();
    assert_eq!(
        r.effects,
        [
            (first.start, BACK.to_owned()),
            (second.start, BACK.to_owned())
        ]
    );
    assert_eq!(
        (r.costs.len(), r.releases.len(), r.refused.len()),
        (2, 2, 1)
    );
    assert!(r.hits.is_empty() && r.missing.is_empty());
    s.reset();
    assert_eq!(s.world().buffs()["keiga"].origin.cast, 0);
}

#[test]
fn uppercut_keeps_the_same_motion_and_owns_the_hit_after_keiga() {
    for delay in [0., 1684.873, 1698.531] {
        let key = if delay == 0. { UPPER } else { KEIGA };
        let mut s = trial(key, false);
        if delay > 0. {
            tap(&mut s, KEIGA);
            s.advance(delay);
        }
        let source = s.world().buffs()["keiga"].origin.cast;
        assert_eq!(source == 0, delay == 0.);
        tap(&mut s, UPPER);
        assert_eq!(s.world().active().unwrap().stage.motion, "432");
        s.advance(1000.);
        let r = s.report();
        assert!(r.motions.last().unwrap().1.ends_with("/ghoststepupper.ani"));
        assert_eq!((r.contacts.len(), r.hits.len()), (1, 1));
        assert_eq!(r.hits[0].2, "attack1");
        assert!(
            s.events()
                .iter()
                .any(|e| e.skill == UPPER && matches!(e.kind, EventKind::Write { .. }))
        );
        assert_eq!(s.world().buffs()["keiga"].origin.cast, source);
        assert!(r.refused.is_empty() && r.missing.is_empty());
    }
}

#[test]
fn ghost_flash_requires_keiga_in_manual_practice() {
    let mut s = trial(KEIGA, true);
    assert!(!s.press_skill(FLASH, 0));
    assert_eq!(s.report().refused[0].1, "需要残影之凯贾");
    assert!(s.report().costs.is_empty() && s.world().ready_at(60).is_none());
    tap(&mut s, KEIGA);
    s.advance(1600.);
    tap(&mut s, FLASH);
    assert_eq!(s.world().active().unwrap().skill(), 60);
    assert_eq!(s.world().buffs()["keiga"].origin.request.key, KEIGA);
}
