//! 7142 only identified Bremen on the actor's first awakeattack. The other
//! targets, ranks and cooldown checks below are practice controls.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const BREMEN: SkillKey = SkillKey::new(0, 2, 41);
const SLASH: SkillKey = SkillKey::new(0, 2, 5);
const SAYA: SkillKey = SkillKey::new(0, 2, 36);

fn scene(key: SkillKey) -> Scenario {
    let mut sc = Scenario::new(key, 0).unwrap();
    // The direct requests omit the later demo X. Lv14 comes from the
    // same preset's 36 and 5 samples, not a rank read on direct input.
    sc.inputs.retain(|i| i.key == "A");
    sc.options["passives"] = json!({"244":14});
    sc.options["targets"] = json!([{"x":713,"y":255,"dir":1,"mode":"lock","hp":4675375616_i64}]);
    sc
}

// Report splits contacts, statuses and HP writes into separate arrays.
// Keep original zero-based indices even when several events share one tick.
fn trace(s: &Session) {
    for (i, e) in s.events().iter().enumerate() {
        if matches!(
            &e.kind,
            EventKind::Accept { .. }
                | EventKind::Status { name: "bremen", .. }
                | EventKind::Write { .. }
                | EventKind::Register { .. }
                | EventKind::RejectCast { .. }
                | EventKind::Cost { .. }
        ) {
            eprintln!(
                "#{i} {:.3}ms skill={} cast={} entity={} {:?}",
                e.time, e.skill, e.cast, e.entity, e.kind
            );
        }
    }
}

#[test]
fn resident_bremen_refuses_direct_a_without_a_cast_or_cooldown() {
    let media = crate::media();
    let mut s = Session::new(media, scene(BREMEN)).unwrap();
    let levels = &s.world().actor().passives;
    assert_eq!((levels[&41], levels[&244]), (2, 14));
    let initial = s.report();
    s.play_to(2400.);
    trace(&s);
    let r = s.report();
    // Native input left the queue unconsumed without a skill_check.
    // Only Rust reports an explicit refusal.
    assert_eq!(r.refused.len(), 1);
    assert!(r.refused[0].1.contains("常驻"));
    assert_eq!(r.actor, initial.actor);
    assert_eq!(r.buffs, initial.buffs);
    assert!(r.begin.is_empty() && r.motions.is_empty() && r.costs.is_empty());
    assert!(r.objects.is_empty() && r.summons.is_empty() && r.effects.is_empty());
    assert!(r.contacts.is_empty() && r.hits.is_empty() && r.missing.is_empty());
    assert!(s.world().active().is_none() && !s.world().has("bremen"));
    assert!(!s.world().targets()[0].statuses.contains_key("bremen"));
    assert_eq!(s.world().ready_at(41), None);
}

#[test]
fn active_practice_summon_charges_once_and_rejects_a_cooldown_retry() {
    let media = crate::media();
    let mut sc = scene(BREMEN);
    sc.options["passives"]["244"] = 0.into();
    let mut s = Session::new(media, sc).unwrap();
    s.play_to(1200.);
    let first = s.report();
    assert_eq!(first.begin, [(0., 41)]);
    assert_eq!(first.costs.len(), 1);
    assert!(first.costs[0].1 > 0 && first.hits.is_empty());
    assert_eq!(first.objects.iter().filter(|o| o.1 == 109129011).count(), 1);
    assert!(s.world().has("bremen") && s.world().active().is_none());
    assert!(s.world().targets()[0].statuses.contains_key("bremen"));
    assert_eq!(s.world().ready_at(41), Some(6000.));
    assert!(!s.press_skill(BREMEN, 0));
    trace(&s);
    let retry = s.report();
    assert_eq!(retry.refused.len(), 1);
    assert_eq!(retry.refused[0].1, "cooldown");
    assert_eq!(retry.costs, first.costs);
    assert_eq!(retry.objects, first.objects);
    assert_eq!(retry.actor, first.actor);
    assert_eq!(s.world().ready_at(41), Some(6000.));
    s.reset();
    assert_eq!(s.world().ready_at(41), None);
    assert!(!s.world().has("bremen") && s.world().objects().is_empty());
    assert!(!s.world().targets()[0].statuses.contains_key("bremen"));
}

fn main_hit_indices(s: &Session, id: &str, locked: bool) -> [usize; 3] {
    let mut indices = [None; 3];
    let install = s.events().iter().find(|e| {
        e.skill == SLASH && e.entity == 0 && matches!(
            &e.kind, EventKind::Install { slot, key, .. } if slot == "186" && key == "awakeattack"
        )
    }).unwrap();
    for (i, e) in s.events().iter().enumerate() {
        let part = match &e.kind {
            EventKind::Accept { target } if e.entity == 0 && target == id => 0,
            EventKind::Status {
                target,
                name: "bremen",
                ..
            } if target == id => 1,
            EventKind::Write {
                target,
                key,
                before,
                after,
                net,
                ..
            } if target == id && key == "awakeattack" => {
                assert!(*after > 0 && *net == before - after);
                assert_eq!(*net == 0, locked);
                2
            }
            _ => continue,
        };
        assert_eq!((e.skill, e.cast, e.entity), (SLASH, install.cast, 0));
        assert!(
            indices[part].replace(i).is_none(),
            "duplicate event for {id}"
        );
    }
    let order = indices.map(Option::unwrap);
    assert!(order.iter().all(|&i| s.events()[i].time == 102.375));
    order
}

#[test]
fn each_surviving_main_hit_attaches_bremen_before_its_write() {
    let media = crate::media();
    let mut s = Session::new(media.clone(), scene(SLASH)).unwrap();
    s.play_to(1000.);
    trace(&s);
    let locked = main_hit_indices(&s, "1", true);
    assert_eq!(s.report().hits.len(), 2);
    assert_eq!(s.world().ready_at(41), None);

    // The second target must be handled even after the first target was hit.
    let mut sc = scene(SLASH);
    sc.options["targets"] = json!([
        {"id":"low-lock","x":713,"y":255,"mode":"lock","hp":1},
        {"id":"live","x":713,"y":255,"mode":"bag","hp":4675375616_i64},
        {"id":"outside","x":1300,"y":360,"mode":"lock"}
    ]);
    let mut pair = Session::new(media, sc).unwrap();
    pair.play_to(1000.);
    trace(&pair);
    let low = main_hit_indices(&pair, "low-lock", true);
    let live = main_hit_indices(&pair, "live", false);
    assert!(!pair.report().contacts.iter().any(|c| c.1 == "outside"));
    assert!(!pair.world().targets()[2].statuses.contains_key("bremen"));
    let orders = [locked, low, live];
    assert!(
        orders
            .iter()
            .all(|[accept, status, write]| accept < status && status < write),
        "expected Accept < Status(bremen) < Write(awakeattack), got {orders:?}"
    );
}

#[test]
fn slash_cooldown_cannot_refresh_the_existing_target_status() {
    let media = crate::media();
    let mut s = Session::new(media, scene(SLASH)).unwrap();
    s.play_to(1000.);
    let until = s.world().targets()[0].statuses["bremen"];
    let first = s.report();
    assert_eq!(s.world().ready_at(5), Some(6000.));
    assert!(!s.press_skill(SLASH, 0));
    let retry = s.report();
    assert_eq!(retry.refused.len(), 1);
    assert_eq!(retry.refused[0].1, "cooldown");
    assert_eq!(retry.costs, first.costs);
    assert_eq!(retry.hits, first.hits);
    assert_eq!(s.world().targets()[0].statuses["bremen"], until);
    s.play_to(6100.);
    assert!(s.press_skill(SLASH, 0));
    s.advance(39.);
    s.input("A", false);
    s.advance(1000.);
    trace(&s);
    // Existing Rust refresh semantics only. Neither duration nor refresh
    // ownership is identifiable in the two native 36 -> 5 sequences.
    let refreshed = s.world().targets()[0].statuses["bremen"];
    assert!(refreshed > until);
    assert_eq!(
        s.report().states.iter().filter(|s| s.1 == "bremen").count(),
        1
    );
    assert_eq!(s.world().ready_at(41), None);
    s.play_to(refreshed + 39.);
    assert!(!s.world().targets()[0].statuses.contains_key("bremen"));
}

#[test]
fn lethal_evaded_and_immune_contacts_do_not_create_bremen() {
    let media = crate::media();
    let mut sc = scene(SLASH);
    sc.options["targets"] = json!([
        {"id":"dead","x":713,"y":255,"mode":"bag","hp":1},
        {"id":"evade","x":713,"y":255,"evasion":1.0},
        {"id":"immune","x":713,"y":255,"mode":"immune"},
        {"id":"resist","x":713,"y":255,"mode":"lock","controlImmune":true}
    ]);
    let mut s = Session::new(media, sc).unwrap();
    s.play_to(1000.);
    trace(&s);
    let r = s.report();
    assert_eq!(s.world().targets()[0].hp, 0);
    assert!(
        r.hits
            .iter()
            .any(|h| h.1 == "dead" && h.2 == "awakeattack" && h.3 == 1)
    );
    assert!(
        r.hits
            .iter()
            .any(|h| h.1 == "resist" && h.2 == "awakeattack")
    );
    assert!(r.contacts.iter().all(|c| c.1 == "dead" || c.1 == "resist"));
    assert!(!r.states.iter().any(|(_, name)| name == "bremen"));
    assert!(
        s.world()
            .targets()
            .iter()
            .all(|t| !t.statuses.contains_key("bremen"))
    );
}

#[test]
fn slash_needs_both_skills_and_an_actual_target() {
    let media = crate::media();
    for (bremen, mastery, empty) in [(0, 14, false), (2, 0, false), (2, 14, true)] {
        let mut sc = scene(SLASH);
        sc.options["passives"] = json!({"41":bremen,"244":mastery});
        if empty {
            sc.options["targets"] = json!([]);
        }
        let mut s = Session::new(media.clone(), sc).unwrap();
        s.play_to(1000.);
        let r = s.report();
        assert_eq!(r.begin, [(0., 5)]);
        assert_eq!(r.hits.is_empty(), empty);
        assert!(!r.states.iter().any(|(_, name)| name == "bremen"));
        assert_eq!(s.world().ready_at(41), None);
    }
}

#[test]
fn object_only_hits_keep_their_existing_practice_order() {
    let media = crate::media();
    // Neither source has a unique native 41 binding. Guard the scope of
    // the actor fix without inferring native refresh or object identity.
    for (skill, dir, object) in [(SLASH, -1, 109054641), (SAYA, 1, 30582)] {
        let mut sc = scene(skill);
        sc.options["dir"] = dir.into();
        let mut s = Session::new(media.clone(), sc).unwrap();
        s.play_to(400.);
        trace(&s);
        let events = s.events();
        let child = events
            .iter()
            .find(|e| {
                matches!(
                    &e.kind, EventKind::Register { object: o, .. } if *o == object
                )
            })
            .unwrap();
        let write = events
            .iter()
            .position(|e| {
                matches!(
                    &e.kind, EventKind::Write { target, .. } if target == "1"
                )
            })
            .unwrap();
        let status = events
            .iter()
            .position(|e| {
                matches!(
                    &e.kind, EventKind::Status { name: "bremen", target, .. } if target == "1"
                )
            })
            .unwrap();
        assert_ne!(child.entity, 0);
        for e in [&events[write], &events[status]] {
            assert_eq!(
                (e.skill, e.cast, e.entity),
                (skill, child.cast, child.entity)
            );
        }
        assert!(write < status);
    }
}
