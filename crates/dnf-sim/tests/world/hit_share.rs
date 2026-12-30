//! An actor and its summoned attack can share one victim list per strike.
use super::*;

struct Shared {
    enabled: bool,
    wave_first: bool,
    delayed: bool,
}

impl Rules for Shared {
    fn prepare(&self, w: &World, r: Request) -> Result<Plan, &'static str> {
        let strike = |slot, group, reach| {
            let mut s = Strike::new(slot, slot)
                .area([0., -50., -10., reach, 100., 200.])
                .pause(0.);
            s.shared_hit_group = self.enabled.then_some(group);
            s
        };
        let body = |group| strike("body", group, 130.);
        let wave = |group| {
            Spawn::new(7, "")
                .strike(strike("wave", group, 240.))
                .life(180.)
        };
        let stage = if self.delayed {
            Stage::new("cast")
                .ms(20.)
                .strike(body(1))
                .enter(Command::Schedule(w.now() + 80., vec![wave(1).into()]))
        } else {
            let open = if self.wave_first { 32. } else { 0. };
            Stage::new("cast")
                .ms(100.)
                .strike(body(1).window(open, 48.))
                .enter(wave(1).delay(12.))
                .at(52., Command::Install(body(2)))
                .at(68., wave(2))
        };
        Ok(Plan::new(r, "punches", 1., vec![stage]))
    }
}

fn setup(rules: &'static Shared) -> World {
    let mut settings = room_settings();
    settings.step_ms = 4.;
    settings.targets[0].mode = "lock".into();
    let mut far = settings.targets[0].clone();
    far.id = "far".into();
    far.pose.x = settings.actor.pose.x + 250.;
    far.previous = far.pose;
    settings.targets.push(far);
    World::new(Arc::new(TestRoom), rules, settings)
}

fn rows(w: &World, who: &str) -> Vec<(u64, bool)> {
    let writes: Vec<_> = w
        .events()
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Write { target, key, .. } if target == who => {
                assert_eq!(key == "wave", e.entity != 0);
                Some((e.cast, e.entity != 0))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        w.events()
            .iter()
            .filter(|e| matches!(&e.kind,EventKind::Accept{target} if target==who))
            .count(),
        writes.len()
    );
    writes
}

#[test]
fn separate_punches_cover_the_wider_wave_without_rehitting_the_near_victim() {
    let mut w = setup(&Shared {
        enabled: true,
        wave_first: false,
        delayed: false,
    });
    assert!(w.input("A", true));
    w.advance(220.);
    let near = rows(&w, "one");
    let far = rows(&w, "far");
    assert_eq!(near, vec![(near[0].0, false); 2]);
    assert_eq!(far, vec![(near[0].0, true); 2]);
}

#[test]
fn a_wave_that_connects_first_also_suppresses_the_later_body_check() {
    let mut w = setup(&Shared {
        enabled: true,
        wave_first: true,
        delayed: false,
    });
    assert!(w.input("A", true));
    w.advance(220.);
    let near = rows(&w, "one");
    assert_eq!(near, [(near[0].0, true), (near[0].0, false)]);
    assert_eq!(rows(&w, "far"), vec![(near[0].0, true); 2]);
}

#[test]
fn scheduled_waves_keep_their_original_cast_when_the_next_cast_has_started() {
    let mut w = setup(&Shared {
        enabled: true,
        wave_first: false,
        delayed: true,
    });
    for _ in 0..2 {
        assert!(w.input("A", true));
        w.input("A", false);
        w.advance(44.);
    }
    w.advance(320.);
    let near = rows(&w, "one");
    assert_eq!(near.len(), 2);
    assert_ne!(near[0].0, near[1].0);
    assert!(near.iter().all(|entry| !entry.1));
    assert_eq!(rows(&w, "far"), [(near[0].0, true), (near[1].0, true)]);
}

#[test]
fn without_an_explicit_group_body_and_wave_still_hit_independently() {
    let mut w = setup(&Shared {
        enabled: false,
        wave_first: false,
        delayed: false,
    });
    assert!(w.input("A", true));
    w.advance(220.);
    assert_eq!(rows(&w, "one").len(), 4);
    assert_eq!(rows(&w, "far").len(), 2);
}
