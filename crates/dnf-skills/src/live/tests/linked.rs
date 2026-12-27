use super::*;

// Synthetic preset. The two skills deliberately have different levels,
// costs, cooldowns and positive slots. Only the primary has a cast.
fn preset() -> SkillCatalog {
    let mut primary = fixture(paired_cast());
    let digest = "a".repeat(64);
    primary.manifest["preset"] = json!("learned");
    primary.manifest["route"] = json!("controller");
    primary.manifest["observation"] = json!({"op":"cast","sha256":digest});
    primary.cost = vec![17, 17];
    primary.cooldown = vec![200, 200];
    primary.cases_schema = CaseSchema::Scenarios;
    primary.cases = json!({"scenarios":[{"type":"cast","options":{"variant":0,"level":2,
        "targets":[{"x":713,"y":255}]},"inputs":[[0,"A",true],[5,"A",false]],"until":100}]});
    let (_, mut catalog) = passive_catalog(primary);
    let [primary, linked] = catalog.professions[0].skills.as_mut_slice() else {
        unreachable!()
    };
    linked.kind = SkillKind::Active;
    linked.level = 4;
    linked.action = Some(71);
    linked.cost = vec![300, 300];
    linked.cooldown = vec![900, 900];
    linked.manifest = json!({"preset":"learned","route":"no-cast-route",
        "actor_seq":14,"index_action":71,"live_linked":{"skill":123,"level":4,"primary":452,
        "kind":"modifier","seq":8,"actor_seq":14,"sha256":digest}});
    linked.cases_schema = CaseSchema::Scenarios;
    linked.cases = primary.cases.clone();
    linked.cases["scenarios"][0]["type"] = json!("observe");
    linked.cases["scenarios"][0]["options"]["level"] = json!(4);
    catalog
}

struct Observation(SkillCatalog, Trial);

static RULES: LazyLock<Observation> = LazyLock::new(|| {
    let catalog = preset();
    let mut all = dnf_catalog::legacy_catalog().clone();
    all.schema = catalog.schema;
    all.professions.extend_from_slice(&catalog.professions);
    all.validate().unwrap();
    let primary = catalog.find_text("1:1:452").unwrap();
    let trial = Trial(
        primary.clone(),
        Cast::decode_in(primary, 0, &catalog).unwrap(),
    );
    Observation(catalog, trial)
});

impl Rules for Observation {
    fn training_defaults(&self, _: SkillKey) -> bool {
        false
    }

    fn prepare(&self, w: &World, r: Request) -> Result<Plan, &'static str> {
        let s = self.0.find(r.key).unwrap();
        let (active, variant) = selection(s, r.variant, &self.0)?;
        assert_eq!(active.key(), self.1.0.key());
        prepare_selection(w, r, s, (active, variant, &self.1.1))
    }

    fn event(&self, w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
        self.1.event(w, t, signal, out);
    }
}

fn observe(dir: i32, distances: &[f64]) -> Settings {
    let mut config = settings(dir, distances, Some(4));
    config.selection.key.id = 123;
    config.selection.level = 4;
    config
}

#[test]
fn linked_observation_runs_the_primary_once_with_identical_contacts_and_cost() {
    for dir in [-1, 1] {
        for targets in [&[100., 350.][..], &[350.], &[]] {
            let mut direct = with_preset(&*RULES, dir, targets, Some(4));
            let mut linked = World::new(Arc::new(Media), &*RULES, observe(dir, targets));
            for w in [&mut direct, &mut linked] {
                assert!(w.input("A", true));
                w.advance(5.);
                assert!(w.input("A", false));
                w.advance(95.);
                let (r, _, end) = w.last_cast().unwrap();
                assert_eq!(
                    (r.key.id, r.level, r.variant, end),
                    (452, 2, 0, Some("complete"))
                );
                assert!(!r.linked && !r.finish);
                assert_eq!(w.actor().mp, 9983);
                assert_eq!((w.cooldown(452), w.cooldown(123)), (100., 0.));
                assert_eq!(
                    w.events()
                        .iter()
                        .filter(|e| matches!(e.kind, EventKind::Begin { .. }))
                        .count(),
                    1
                );
                assert_eq!(
                    w.events()
                        .iter()
                        .filter(|e| matches!(e.kind, EventKind::Cost { .. }))
                        .count(),
                    1
                );
                assert_eq!(contacts(w).len(), usize::from(targets.contains(&100.)));
            }
            // The first button event names the selection. Everything after
            // that event, including the empty-room branch, belongs to 452.
            assert_eq!(
                serde_json::to_value(&direct.events()[1..]).unwrap(),
                serde_json::to_value(&linked.events()[1..]).unwrap()
            );
            let observed = linked.selection();
            assert!(!linked.press_skill(direct.selection()));
            assert!(!direct.press_skill(observed));
            for w in [&direct, &linked] {
                assert!(matches!(
                    w.events().last().unwrap().kind,
                    EventKind::RejectCast { reason: "cooldown" }
                ));
            }
        }
    }
}

#[test]
fn linked_observation_needs_both_learned_levels_and_the_normal_input() {
    for i in 0..6 {
        let mut config = observe(1, &[100.]);
        match i {
            0 => config.selection.level = 2,
            1 => config.selection.variant = 1,
            2 => config.selection.linked = true,
            3 => config.selection.finish = true,
            4 => *config.actor.passives.get_mut(&123).unwrap() = 0,
            _ => *config.actor.passives.get_mut(&452).unwrap() = 1,
        }
        let mut w = World::new(Arc::new(Media), &*RULES, config);
        assert!(!w.input("A", true));
        assert!(w.last_cast().is_none());
        assert_eq!(w.actor().mp, 10000);
    }
}

#[test]
fn linked_observation_accepts_only_the_recorded_direct_primary() {
    let mut catalog = preset();
    let mut s = catalog.find_text("1:1:123").unwrap().clone();
    for kind in ["summon", "device", "attack", "modifier", "option"] {
        s.manifest["live_linked"]["kind"] = json!(kind);
        assert_eq!(selection(&s, 0, &catalog).unwrap().0.skill, 452);
        assert!(Cast::decode_routes(&s, 0, &catalog).is_err());
    }
    for (field, bad) in [
        ("skill", json!(452)),
        ("level", json!(2)),
        ("kind", json!("unknown")),
        ("primary", json!(123)),
        ("actor_seq", json!(2)),
        ("seq", json!(0)),
        ("sha256", json!("b".repeat(64))),
    ] {
        let mut invalid = s.clone();
        invalid.manifest["live_linked"][field] = bad;
        assert!(selection(&invalid, 0, &catalog).is_err(), "{field}");
    }
    let mut invalid = s.clone();
    invalid.branch = 3;
    assert!(selection(&invalid, 0, &catalog).is_err());
    for field in ["live", "live_passive"] {
        let mut invalid = s.clone();
        invalid.manifest[field] = json!({"stages":[{"motion":"invalid"}]});
        assert!(selection(&invalid, 0, &catalog).is_err());
        assert!(Cast::decode_routes(&invalid, 0, &catalog).is_err());
    }
    let original = catalog.professions[0].skills[0].manifest.clone();
    for i in 0..4 {
        let m = &mut catalog.professions[0].skills[0].manifest;
        *m = original.clone();
        match i {
            0 => m["live_linked"] = json!({}),
            1 => m["observation"]["pairs"] = json!([]),
            2 => m["live"]["requires"] = json!({}),
            _ => m["live"]["empty"]["requires"] = json!({}),
        }
        assert!(selection(&s, 0, &catalog).is_err());
    }
}
