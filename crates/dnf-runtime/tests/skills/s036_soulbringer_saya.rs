//! 7142 placed one circle on either side of the caster. The bag stayed at
//! x=713. Both empty runs still reached the same fourth, fading state.
//! Moving targets, immunity, interruption and recasts below are Rust controls.
use dnf_core::SkillKey;
use dnf_runtime::{Input, Scenario, Session};
use dnf_sim::world::{Draw, Track, attack_bounds};
use serde_json::json;

const SAYA: SkillKey = SkillKey::new(0, 2, 36);
const BODY: &str = "newsummonghostsayabodyloop_00";
const BACK: &str = "newsummonghostsayabodyeffectaback_00";
const GLOW: &str = "newsummonghostsayabodyeffectb_00";
const FLOOR: &str = "newsummoncirclesayaloop_00";
const END: &str = "newsummonghostsayabodyend_00";

fn scene() -> Scenario {
    let mut sc = Scenario::new(SAYA, 0).unwrap();
    sc.options["targets"] = json!([{"x":713,"y":255,"dir":1,"mode":"lock","hp":4675375616_i64}]);
    sc
}

fn session(sc: Scenario) -> Session {
    Session::new(crate::media(), sc).unwrap()
}

fn field(s: &Session) -> &Track {
    &s.world()
        .objects()
        .iter()
        .find(|o| o.track.object == Some(20012))
        .unwrap()
        .track
}

fn layer<'a>(s: &'a Session, name: &str) -> &'a Draw {
    s.world()
        .effects()
        .iter()
        .find(|fx| fx.track.stage.motion == name)
        .unwrap()
}

#[test]
fn figure_precedes_the_marker_and_each_loop_keeps_its_own_clock_until_fade() {
    for (dir, empty) in [(1, false), (-1, false), (1, true)] {
        let mut sc = scene();
        sc.options["dir"] = dir.into();
        if empty {
            sc.options["targets"] = json!([]);
        }
        let mut s = session(sc);
        s.play_to(340.);
        let circle = field(&s);
        let origin = circle.origin;
        let p = circle.pose;
        assert_eq!((p.x, p.y, p.dir), (613. + 122. * f64::from(dir), 255., dir));
        assert_eq!(circle.motion.clock.duration_ms, 660.);
        assert!(circle.marker(3, "Create Saya Body").is_some());
        let start = layer(&s, "newsummonghostsayabodystart_00");
        assert_eq!(start.track.motion.clock.duration_ms, 240.);
        assert_eq!(start.depth, -1);
        assert_eq!(start.track.start, layer(&s, GLOW).track.start);
        s.play_to(510.);
        assert!(s.world().active().is_some());
        assert_eq!(layer(&s, BODY).track.origin.cast, origin.cast);

        for time in [1300., 3740., 5000.] {
            s.play_to(time);
            assert!(s.world().active().is_none());
            assert_eq!(field(&s).origin.entity, origin.entity);
            assert!(field(&s).hidden && !attack_bounds(field(&s)).is_empty());
            assert_eq!(s.world().effects().len(), 4);
            for (name, depth, period) in [
                (FLOOR, -3, 1200.),
                (BACK, -2, 960.),
                (BODY, -1, 720.),
                (GLOW, 1, 3120.),
            ] {
                let fx = layer(&s, name);
                let t = &fx.track;
                assert_eq!((fx.depth, t.origin.cast), (depth, origin.cast));
                assert_eq!((t.pose.x, t.pose.y, t.pose.dir), (p.x, p.y, dir));
                assert_eq!(t.motion.clock.duration_ms, period);
                assert_eq!(t.elapsed, (s.world().now() - t.start) % period);
                assert_eq!(t.draw_alpha, 255);
            }
        }

        s.play_to(5350.);
        let tail = &layer(&s, END).track;
        assert_eq!(tail.motion.clock.duration_ms, 700.);
        assert!(attack_bounds(field(&s)).is_empty());
        assert!((115..=145).contains(&tail.draw_alpha));
        for name in [FLOOR, BACK, GLOW] {
            assert_eq!(layer(&s, name).track.draw_alpha, tail.draw_alpha);
        }
        let fade = tail.start;
        let n = if empty { 0 } else { 20 };
        s.play_to(7000.);
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        let r = s.report();
        assert_eq!(r.begin, [(0., 36)]);
        assert_eq!(r.end[0].2, "complete");
        assert_eq!(r.costs, [(0., 841, 0, Some(15000.))]);
        assert_eq!(r.objects.len(), n + 1);
        assert_eq!(r.objects[0], (234., 20012));
        assert!(r.objects[1..].iter().all(|o| o.1 == 30582));
        assert_eq!((r.contacts.len(), r.hits.len()), (2 * n, n));
        assert!(r.hits.iter().all(|h| h.2 == "attack" && h.3 == 0));
        if !empty {
            assert_eq!(r.hits[0].0, 243.75);
            assert_eq!(r.hits[19].0, fade);
            for (i, (at, _)) in r.objects[1..].iter().enumerate() {
                let due = r.objects[1].0 + i as f64 * 255.;
                assert!((due..due + s.world().base_step()).contains(at));
            }
        }
        let end = r.removals.iter().find(|o| o.1 == 20012).unwrap().0;
        assert!((500.0..500. + s.world().base_step()).contains(&(end - fade)));
        // Six native destroy requests fall between 5616.541 and 5630.031 ms.
        for native in [5616.541, 5630.031] {
            assert!((end - native).abs() <= s.world().base_step());
        }
        assert_eq!((r.effects.len(), r.releases.len()), (6, 6));
        assert!(r.releases[0].1.ends_with("sayabodystart_00.ani"));
        assert!(r.releases[1].1.ends_with("sayabodyloop_00.ani"));
        assert_eq!(r.releases[1].0, fade);
        assert!(r.releases[2..].iter().all(|e| e.0 == end));
        assert_eq!(r.voices[0].1, "SM_GHOST_SAYA");
        assert_eq!(r.voices[1].1, "GHOST_SAYA");
        assert_eq!(r.voices.iter().filter(|v| v.1 == "WAVE_HIT").count(), n);
        assert!(r.missing.is_empty() && r.refused.is_empty());
    }
}

#[test]
fn freeze_refreshes_per_target_and_a_new_arrival_cannot_hit_the_fading_field() {
    let mut sc = scene();
    sc.options["targets"] = json!([
        {"id":"bag","x":713,"mode":"lock"},
        {"id":"resist","x":760,"mode":"lock","controlImmune":true},
        {"id":"immune","x":790,"mode":"immune"},
        {"id":"late","x":1300,"mode":"lock"}
    ]);
    let mut arrive = Input::new(5240., "target", true);
    arrive.params = json!({"id":"late","x":735,"y":255});
    sc.inputs.push(arrive);
    let mut s = session(sc);
    s.play_to(5400.);
    assert_eq!(s.world().targets()[3].pose.x, 735.);
    let targets = s.world().targets();
    let hits = s.report().hits;
    assert_eq!(hits.len(), 40);
    for name in ["bag", "resist"] {
        assert_eq!(hits.iter().filter(|h| h.1 == name).count(), 20);
    }
    assert_eq!(targets[0].statuses["freeze"], hits.last().unwrap().0 + 500.);
    assert!(
        targets[1..]
            .iter()
            .all(|t| !t.statuses.contains_key("freeze"))
    );
    assert!(attack_bounds(field(&s)).is_empty());
    s.play_to(6500.);
    assert_eq!(s.report().hits, hits);
    assert!(!s.world().targets()[0].statuses.contains_key("freeze"));
}

#[test]
fn rejected_cast_preserves_the_field_and_replacement_retires_even_a_fading_one() {
    for at in [1150., 5200.] {
        let mut s = session(scene());
        s.play_to(at);
        let old = field(&s).origin.cast;
        assert!(!s.press_skill(SAYA, 0));
        s.input("A", false);
        assert_eq!(s.report().refused[0].1, "cooldown");
        assert_eq!(field(&s).origin.cast, old);
        s.refresh_cooldowns();
        assert!(s.press_skill(SAYA, 0));
        s.input("A", false);
        s.advance(320.);
        let current = field(&s).origin.cast;
        assert_ne!(current, old);
        assert!(
            s.world()
                .objects()
                .iter()
                .all(|o| o.track.origin.cast == current)
        );
        assert!(
            s.world()
                .effects()
                .iter()
                .all(|e| e.track.origin.cast == current)
        );
        s.advance(6000.);
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        let r = s.report();
        assert_eq!(r.effects.len(), r.releases.len());
        assert_eq!(r.costs.len(), 2);
        assert_eq!(r.hits.len(), if at == 1150. { 25 } else { 40 });
    }
}

#[test]
fn interruption_respects_registration_and_reset_clears_the_tail() {
    let mut sc = scene();
    sc.options["mp"] = 840.into();
    let mut low = session(sc);
    low.replay();
    assert_eq!(low.report().refused, [(0., "mp".into())]);
    assert!(low.report().objects.is_empty() && low.report().effects.is_empty());
    let mut s = session(scene());
    for (at, count) in [(170., 0), (350., 20)] {
        s.play_to(at);
        assert!(s.input("interrupt", true));
        s.play_to(5350.);
        assert_eq!(s.report().end[0].2, "interrupted");
        assert_eq!(s.report().hits.len(), count);
        assert_eq!(s.world().effects().is_empty(), count == 0);
        s.reset();
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        assert_eq!(s.world().cooldown(36), 0.);
    }
}

#[test]
fn linked_saya_uses_the_link_offset_and_explicit_recall_leaves_no_layers() {
    let mut s = session(Scenario::new(SkillKey::new(0, 2, 265), 0).unwrap());
    s.play_to(1400.);
    assert_eq!(field(&s).skill(), 36);
    assert_eq!(field(&s).pose.x, 613. + 100.);
    assert_eq!(layer(&s, BODY).track.pose.x, field(&s).pose.x);
    s.play_to(7000.);
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    let mut recall = session(Scenario::new(SkillKey::new(0, 2, 232), 0).unwrap());
    recall.play_to(1000.);
    assert_eq!(field(&recall).skill(), 36);
    let original = field(&recall).origin.entity;
    recall.play_to(2000.);
    assert!(recall.world().active().is_none());
    assert_eq!(field(&recall).origin.entity, original);
    let idle = recall.report().end[1].0;
    let step = recall.world().base_step();
    recall.play_to(idle + 500. + step);
    assert!(recall.world().objects().is_empty() && recall.world().effects().is_empty());
    recall.play_to(7000.);
    let r = recall.report();
    assert_eq!(r.hits.len(), 8);
    let end = r.removals.iter().find(|o| o.1 == 20012).unwrap().0;
    assert!((500. ..500. + step).contains(&(end - idle)));
    assert_eq!(r.releases.last().unwrap().0, end);
    assert_eq!(r.effects.len(), r.releases.len());
}
