//! Both 7142 requests for Lv11 Khazan left the queue unconsumed, without
//! a skill_check. The explicit refusal below belongs to Rust practice.
use dnf_catalog::SkillKind;
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::{rule::Rules, world::EventKind};
use dnf_skills::registry::{REGISTRY, linked, registered};
use serde_json::json;

const KHAZAN: SkillKey = SkillKey::new(0, 2, 25);
const SLASH: SkillKey = SkillKey::new(0, 2, 5);

fn scene(key: SkillKey) -> Scenario {
    let mut sc = Scenario::new(key, 0).unwrap();
    sc.options["targets"] = json!([{"x":713,"y":255,"dir":1,"mode":"lock","hp":4675375616_i64}]);
    sc
}

#[test]
fn khazan_keeps_its_shortcut_and_reserved_link_without_advertising_a_toggle() {
    let skill = registered(KHAZAN).unwrap();
    assert_eq!(skill.kind, SkillKind::Active);
    assert!(!skill.is_linked_active());
    let controls = skill.controls();
    // An absent link would let bare Z fall through to Upward Slash.
    let link = controls.link.as_deref().unwrap();
    assert!(!link.trim().is_empty());
    assert_eq!(controls.linked(0), None);
    let note = &controls.notes[0];
    assert!(note.contains("常驻") && note.contains("鬼斩"));
    for text in [note.as_str(), link] {
        assert!(!text.contains("切换") && !text.contains("开关"));
    }
}

#[test]
fn rust_refuses_direct_khazan_without_casting_charging_or_summoning() {
    let media = crate::media();
    let mut sc = scene(KHAZAN);
    // The later X in the default demo was absent from both direct requests.
    sc.inputs.retain(|i| i.key == "A");
    let mut s = Session::new(media, sc).unwrap();
    let initial = s.report();
    assert!(!s.world().unlimited_mp() && !s.world().unlimited_cubes());
    s.play_to(2400.);
    let r = s.report();
    assert_eq!(r.refused.len(), 1);
    assert_eq!(r.refused[0].0, 0.);
    assert!(r.refused[0].1.contains("常驻"));
    assert_eq!(r.actor, initial.actor);
    assert_eq!(r.buffs, initial.buffs);
    assert!(r.begin.is_empty() && r.motions.is_empty() && r.costs.is_empty());
    assert!(r.objects.is_empty() && r.summons.is_empty() && r.effects.is_empty());
    assert!(r.contacts.is_empty() && r.hits.is_empty() && r.voices.is_empty());
    assert!(r.missing.is_empty() && s.world().active().is_none());
    assert!(!s.world().has("khazan"));
    assert_eq!(s.world().ready_at(KHAZAN.id), None);
}

fn slash_inputs(s: &Session) -> [i64; 3] {
    // Probe the 174 coefficient seen inside Ghost Slash. This is no X input.
    let w = s.world();
    let mastery = linked(w, 174, Some(0)).unwrap();
    let basic = REGISTRY.damage_input(w, mastery, "attack", 0.).unwrap();
    let mut phantom = None;
    let mut writes = Vec::new();
    for e in s.events() {
        match &e.kind {
            EventKind::Register {
                object: 109054641, ..
            } => phantom = Some(e.entity),
            EventKind::Write {
                target,
                key,
                net,
                damage_input,
                ..
            } => {
                assert_eq!(e.skill, SLASH);
                assert_eq!((target.as_str(), *net), ("1", 0));
                writes.push((key.as_str(), e.entity, damage_input.unwrap().attack));
            }
            _ => {}
        }
    }
    let [("awakeattack", 0, body), ("awakedrive", child, drive)] = writes[..] else {
        panic!("unexpected Ghost Slash writes {writes:?}");
    };
    assert_ne!(child, 0);
    assert_eq!(Some(child), phantom);
    [basic.attack, body, drive]
}

#[test]
fn ghost_slash_benefits_before_any_request_and_after_reset_and_refused_shortcuts() {
    let media = crate::media();
    let mut s = Session::new(media, scene(SLASH)).unwrap();
    assert_eq!(s.world().actor().passives[&25], 11);
    s.play_to(1000.);
    assert!(s.report().refused.is_empty());
    assert_eq!(slash_inputs(&s), [4786, 92284, 82253]);

    s.reset();
    for _ in 0..2 {
        assert!(!s.press_skill(KHAZAN, 0));
        assert!(!s.world().held("A"));
    }
    assert_eq!(s.report().refused.len(), 2);
    assert!(!s.input("linked", true));
    s.input("linked", false);
    assert!(s.press_skill(SLASH, 0));
    s.advance(39.);
    s.input("A", false);
    s.advance(1000.);
    assert_eq!(s.report().begin, [(0., 5)]);
    assert_eq!(slash_inputs(&s), [4786, 92284, 82253]);
}

#[test]
fn varying_only_khazan_rank_scales_each_ghost_slash_input_once() {
    let media = crate::media();
    // The trial supplied the Lv11 inputs. Other ranks are Rust controls.
    // Keep Unseal learned to avoid changing Ghost Slash's own level.
    let observed = [4786.44238_f64, 92284.9219, 82253.4609];
    for (rank, factor) in [(0, 1.), (1, 1.05), (10, 1.14), (11, 1.15)] {
        let mut sc = scene(SLASH);
        sc.options["passives"] = json!({"25":rank});
        let mut s = Session::new(media.clone(), sc).unwrap();
        let levels = &s.world().actor().passives;
        assert_eq!((levels[&25], levels[&35], levels[&5]), (rank, 10, 59));
        s.play_to(1000.);
        // Percent inputs subtract 100 after multiplication, then truncate.
        let expected = observed.map(|v| ((v + 100.) / 1.15 * factor - 100.) as i64);
        assert_eq!(slash_inputs(&s), expected, "Khazan Lv{rank}");
    }
}
