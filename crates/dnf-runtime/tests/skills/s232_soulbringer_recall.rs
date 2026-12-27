//! 7142, right-facing, level 1. Times are relative to the first input_queued.
//! Window two identifies skill 36 on the locked bag, but does not bind each
//! request to a particular child. Cast and entity checks below are Rust guards.
use dnf_core::SkillKey;
use dnf_runtime::{Input, Scenario, Session};
use dnf_sim::world::{EventKind, Origin};
use serde_json::json;

const SAYA: SkillKey = SkillKey::new(0, 2, 36);
const EDICT: SkillKey = SkillKey::new(0, 2, 232);
const CIRCLE: &str = "newsummoncirclesayaloop_00.ani";
const END: &str = "newsummonghostsayabodyend_00.ani";

struct Recall {
    queued: f64,
    idle: f64,
    destroy: f64,
    requests: &'static [f64],
}

const PAIRS: [Recall; 4] = [
    Recall {
        queued: 1234.043,
        idle: 1826.984,
        destroy: 2327.119,
        requests: &[
            240.782, 493.025, 746.998, 1005.903, 1265.467, 1521.722, 1780.009, 2040.556, 2293.859,
        ],
    },
    Recall {
        queued: 1232.970,
        idle: 1825.274,
        destroy: 2328.406,
        requests: &[
            237.700, 496.708, 750.111, 1008.284, 1267.932, 1521.530, 1779.699, 2038.103, 2297.231,
        ],
    },
    Recall {
        queued: 1242.655,
        idle: 1834.859,
        destroy: 2335.435,
        requests: &[],
    },
    Recall {
        queued: 1220.526,
        idle: 1810.198,
        destroy: 2309.793,
        requests: &[],
    },
];

fn scene(queued: Option<f64>, empty: bool) -> Scenario {
    let mut sc = Scenario::new(EDICT, 0).unwrap();
    sc.options["targets"] = if empty {
        json!([])
    } else {
        json!([{"x":713,"y":255,"z":0,"dir":1,"mode":"lock","hp":4675375616_i64}])
    };
    sc.inputs.clear();
    if queued.is_some() {
        sc.inputs.push(Input::new(0., "linked", true));
        sc.inputs.push(Input::new(39., "linked", false));
    }
    let at = queued.unwrap_or(0.);
    sc.inputs.push(Input::new(at, "A", true));
    sc.inputs.push(Input::new(at + 39., "A", false));
    sc
}

fn session(sc: Scenario) -> Session {
    Session::new(crate::media(), sc).unwrap()
}

fn field(s: &Session) -> Origin {
    let mut fields = s
        .world()
        .objects()
        .iter()
        .filter(|o| o.track.object == Some(20012));
    let origin = fields
        .next()
        .unwrap_or_else(|| panic!("missing Saya at {} ms", s.world().now()))
        .track
        .origin;
    assert!(fields.next().is_none());
    assert_eq!(origin.request.key, SAYA);
    assert_ne!(origin.cast, 0);
    origin
}

fn circle(s: &Session) -> u64 {
    let mut layers = s
        .world()
        .effects()
        .iter()
        .filter(|fx| fx.track.motion.clock.path.ends_with(CIRCLE));
    let origin = layers.next().unwrap().track.origin;
    assert!(layers.next().is_none());
    assert_eq!(origin.cast, field(s).cast);
    origin.entity
}

#[test]
fn solo_input_completes_without_a_field_or_a_write() {
    for (empty, observed) in [(false, [591.116, 591.740]), (true, [592.293, 590.303])] {
        let mut s = session(scene(None, empty));
        s.play_to(300.);
        let actor = s.world().active().unwrap();
        assert_eq!(actor.request().key, EDICT);
        assert_eq!(actor.stage.motion, "throw2");
        s.play_to(3000.);
        let r = s.report();
        assert_eq!(r.begin, [(0., 232)]);
        assert_eq!(r.end.len(), 1);
        assert_eq!((r.end[0].1, r.end[0].2.as_str()), (232, "complete"));
        for idle in observed {
            assert!((r.end[0].0 - idle).abs() <= s.world().base_step());
        }
        assert!(s.world().active().is_none());
        assert!(r.objects.is_empty() && r.effects.is_empty() && r.hits.is_empty());
        assert!(r.missing.is_empty() && r.refused.is_empty());
        for key in ["keiga", "kalla"] {
            assert_eq!(s.world().buffs()[key].origin.cast, 0);
        }
    }
}

#[test]
fn both_bag_runs_keep_the_last_two_saya_writes_after_recovery() {
    for sample in PAIRS.iter().filter(|p| !p.requests.is_empty()) {
        let mut s = session(scene(Some(sample.queued), false));
        s.play_to(1000.);
        let cast = field(&s).cast;
        s.play_to(7000.);
        let r = s.report();
        let idle = r.end[1].0;
        let writes: Vec<_> = s
            .events()
            .iter()
            .filter(|e| matches!(e.kind, EventKind::Write { .. }))
            .collect();
        assert!(writes.iter().all(|e| e.skill == SAYA && e.cast == cast));
        assert!(r.hits.iter().all(|h| h.2 == "attack" && h.3 == 0));
        assert_eq!(writes.iter().filter(|e| e.time > idle).count(), 2);
        assert_eq!(writes.len(), sample.requests.len());
        for (write, &native) in writes.iter().zip(sample.requests) {
            assert_eq!(write.time < r.begin[1].0, native < sample.queued);
            assert_eq!(write.time > idle, native > sample.idle);
            // Both the pulse and its receiver are quantized to updates.
            assert!((write.time - native).abs() <= 2. * s.world().base_step());
        }
    }
}

#[test]
fn the_same_saya_and_circle_retire_after_the_actor_with_or_without_a_target() {
    for sample in PAIRS {
        let empty = sample.requests.is_empty();
        let mut s = session(scene(Some(sample.queued), empty));
        let step = s.world().base_step();
        s.play_to(1000.);
        let original = (field(&s).entity, circle(&s));
        s.play_to(sample.queued + 500.);
        let actor = s.world().active().unwrap();
        assert_eq!(actor.request().key, EDICT);
        assert_ne!(actor.origin.cast, field(&s).cast);
        assert_eq!((field(&s).entity, circle(&s)), original);
        s.play_to(sample.idle + 2. * step);
        assert!(s.world().active().is_none());
        let r = s.report();
        assert_eq!(r.begin.len(), 2);
        assert_eq!(r.begin[0], (0., 36));
        assert_eq!(r.begin[1].1, 232);
        assert!((r.begin[1].0 - sample.queued).abs() <= step);
        let idle = r.end[1].0;
        assert_eq!((r.end[1].1, r.end[1].2.as_str()), (232, "complete"));
        assert!((idle - sample.idle).abs() <= step);
        assert_eq!((field(&s).entity, circle(&s)), original);
        let tail = r.effects.iter().find(|fx| fx.1.ends_with(END)).unwrap();
        assert!((tail.0 - idle).abs() <= step);
        s.play_to(sample.destroy - 2. * step);
        assert_eq!((field(&s).entity, circle(&s)), original);
        let floor = s
            .world()
            .effects()
            .iter()
            .find(|fx| fx.track.origin.entity == original.1)
            .unwrap();
        assert!((1..255).contains(&floor.track.draw_alpha));
        s.play_to(sample.destroy + 2. * step);
        assert!(
            s.world()
                .objects()
                .iter()
                .all(|o| o.track.object != Some(20012))
        );
        assert!(s.world().effects().is_empty());
        s.play_to(7000.);
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        let r = s.report();
        let mut releases = r.releases.iter().filter(|e| e.1.ends_with(CIRCLE));
        let at = releases.next().unwrap().0;
        assert!(releases.next().is_none());
        assert!((at - sample.destroy).abs() <= 2. * step);
        assert!((at - idle - 500.).abs() <= step);
        assert_eq!(r.effects.len(), r.releases.len());
        assert!(r.refused.is_empty() && r.missing.is_empty());
        if empty {
            assert!(r.contacts.is_empty() && r.hits.is_empty());
        }
    }
}

// Independent Rust controls below use the practice bar and the unmodified demo.
#[test]
fn recovery_on_either_side_of_the_natural_last_pulse_cannot_restart_the_fade() {
    for queued in [4200., 4750.] {
        let mut s = session(scene(Some(queued), false));
        s.play_to(1000.);
        let original = field(&s).entity;
        s.play_to(5200.);
        assert_eq!(field(&s).entity, original);
        s.play_to(7000.);
        let r = s.report();
        let idle = r.end[1].0;
        assert_eq!(r.hits.len(), 20);
        let last = r.hits.last().unwrap().0;
        assert_eq!(idle < last, queued == 4200.);
        let mut tails = r.effects.iter().filter(|e| e.1.ends_with(END));
        let start = tails.next().unwrap().0;
        assert!(tails.next().is_none());
        let step = s.world().base_step();
        assert!((start - idle.min(last)).abs() <= step);
        let end = r.removals.iter().find(|o| o.1 == 20012).unwrap().0;
        assert!((500. ..500. + step).contains(&(end - start)));
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
}

#[test]
fn rejected_or_interrupted_edict_does_not_shorten_natural_saya() {
    for low_mp in [true, false] {
        let mut sc = scene(Some(PAIRS[0].queued), false);
        if low_mp {
            sc.options["mp"] = 841.into();
        }
        let mut s = session(sc);
        s.play_to(1000.);
        let old = field(&s);
        s.play_to(1500.);
        if low_mp {
            assert_eq!(s.report().refused[0].1, "mp");
        } else {
            assert_eq!(s.world().active().unwrap().skill(), 232);
            assert!(s.input("interrupt", true));
            assert_eq!(s.report().end[1].2, "interrupted");
        }
        s.play_to(5350.);
        assert_eq!(field(&s).entity, old.entity);
        s.play_to(7000.);
        let r = s.report();
        let end = r.removals.iter().find(|o| o.1 == 20012).unwrap().0;
        assert!((end - 5621.228).abs() <= 2. * s.world().base_step());
        assert_eq!(r.hits.len(), 20);
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    }
}

#[test]
fn replacing_saya_during_withdrawal_does_not_recall_the_new_field() {
    let mut s = session(scene(None, true));
    assert!(s.press_skill(SAYA, 0));
    s.input("A", false);
    s.advance(PAIRS[2].queued);
    let old = field(&s);
    assert!(s.press_skill(EDICT, 0));
    s.input("A", false);
    s.advance(670.);
    assert!(s.world().active().is_none());
    s.refresh_cooldowns();
    assert!(s.press_skill(SAYA, 0));
    s.input("A", false);
    s.advance(320.);
    let new = field(&s);
    assert_ne!(new.cast, old.cast);
    assert_ne!(new.entity, old.entity);
    s.advance(900.);
    assert_eq!(field(&s).entity, new.entity);
    assert!(
        s.world()
            .effects()
            .iter()
            .all(|e| e.track.origin.cast == new.cast)
    );
    s.advance(5000.);
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    assert_eq!(s.report().effects.len(), s.report().releases.len());
}

#[test]
fn existing_bremen_and_rasa_exit_rules_leave_manual_keiga_alone() {
    let mut sc = scene(None, true);
    sc.options["prepared"] = false.into();
    sc.options["passives"] = json!({"244":0});
    let mut s = session(sc);
    for (id, wait) in [(18, 1950.), (41, 1200.), (75, 1200.)] {
        assert!(s.press_skill(SkillKey::new(0, 2, id), 0));
        s.input("A", false);
        s.advance(wait);
    }
    let keiga = s.world().buffs()["keiga"].origin.cast;
    assert_ne!(keiga, 0);
    let rasa = |s: &Session| s.world().effects().iter().any(|e| e.track.skill() == 75);
    assert!(s.press_skill(EDICT, 0));
    s.input("A", false);
    s.advance(500.);
    assert!(s.world().has("bremen") && rasa(&s));
    s.advance(180.);
    assert!(!s.world().has("bremen") && !rasa(&s));
    s.advance(1000.);
    assert_eq!(s.world().buffs()["keiga"].origin.cast, keiga);
    assert!(!s.world().has("bremen") && !rasa(&s));
}

#[test]
fn reset_and_replay_keep_the_catalog_input_spacing_and_clear_the_tail() {
    let sc = Scenario::new(EDICT, 0).unwrap();
    let at = sc
        .inputs
        .iter()
        .find(|i| i.down && i.key == "A")
        .unwrap()
        .time;
    let mut s = session(sc);
    s.play_to(at + 700.);
    assert!(s.world().active().is_none());
    assert_eq!(field(&s).request.key, SAYA);
    s.reset();
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    assert!(s.report().begin.is_empty() && s.report().hits.is_empty());
    s.replay();
    let r = s.report();
    assert!((r.begin[1].0 - at).abs() <= s.world().base_step());
    let idle = r.end[1].0;
    let last = r.hits.last().unwrap().0;
    assert!(last > idle && last < idle + 500.);
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    s.replay();
    assert_eq!(s.report().hits, r.hits);
    assert_eq!(s.report().releases, r.releases);
}
