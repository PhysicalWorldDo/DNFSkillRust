use super::*;

fn first() -> SkillRecord {
    let mut record = fixture(json!({"key":"1:1:105","level":3,"action":71,
    "mp":11,"cooldown":180,"stages":[
        {"motion":"rise.ani","ms":20,"z":40},
        {"motion":"turn.ani","ms":40,"z":0}
    ]}));
    record.skill = 105;
    record.level = 3;
    record.action = Some(71);
    record
}

fn second(method: &str) -> Value {
    let mut rule = json!({"key":"1:1:452","level":2,"action":15,
        "mp":17,"cooldown":120,"stages":[{"motion":"strike.ani","ms":25,"z":0}],
        "requires":{"method":method,"lead":105,"action":71,"level":3,"at":100,
                    "check_seq":8,"entry_seq":12}});
    if method == "follow" {
        rule["air"] = json!(true);
        rule["requires"]["motion"] = json!("turn.ani");
        rule["requires"]["at"] = json!(30);
    }
    rule
}

struct Pair(Vec<Trial>);

impl Pair {
    fn new(lead: SkillRecord, next: Value) -> Self {
        let (_, catalog) = passive_catalog(lead.clone());
        let mut plain = fixture(json!({"stages":[{"motion":"plain.ani","ms":10}]}));
        plain.skill = 83;
        Self(
            [lead, fixture(next), plain]
                .into_iter()
                .map(|s| {
                    let cast = Cast::decode_in(&s, 0, &catalog).unwrap();
                    Trial(s, cast)
                })
                .collect(),
        )
    }

    fn get(&self, key: SkillKey) -> &Trial {
        self.0.iter().find(|trial| trial.0.key() == key).unwrap()
    }
}

impl Rules for Pair {
    fn training_defaults(&self, _: SkillKey) -> bool {
        false
    }

    fn prepare(&self, w: &World, r: Request) -> Result<Plan, &'static str> {
        let trial = self.get(r.key);
        prepare_selection(w, r, &trial.0, (&trial.0, r.variant, &trial.1))
    }

    fn event(&self, w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
        self.get(t.request().key).event(w, t, signal, out);
    }
}

fn request(id: u32) -> Request {
    Request {
        key: SkillKey::new(1, 1, id),
        level: if id == 105 { 3 } else { 2 },
        variant: 0,
        linked: false,
        finish: false,
    }
}

#[test]
fn follow_interrupts_only_the_recorded_motion_and_pays_for_both_casts() {
    static PAIR: LazyLock<Pair> = LazyLock::new(|| Pair::new(first(), second("follow")));
    let mut w = world(&*PAIR, -1, &[]);
    assert!(!w.press_skill(request(452)));
    assert!(w.press_skill(request(105)));
    w.advance(10.);
    assert!(w.actor().pose.z > 0.);
    assert!(!w.press_skill(request(452)));
    assert_eq!(w.active().unwrap().stage.motion, "rise.ani");
    assert_eq!(w.actor().mp, 9989);
    w.advance(20.);
    let p = w.actor().pose;
    assert_eq!(p.z, 30.);
    assert!(w.press_skill(request(452)));
    let t = w.active().unwrap();
    assert_eq!(t.stage.motion, "strike.ani");
    assert_eq!((t.from.z, t.from.dir), (p.z, p.dir));
    assert_eq!(w.actor().mp, 9972);
    assert_eq!((w.cooldown(105), w.cooldown(452)), (150., 120.));
    let events = w.events();
    let end = events
        .iter()
        .position(|e| e.skill.id == 105 && matches!(e.kind, EventKind::End { reason: "follow" }))
        .unwrap();
    let begin = events
        .iter()
        .position(|e| e.skill.id == 452 && matches!(e.kind, EventKind::Begin { .. }))
        .unwrap();
    assert!(end < begin);
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e.kind, EventKind::Cost { .. }))
            .count(),
        2
    );
    w.advance(25.);
    assert!(w.active().is_none());
    assert_eq!(w.actor().pose.z, 0.);
    assert!(!w.press_skill(request(452)));
}

#[test]
fn follow_refusals_do_not_interrupt_and_plain_casts_do_not_gain_a_cancel() {
    fn ground() -> SkillRecord {
        let mut s = first();
        s.manifest["live"]["stages"][0]["z"] = json!(0);
        s
    }
    static AIR: LazyLock<Pair> = LazyLock::new(|| Pair::new(ground(), second("follow")));
    static GROUND: LazyLock<Pair> = LazyLock::new(|| {
        let mut rule = second("follow");
        rule["air"] = json!(false);
        Pair::new(ground(), rule)
    });
    static EXPENSIVE: LazyLock<Pair> = LazyLock::new(|| {
        let mut rule = second("follow");
        rule["air"] = json!(false);
        rule["mp"] = json!(9990);
        Pair::new(ground(), rule)
    });
    for (rules, reason) in [(&*AIR, "grounded"), (&*EXPENSIVE, "mp")] {
        let mut w = world(rules, 1, &[]);
        assert!(w.press_skill(request(105)));
        w.advance(30.);
        assert!(!w.press_skill(request(83)));
        assert!(!w.press_skill(request(452)));
        assert!(
            matches!(w.events().last().unwrap().kind,EventKind::RejectCast{reason:r} if r==reason)
        );
        assert_eq!(w.active().unwrap().skill(), 105);
        assert_eq!(w.actor().mp, 9989);
        assert_eq!(w.cooldown(452), 0.);
        w.advance(30.);
        assert!(w.active().is_none());
        assert!(w.press_skill(request(83)));
    }
    let mut w = world(&*GROUND, 1, &[]);
    assert!(w.press_skill(request(105)));
    w.advance(30.);
    assert!(w.press_skill(request(452)));
    assert_eq!(w.active().unwrap().from.z, 0.);
}

#[test]
fn only_the_recorded_variant_can_cancel_its_lead() {
    static PAIR: LazyLock<Pair> = LazyLock::new(|| Pair::new(first(), second("follow")));
    let (_, catalog) = passive_catalog(first());
    let mut record = fixture(json!([{"stages":[{"motion":"plain.ani"}]},second("follow")]));
    record
        .registration
        .as_mut()
        .unwrap()
        .controls
        .as_mut()
        .unwrap()
        .tags
        .push("follow".into());
    let plain = Cast::decode_in(&record, 0, &catalog).unwrap();
    let follow = Cast::decode_in(&record, 1, &catalog).unwrap();
    let mut w = world(&*PAIR, 1, &[]);
    let mut next = request(452);
    assert!(plain.prepare(&w, next, &record).is_ok());
    next.variant = 1;
    assert_eq!(
        follow.prepare(&w, next, &record).unwrap_err(),
        "missingLead"
    );
    assert!(w.press_skill(request(105)));
    w.advance(30.);
    assert!(!plain.prepare(&w, request(452), &record).unwrap().interrupt);
    assert!(follow.prepare(&w, next, &record).unwrap().interrupt);
    next.key.branch = 3;
    assert_eq!(
        follow.prepare(&w, next, &record).unwrap_err(),
        "missingLead"
    );
}

#[test]
fn consecutive_requires_the_last_completed_cast_even_after_draining_events() {
    static PAIR: LazyLock<Pair> = LazyLock::new(|| Pair::new(first(), second("consecutive")));
    for delay in [60., 100., 105., 105.01, 110.] {
        let mut w = world(&*PAIR, 1, &[]);
        w.advance(300.);
        assert!(!w.press_skill(request(452)));
        assert!(w.press_skill(request(105)));
        w.advance(20.);
        assert!(!w.press_skill(request(452)));
        w.take_events();
        w.advance(delay - 20.);
        w.take_events();
        assert_eq!(w.press_skill(request(452)), delay <= 105., "{delay}");
        if delay <= 105. {
            assert_eq!(w.actor().mp, 9972);
            assert_eq!(w.cooldown(452), 120.);
        } else {
            assert_eq!(w.actor().mp, 9989);
        }
    }
    for cancel in [true, false] {
        let mut w = world(&*PAIR, 1, &[]);
        assert!(w.press_skill(request(105)));
        if cancel {
            w.advance(10.);
            assert!(w.input("cancel", true));
        } else {
            w.advance(60.);
            assert!(w.press_skill(request(83)));
            w.advance(10.);
        }
        w.take_events();
        assert!(!w.press_skill(request(452)));
    }
    static FAILED: LazyLock<Pair> = LazyLock::new(|| {
        let mut lead = first();
        lead.manifest["live"]["mp"] = json!(10001);
        Pair::new(lead, second("consecutive"))
    });
    let mut w = world(&*FAILED, 1, &[]);
    assert!(!w.press_skill(request(105)));
    w.advance(65.);
    assert!(!w.press_skill(request(452)));
}

#[test]
fn invalid_evidence_or_an_unregistered_lead_never_unlocks_a_pair() {
    let (_, catalog) = passive_catalog(first());
    for (field, bad) in [
        ("lead", json!(452)),
        ("lead", json!(42)),
        ("action", json!(72)),
        ("level", json!(2)),
        ("check_seq", json!(0)),
        ("entry_seq", json!(8)),
        ("entry_seq", json!(7)),
        ("at", json!(0)),
        ("at", json!(-1)),
        ("method", json!("other")),
        ("motion", json!("other.ani")),
        ("motion", Value::Null),
        ("extra", json!(1)),
    ] {
        let mut rule = second("follow");
        rule["requires"][field] = bad;
        assert!(
            Cast::decode_in(&fixture(rule), 0, &catalog).is_err(),
            "{field}"
        );
    }
    let mut rule = second("consecutive");
    rule["empty"] =
        json!({"key":"1:1:452","level":2,"action":15,"stages":[{"motion":"escape.ani"}]});
    assert!(Cast::decode_in(&fixture(rule), 0, &catalog).is_err());
    let next = fixture(second("consecutive"));
    for case in 0..4 {
        let mut lead = first();
        match case {
            0 => lead.branch = 3,
            1 => lead.kind = SkillKind::Passive,
            2 => lead.manifest["live"] = Value::Null,
            _ => lead.manifest["live"]["requires"] = second("consecutive")["requires"].clone(),
        }
        let (_, catalog) = passive_catalog(lead);
        assert!(Cast::decode_in(&next, 0, &catalog).is_err());
    }
}
