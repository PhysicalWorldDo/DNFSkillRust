use super::*;

// Synthetic registrations and timings. The visible and collision parts of
// this fixture are deliberately separated by a world step.
fn record() -> SkillRecord {
    let mut visuals = vec![];
    let mut objects = vec![];
    for (i, (model, x, y, scale)) in [
        ("d1", -15, -35, 1.1),
        ("s1", -15, 55, 1.1),
        ("t1", 50, 40, 1.3),
        ("g1", 50, -20, 1.3),
        ("h1", 115, 10, 1.15),
    ]
    .into_iter()
    .enumerate()
    {
        let path = format!(
            "character/gunner/effect/animation/virtualrush/teleport/teleport{model}start_00.ani"
        );
        visuals.push(
            json!({"template":60117+i,"registration":30+i,"release_seq":60+i,
            "child_index":i,"unit":90+i,"child_unit":101+i,"motion":path,"pos":[x,y,0],
            "reverse":i==4,"depth":if y<0 {-1} else {1},"at":150.5+i as f64/8.,
            "body_ms":8.3258,"ms":144,"end":710+i}),
        );
        objects.push(
            json!({"id":22214,"motion":"passiveobject/common/animation/fireexplosion.ani",
            "pos":[100,0,30],"at":304.+i as f64/8.,"ms":400,"reverse":i==4,"rate":100,"scale":scale,
            "attacks":[{"at":1,"end":400,"box":[-12,-20,0,24,40,30]}]}),
        );
    }
    let mut s = fixture(
        json!({"key":"2:3:120","action":71,"level":18,"stages":[],"mp":13,
        "delegated":{"passive":119,"notify_seq":10,"objects":objects,"summon_visuals":visuals}}),
    );
    (s.job, s.branch, s.skill, s.level, s.maximum, s.action) = (2, 3, 120, 18, 30, Some(71));
    s.manifest["observation"] = json!({"device":{"kind":"passive_call","skill":119,
        "notify_seq":10,"seq":20,"registrations":[40,41,42,43,44],"releases":[50,51,52,53,54]}});
    s
}

fn decode(s: SkillRecord) -> Result<Trial, &'static str> {
    let (_, mut catalog) = passive_catalog(s.clone());
    let p = &mut catalog.professions[0];
    (p.job, p.branch) = (2, 3);
    let passive = &mut p.skills[1];
    (
        passive.job,
        passive.branch,
        passive.skill,
        passive.level,
        passive.maximum,
    ) = (2, 3, 119, 14, 20);
    let cast = Cast::decode_in(&s, 0, &catalog)?;
    Ok(Trial(s, cast))
}

static TX: LazyLock<Trial> = LazyLock::new(|| decode(record()).unwrap());

struct Scripts {
    missing: &'static str,
}

impl Library for Scripts {
    fn has_image(&self, _: SkillKey, name: &str) -> bool {
        name.contains("/teleport/") && !name.ends_with(self.missing)
    }

    fn motion(&self, key: SkillKey, name: &str, rate: f64) -> Option<Motion> {
        let mut motion = Media.motion(key, name, rate)?;
        if name.contains("/teleport/") {
            let count = if name.ends_with("_00.ani") || name.ends_with("_01.ani") {
                4
            } else {
                8
            };
            let step = 144. / f64::from(count);
            let frames = (0..count)
                .map(|i| ClipFrame {
                    frame: i,
                    start_ms: f64::from(i) * step,
                    end_ms: f64::from(i + 1) * step,
                    attack_boxes: vec![],
                    has_screen_events: false,
                })
                .collect();
            motion.clock = Clip::new(name, frames, false)?;
        }
        Some(motion)
    }

    fn table(&self, _: SkillKey, _: &str) -> Option<AttackTable> {
        None
    }
    fn object_motion(&self, _: u32, _: usize) -> Option<&str> {
        None
    }
    fn object_attack(&self, _: u32, _: usize) -> Option<&str> {
        None
    }
    fn object_cue(&self, _: u32) -> Option<&str> {
        None
    }
    fn cue(&self, _: SkillKey, _: &str, _: usize) -> Option<&str> {
        None
    }
    fn sound(&self, _: &str, _: u32) -> Option<Sound<'_>> {
        None
    }
}

fn room(dir: i32, missing: &'static str) -> World {
    let mut config = settings(dir, &[100., 400.], None);
    config.selection.key = TX.0.key();
    config.selection.level = TX.0.level;
    config.actor.passives.insert(119, 14);
    World::new(Arc::new(Scripts { missing }), &*TX, config)
}

#[test]
fn tx_body_then_dissolve_stays_on_the_cast_pose_and_adds_no_contacts() {
    for dir in [-1, 1] {
        let mut w = room(dir, "none");
        w.advance(95.);
        let pose = w.actor().pose;
        assert!(w.input("A", true));
        assert!(w.active().is_none());
        assert_eq!(w.actor().mp, 9987);
        assert!(w.input(if dir == 1 { "left" } else { "right" }, true));
        w.advance(150.);
        assert_ne!(w.actor().pose.x, pose.x);
        assert_eq!(w.actor().pose.dir, -dir);
        assert!(w.effects().is_empty());
        for separation in [Some("start_0"), None] {
            w.advance(5.);
            assert_eq!(w.effects().len(), 5);
            assert!(w.objects().is_empty() && contacts(&w).is_empty());
            let first = &w.effects()[0];
            assert_eq!((first.separate, first.depth), (separation, -1));
            assert_eq!(first.track.pose.x, pose.x - 15. * f64::from(dir));
            assert_eq!(first.track.pose.y, pose.y - 35.);
            assert_eq!(first.track.pose.dir, dir);
            let h1 = &w.effects()[4];
            assert_eq!((h1.separate, h1.depth), (separation, 1));
            assert_eq!(h1.track.pose.x, pose.x + 115. * f64::from(dir));
            assert_eq!(h1.track.pose.dir, -dir);
        }
        w.advance(140.);
        assert_eq!(w.effects().len(), 5);
        w.advance(5.);
        assert!(w.effects().is_empty());
        assert_eq!(w.objects().len(), 5);
        for obj in w.objects() {
            assert_eq!(obj.track.object, Some(22214));
            assert_eq!(obj.track.pose.x, pose.x + 100. * f64::from(dir));
        }
        w.advance(450.);
        assert!(w.objects().is_empty());
        assert_eq!(contacts(&w), vec!["t0"; 5]);
        let mut created = 0;
        let mut released = 0;
        for e in w.events() {
            match e.kind {
                EventKind::FxCreate { .. } => created += 1,
                EventKind::FxRelease { .. } => released += 1,
                EventKind::Write { .. }
                | EventKind::Missing { .. }
                | EventKind::Summon { .. }
                | EventKind::Motion { .. } => panic!("unexpected {:?}", e.kind),
                _ => {}
            }
        }
        assert_eq!((created, released), (10, 10));
    }
}

#[test]
fn tx_preflights_every_body_and_child_layer_before_payment() {
    for missing in [
        "d1start_00.ani",
        "s1start_01.ani",
        "t1start_02.ani",
        "g1start_03.ani",
        "h1start_03.ani",
    ] {
        let mut w = room(1, missing);
        assert!(!w.input("A", true));
        w.advance(315.);
        assert_eq!(w.actor().mp, 10000);
        assert!(w.last_cast().is_none() && w.objects().is_empty() && w.effects().is_empty());
    }
}

#[test]
fn tx_rejects_other_skills_incomplete_groups_and_mismatched_ownership() {
    let mut other = record();
    other.skill = 121;
    other.manifest["live"]["key"] = json!("2:3:121");
    assert!(decode(other).is_err());
    for (path, bad) in [
        ("summon_visuals", json!([])),
        ("summon_visuals/1/template", json!(60117)),
        ("summon_visuals/2/registration", json!(42)),
        ("summon_visuals/2/unit", json!(91)),
        ("summon_visuals/2/release_seq", json!(50)),
        ("summon_visuals/3/child_index", json!(4)),
        ("summon_visuals/3/child_unit", json!(94)),
        ("summon_visuals/3/motion", json!("wrong.ani")),
        ("summon_visuals/4/reverse", json!(false)),
        ("summon_visuals/4/end", json!(650)),
        ("summon_visuals/4/ms", json!(142)),
        ("summon_visuals/1/body_ms", json!(0)),
        ("objects/1/id", json!(22213)),
        ("objects/2/pos/0", json!(99)),
        ("objects/2/attacks", json!([])),
        ("objects/3/motion", json!("shot.ani")),
        ("objects/4/reverse", json!(false)),
        ("notify_seq", json!(11)),
    ] {
        let mut bad_record = record();
        *bad_record
            .manifest
            .pointer_mut(&format!("/live/delegated/{path}"))
            .unwrap() = bad;
        assert!(decode(bad_record).is_err(), "{path}");
    }
}
