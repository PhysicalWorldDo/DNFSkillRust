//! Small synthetic volumes test simulator behavior independently of the
//! installed ANI set. These fixtures make no client parity assertions.
mod linked;
mod prerequisite;
mod rx;
mod summon;
mod travel;

use super::*;
use crate::{
    chain,
    profile::profile,
    registry::{REGISTRY, available, registered},
};
use dnf_catalog::{
    CaseSchema, Controls, KindSource, ProfessionCatalog, ProfessionKey, Registration, SkillCatalog,
    SkillKey,
};
use dnf_sim::{
    Clip, ClipFrame, Pose,
    media::{AttackTable, Library, Motion, Sound},
    rule::Rules,
    world::{Actor, EventKind, Settings, Target},
};
use serde_json::{Value, json};
use std::sync::{Arc, LazyLock};

fn fixture(live: Value) -> SkillRecord {
    SkillRecord {
        job: 1,
        branch: 1,
        skill: 452,
        name: "test".into(),
        original: String::new(),
        kind: SkillKind::Active,
        kind_source: KindSource::ClientIndex,
        action: Some(15),
        level: 2,
        required: 1,
        maximum: 5,
        icon: Default::default(),
        path: "fixture.skl".into(),
        legacy_status: String::new(),
        window_ms: None,
        cooldown: vec![],
        cost: vec![],
        objects: vec![],
        source_dir: String::new(),
        cases_schema: CaseSchema::Unrecorded,
        hashes: None,
        registration: Some(Registration {
            source: "test fixture".into(),
            level_known: true,
            controls: Some(Controls {
                tags: vec!["test".into()],
                notes: vec!["A".into()],
                speed: 100.,
                ..Default::default()
            }),
        }),
        manifest: json!({"live":live}),
        cases: Value::Null,
    }
}

struct Media;
impl Library for Media {
    fn has_image(&self, _: SkillKey, name: &str) -> bool {
        matches!(name, "device.ani" | "shot.ani" | "burst.ani")
    }

    fn motion(&self, _: SkillKey, name: &str, rate: f64) -> Option<Motion> {
        if matches!(name, "missing" | "missing.ani" | "") {
            return None;
        }
        let frames = (0..2)
            .map(|frame| ClipFrame {
                frame,
                start_ms: f64::from(frame) * 50.,
                end_ms: f64::from(frame + 1) * 50.,
                attack_boxes: Vec::new(),
                has_screen_events: false,
            })
            .collect();
        Some(Motion {
            clock: Clip::new(name, frames, false)?.at_rate(rate)?,
            cues: vec![],
            markers: vec![],
        })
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

struct Trial(SkillRecord, Cast);
impl Trial {
    fn new(live: Value) -> Self {
        let s = fixture(live);
        let c = Cast::decode(&s, 0).unwrap();
        Self(s, c)
    }
}
impl Rules for Trial {
    fn training_defaults(&self, key: SkillKey) -> bool {
        REGISTRY.training_defaults(key)
    }
    fn prepare(&self, w: &World, r: Request) -> Result<Plan, &'static str> {
        self.1.prepare(w, r, &self.0)
    }
    fn event(&self, w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
        if needs_rule(t, signal) {
            self.1.event(w, t, signal, out);
        }
        resolve_cues(t.pose, out);
    }
}

fn world(rules: &'static dyn Rules, dir: i32, distances: &[f64]) -> World {
    with_preset(rules, dir, distances, None)
}

fn with_preset(
    rules: &'static dyn Rules,
    dir: i32,
    distances: &[f64],
    passive: Option<u32>,
) -> World {
    World::new(Arc::new(Media), rules, settings(dir, distances, passive))
}

fn settings(dir: i32, distances: &[f64], passive: Option<u32>) -> Settings {
    let mut actor = Actor::default();
    actor.pose.dir = dir;
    if let Some(level) = passive {
        actor.passives.insert(123, level);
        actor.passives.insert(452, 2);
    }
    let targets = distances
        .iter()
        .enumerate()
        .map(|(i, &dx)| {
            let pose = Pose {
                x: actor.pose.x + dx * dir as f64,
                ..actor.pose
            };
            Target::new(format!("t{i}"), pose, 120, "bag".into())
        })
        .collect();
    Settings {
        selection: Request {
            key: SkillKey::new(1, 1, 452),
            variant: 0,
            level: 2,
            linked: false,
            finish: false,
        },
        actor,
        targets,
        step_ms: 5.,
        update_steps: vec![],
        seed: 2,
        critical_chance: 0.,
        initial: Default::default(),
    }
}

fn contacts(w: &World) -> Vec<&str> {
    w.events()
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Accept { target } => Some(target.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn profiles_and_chain_do_not_cross_occupations() {
    assert!(!REGISTRY.training_defaults(SkillKey::new(1, 1, 5)));
    assert!(!REGISTRY.training_defaults(SkillKey::new(9, 0, 5)));
    assert!(REGISTRY.training_defaults(SkillKey::new(1, 2, 5)));
    let mut count = 0;
    for job in 0..=17 {
        for branch in 0..=6 {
            let p = ProfessionKey::new(job, branch);
            let Some(actor) = profile(p) else { continue };
            count += 1;
            if !crate::profile::legacy(p) {
                assert_eq!(actor.weapon, format!("job{job}.{branch}"));
                assert!(chain::default_chain(p).is_empty());
                assert!(!chain::allowed(p, 5));
            }
        }
    }
    assert_eq!(count, 69);
    assert_eq!(profile(ProfessionKey::new(14, 5)).unwrap().weapon, "job14.5");
    assert!(profile(ProfessionKey::new(10, 1)).is_none());
    assert_eq!(profile(ProfessionKey::new(9, 0)).unwrap().weapon, "job9.0");
    assert_eq!(profile(ProfessionKey::new(5, 5)).unwrap().weapon, "job5.5");
    assert_eq!(
        chain::default_chain(ProfessionKey::new(1, 2)),
        &[6, 80, 19, 5]
    );
    let mut w = world(&REGISTRY, 1, &[100.]);
    assert!(!w.input("X", true));
    assert!(!w.input("linked", true));
    assert!(!w.input("jump", true));
    assert!(w.buffs().is_empty());
    assert!(
        REGISTRY
            .damage_input(&w, w.selection(), "attack", 0.)
            .is_none()
    );
    assert!(crate::registry::linked(&w, 5, None).is_none());
    let mut r = w.selection();
    r.key.branch = 2;
    assert_eq!(REGISTRY.prepare(&w, r).unwrap_err(), "profession");
    w.advance(200.);
    assert!(w.active().is_none() && w.objects().is_empty());
}

#[test]
fn incomplete_or_mismatched_routes_are_not_executable() {
    let mut s = fixture(json!({"key":"1:2:452","stages":[{"motion":"swing"}]}));
    assert_eq!(Cast::decode(&s, 0).err(), Some("identity"));
    s.manifest["live"]["key"] = json!("1:1:452");
    assert!(Cast::decode(&s, 0).is_ok());
    assert_eq!(Cast::decode(&s, 1).err(), Some("variant"));
    s.manifest["live"]["stages"][0]["motion"] = json!("");
    assert_eq!(Cast::decode(&s, 0).err(), Some("missingMotion"));
    s.manifest["live"] = Value::Null;
    assert_eq!(Cast::decode(&s, 0).err(), Some("unverified"));
    s.action = Some(-1);
    assert_eq!(Cast::decode(&s, 0).err(), Some("missingAction"));
    static TRIAL: LazyLock<Trial> = LazyLock::new(|| {
        Trial::new(json!({
            "mp":30,"stages":[{"motion":"valid"},{"motion":"missing"}]
        }))
    });
    let mut w = world(&*TRIAL, 1, &[]);
    assert!(!w.input("A", true));
    assert_eq!(w.actor().mp, 10000);
    assert!(matches!(
        w.events().last().unwrap().kind,
        EventKind::RejectCast {
            reason: "missingMotion"
        }
    ));
}

#[test]
fn dynamic_boxes_mirror_without_resetting_targets_or_writing_hp() {
    static TRIAL: LazyLock<Trial> = LazyLock::new(|| {
        Trial::new(json!({
            "mp":17, "cooldown":200, "stages":[
                {"motion":"cast","rate":150,"ms":60,"dx":30,"attacks":[{"at":10,"end":45,"slot":"1",
                    "windows":[[10,[[0,-10,0,100,20,80]]],[20,[[0,-10,0,110,20,80],[80,-20,0,100,40,60]]],[40,[]]]}]},
                {"motion":"connected","when":"hit","ms":20},
                {"motion":"missed","when":"miss","ms":20},
                {"motion":"recover","ms":10}
            ]
        }))
    });
    for dir in [-1, 1] {
        for (distances, expected) in [
            (&[100., 200.][..], "connected"),
            (&[350.][..], "missed"),
            (&[][..], "missed"),
        ] {
            let mut w = world(&*TRIAL, dir, distances);
            assert!(w.input("A", true));
            assert_eq!(w.active().unwrap().rate, 1.5);
            assert_eq!(w.actor().mp, 9983);
            w.advance(5.);
            assert!(contacts(&w).is_empty());
            w.advance(55.);
            assert_eq!(w.active().unwrap().stage.motion, expected);
            assert_eq!(w.actor().pose.x, 613. + 30. * f64::from(dir));
            if expected == "connected" {
                assert_eq!(contacts(&w), ["t0", "t1"]);
            } else {
                assert!(contacts(&w).is_empty());
            }
            assert!(w.targets().iter().all(|t| t.hp == 120));
            assert!(
                !w.events()
                    .iter()
                    .any(|e| matches!(e.kind, EventKind::Write { .. }))
            );
            w.advance(20.);
            assert_eq!(w.active().unwrap().stage.motion, "recover");
            w.advance(10.);
            assert!(w.active().is_none());
            assert!(!w.input("A", true));
        }
    }
}

#[test]
fn derived_objects_exclude_the_source_and_effects_expire_independently() {
    static TRIAL: LazyLock<Trial> = LazyLock::new(|| {
        Trial::new(json!({"stages":[{
            "motion":"strike","ms":45,
            "attacks":[{"box":[0,-10,0,90,20,80],"single":true}],
            "fx":[{"motion":"dust","ms":20},{"motion":"dust","at":10,"ms":65},
                  {"motion":"tail","at":60,"ms":40}],
            "objects":[{"id":27,"on_hit":true,"at":5,"exclude_hit":true,"ms":40,"pos":[40,0,0],
                "attacks":[{"windows":[[0,[[0,-10,0,180,20,80]]],[25,[]]]}],
                "fx":[{"motion":"impact","on_hit":true,"target":true,"ms":30}]}]
        }]}))
    });
    let mut w = world(&*TRIAL, -1, &[90., 200.]);
    assert!(w.input("A", true));
    w.advance(15.);
    assert_eq!(contacts(&w), ["t0", "t1"]);
    assert_eq!(w.objects().len(), 1);
    assert_eq!(w.objects()[0].track.pose.x, 573.);
    assert_eq!(w.effects().len(), 3);
    let impact = w
        .effects()
        .iter()
        .find(|fx| fx.track.stage.motion == "impact")
        .unwrap();
    assert_eq!(impact.track.pose.x, 413.);
    w.advance(5.);
    assert_eq!(w.effects().len(), 2);
    w.advance(40.);
    assert!(w.objects().is_empty() && w.active().is_none());
    assert_eq!(w.effects().len(), 2);
    w.advance(45.);
    assert!(w.effects().is_empty());
    let releases = w
        .events()
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::FxRelease { path } if path == "dust" => Some(e.time),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(releases, [20., 75.]);
    let mut miss = world(&*TRIAL, -1, &[200.]);
    assert!(miss.input("A", true));
    miss.advance(20.);
    assert!(miss.objects().is_empty() && contacts(&miss).is_empty());
    assert_eq!(miss.effects().len(), 1);
}

#[test]
fn moving_projectile_requires_a_live_collision_and_keeps_its_own_clock() {
    static TRIAL: LazyLock<Trial> = LazyLock::new(|| {
        Trial::new(json!({"stages":[
          {"motion":"cast","ms":145,"objects":[
            {"id":1,"motion":"orb","ms":130,"velocity":[1000,0,0],"hit_end":true,
             "attacks":[{"at":15,"box":[0,-12,0,10,24,80]}],
             "fx":[{"motion":"glow","ms":40,"reverse":true,"follow":true},
                   {"motion":"burst","ms":60,"on_hit":true}]}
          ]},
          {"motion":"follow","ms":20,"when":"hit"}
        ]}))
    });
    for dir in [-1, 1] {
        let mut w = world(&*TRIAL, dir, &[150.]);
        assert!(w.input("A", true));
        w.advance(35.);
        assert!(contacts(&w).is_empty());
        let glow = &w.effects()[0].track;
        assert_eq!(glow.pose.dir, -dir);
        assert!((glow.pose.x - 613.) * f64::from(dir) > 20.);
        w.advance(75.);
        assert_eq!(contacts(&w), ["t0"]);
        assert!(w.objects().is_empty());
        assert_eq!(w.effects()[0].track.stage.motion, "burst");
        w.advance(35.);
        assert_eq!(w.active().unwrap().stage.motion, "follow");
        w.advance(20.);
        assert!(w.active().is_none() && w.effects().is_empty());
        let mut empty = world(&*TRIAL, dir, &[]);
        assert!(empty.input("A", true));
        empty.advance(145.);
        assert!(empty.active().is_none() && empty.objects().is_empty());
        assert!(
            !empty
                .events()
                .iter()
                .any(|e| matches!(&e.kind,EventKind::FxCreate{path} if path=="burst"))
        );
    }
}

#[test]
fn actor_markers_require_a_unique_reachable_frame_and_a_single_clock() {
    let mut s = fixture(json!({"stages":[{
        "motion":"cast","fx":[{"motion":"shot.ani","at_marker":"shoot"}],
        "objects":[{"id":7,"motion":"flight","at_marker":"shoot"}]
    }]}));
    let cast = Cast::decode(&s, 0).unwrap();
    let phase = &cast.stages[0];
    let mut motion = Media.motion(s.key(), "cast", 1.).unwrap();
    let mut stage = Stage::new("cast").ms(100.);
    let layer = &phase.fx[0];
    let bind =
        |stage: &mut Stage, motion: &Motion| layer.actor_cue(stage, motion, 0., layer.draw(None));
    assert_eq!(bind(&mut stage, &motion), Err("missingMarker"));
    motion.markers.push(dnf_sim::media::Marker {
        frame: 1,
        tag: "shoot".into(),
        values: vec![],
    });
    bind(&mut stage, &motion).unwrap();
    assert_eq!(stage.cues[0].0, When::Frame(1));
    motion.markers.push(motion.markers[0].clone());
    assert_eq!(bind(&mut stage, &motion), Err("invalidMarker"));
    motion.markers.pop();
    stage.duration = Some(50.);
    assert_eq!(bind(&mut stage, &motion), Err("invalidMarker"));
    stage.duration = Some(100.);
    stage.start_frame = 1;
    for f in [-1, 0, 2] {
        motion.markers[0].frame = f;
        assert_eq!(bind(&mut stage, &motion), Err("invalidMarker"));
    }
    assert_eq!(stage.cues.len(), 1);
    for invalid in [
        json!({"at_marker":" "}),
        json!({"at_marker":"shoot","at":30}),
        json!({"at_marker":"shoot","on_hit":true}),
    ] {
        let mut row = s.clone();
        row.manifest["live"]["stages"][0]["fx"][0] = invalid;
        row.manifest["live"]["stages"][0]["fx"][0]["motion"] = json!("shot.ani");
        assert_eq!(Cast::decode(&row, 0).err(), Some("invalidRule"));
    }
    s.manifest["live"]["stages"][0]["objects"][0]["fx"] =
        json!([{"motion":"shot.ani","at_marker":"shoot"}]);
    assert_eq!(Cast::decode(&s, 0).err(), Some("invalidRule"));
}

#[test]
fn attacks_may_follow_actor_markers_but_cannot_mix_clocks_or_share_them_with_children() {
    let mut s = fixture(json!({"stages":[{
        "motion":"cast", "attacks":[{"slot":"punch.atk", "at_marker":"strike"}]}]}));
    let cast = Cast::decode(&s, 0).unwrap();
    let w = world(&REGISTRY, 1, &[]);
    assert_eq!(cast.prepare(&w, w.selection(), &s).err(), Some("missingMarker"));
    for invalid in [
        json!({"at_marker":" "}),
        json!({"at_marker":"strike", "at":1}),
        json!({"at_marker":"strike", "end":90}),
        json!({"at_marker":"strike", "box":[0,0,0,1,1,1]}),
        json!({"at_marker":"strike", "pulses":2,"interval":25}),
    ] {
        let mut row = s.clone();
        row.manifest["live"]["stages"][0]["attacks"][0] = invalid;
        assert_eq!(Cast::decode(&row, 0).err(), Some("invalidRule"));
    }
    s.manifest["live"]["stages"][0]["objects"] = json!([
        {"id":7,"motion":"flight","attacks":[{"slot":"wave.atk", "at_marker":"strike"}]}
    ]);
    assert_eq!(Cast::decode(&s, 0).err(), Some("invalidRule"));
}

#[test]
fn object_paths_require_a_finite_ordered_local_route_within_the_lifetime() {
    let mut s = fixture(json!({"stages":[{"motion":"cast","objects":[
        {"id":7,"motion":"flight","ms":60,"path":[]}
    ]}]}));
    assert!(Cast::decode(&s, 0).is_ok());
    for bad in [
        json!([[0, [0, 0, 0]]]),
        json!([[1, [0, 0, 0]], [30, [1, 2, 3]]]),
        json!([[0, [0, 1, 0]], [30, [1, 2, 3]]]),
        json!([[0, [0, 0, 0]], [30, [1, 2, 3]], [30, [4, 5, 6]]]),
        json!([[0, [0, 0, 0]], [30, [1, 2, 3]], [20, [4, 5, 6]]]),
        json!([[0, [0, 0, 0]], [60.1, [1, 2, 3]]]),
        json!([[0, [0, 0, 0]], [60, [1, 2]]]),
    ] {
        s.manifest["live"]["stages"][0]["objects"][0]["path"] = bad;
        assert_eq!(Cast::decode(&s, 0).err(), Some("invalidRule"));
    }
    s.manifest["live"]["stages"][0]["objects"][0]["path"] =
        json!([[0, [0, 0, 0]], [60, [1, 2, 3]]]);
    let mut cast = Cast::decode(&s, 0).unwrap();
    let obj = &mut cast.stages[0].objects[0];
    obj.path[1].1[1] = f64::NAN;
    assert!(!obj.valid_path());
    obj.path[1] = (f64::INFINITY, [1.; 3]);
    assert!(!obj.valid_path());
    s.manifest["live"]["stages"][0]["objects"][0]["ms"] = Value::Null;
    assert_eq!(Cast::decode(&s, 0).err(), Some("invalidRule"));
}

#[test]
fn object_paths_use_registration_time_and_local_facing_across_actor_turns() {
    static TRIAL: LazyLock<Trial> = LazyLock::new(|| {
        Trial::new(json!({"stages":[
            {"motion":"cast","frame":1,"rate":200,"ms":40,"turn":true,"dx":40,
                "objects":[{"id":7,"motion":"flight","ms":60,"pos":[10,0,0],"reverse":true,
                    "velocity":[5000,0,0],"path":[[0,[0,0,0]],[20,[80,8,10]],[40,[0,0,0]]],
                    "attacks":[{"box":[0,-10,0,10,20,70]}],
                    "fx":[{"motion":"tail","follow":true,"reverse":true,"ms":55}]
                }]},
            {"motion":"recover","rate":50,"turn":true,"ms":25}
        ]}))
    });
    for dir in [-1, 1] {
        let d = f64::from(dir);
        let mut w = world(&*TRIAL, dir, &[110., -110.]);
        assert!(w.input("A", true));
        let cast = w.active().unwrap();
        assert_eq!(
            (cast.frame, cast.rate, cast.elapsed, cast.limit),
            (1, 2., 25., 65.)
        );
        assert_eq!(cast.pose.dir, -dir);
        assert_eq!(w.objects()[0].track.pose.x, 613. - d * 10.);
        w.advance(10.);
        let p = w.objects()[0].track.pose;
        assert_eq!((p.dir, p.x, p.y, p.z), (dir, 613. + d * 30., 259., 5.));
        assert_eq!(w.effects()[0].track.pose.dir, -dir);
        assert!(contacts(&w).is_empty());
        w.advance(10.);
        assert_eq!(w.actor().pose.x, 613. - d * 20.);
        assert_eq!(w.objects()[0].track.pose.x, 613. + d * 70.);
        assert_eq!(contacts(&w), ["t0"]);
        w.advance(20.);
        let recover = w.active().unwrap();
        assert_eq!(
            (recover.frame, recover.rate, recover.pose.dir),
            (0, 0.5, dir)
        );
        assert_eq!(recover.pose.x, 613. - d * 40.);
        w.advance(10.);
        let p = w.objects()[0].track.pose;
        assert_eq!((p.dir, p.x, p.y, p.z), (dir, 613. - d * 10., 255., 0.));
        assert_eq!(w.effects()[0].track.pose.dir, -dir);
        w.advance(15.);
        assert!(w.active().is_none() && w.effects().is_empty() && w.objects().is_empty());
        assert_eq!(contacts(&w), ["t0"]);
    }
}

#[test]
fn delayed_cues_keep_the_executed_branch_facing_after_return_to_idle() {
    static TRIAL: LazyLock<Trial> = LazyLock::new(|| {
        Trial::new(json!({"idle_turn":true,"stages":[
            {"motion":"a","ms":20,"attacks":[{"box":[0,-10,0,120,20,70]}]},
            {"motion":"b","ms":10,"turn":true,"when":"hit"},
            {"motion":"c","ms":20,
                "fx":[{"motion":"flash","reverse":true,"ms":15}],
                "objects":[{"id":7,"motion":"flight","ms":10,"pos":[20,0,0],"reverse":true},
                           {"id":8,"motion":"trail","ms":10,"pos":[30,0,0],"at":25}]}
        ]}))
    });
    for dir in [-1, 1] {
        for (targets, expected, start) in [(&[100.][..], -dir, 30.), (&[][..], dir, 20.)] {
            let mut w = world(&*TRIAL, dir, targets);
            assert!(w.input("A", true));
            w.advance(start);
            assert_eq!(w.active().unwrap().stage.motion, "c");
            assert_eq!(w.actor().pose.dir, expected);
            assert_eq!(w.effects()[0].track.pose.dir, -expected);
            let p = w.objects()[0].track.pose;
            assert_eq!((p.dir, p.x), (-expected, 613. + 20. * f64::from(expected)));
            w.advance(25.);
            assert!(w.active().is_none());
            assert_eq!(w.actor().pose.dir, -expected);
            let p = w.objects()[0].track.pose;
            assert_eq!((p.dir, p.x), (expected, 613. + 30. * f64::from(expected)));
        }
    }
}

#[test]
fn object_motion_replacement_does_not_respawn_or_reset_the_attack() {
    static TRIAL: LazyLock<Trial> = LazyLock::new(|| {
        Trial::new(json!({"stages":[{
            "motion":"cast","ms":100,"objects":[
                {"id":42,"motion":"flight","ms":80,"motion_end":20,"velocity":[500,0,0],
                "attacks":[{"windows":[[0,[[0,-12,0,90,24,80]]],[25,[[0,-12,0,190,24,80]]]]}],
                "fx":[{"motion":"explode","at":20,"ms":35,"follow":true}]}
            ]
        }]}))
    });
    let mut w = world(&*TRIAL, 1, &[90., 200.]);
    assert!(w.input("A", true));
    w.advance(15.);
    let entity = w.objects()[0].track.origin.entity;
    assert!(!w.objects()[0].track.hidden && w.effects().is_empty());
    assert_eq!(contacts(&w), ["t0"]);
    w.advance(5.);
    assert_eq!(w.objects()[0].track.origin.entity, entity);
    assert!(w.objects()[0].track.hidden);
    assert_eq!(w.effects()[0].track.stage.motion, "explode");
    w.advance(15.);
    assert_eq!(contacts(&w), ["t0", "t1"]);
    w.advance(30.);
    assert!(w.effects().is_empty() && w.objects()[0].track.hidden);
    w.advance(35.);
    assert!(w.objects().is_empty() && w.active().is_none());
}

#[test]
fn short_windows_survive_substeps_and_transition_lag_does_not_accumulate() {
    static TRIAL: LazyLock<Trial> = LazyLock::new(|| {
        Trial::new(json!({"stages":[
            {"motion":"a","ms":13.1,"attacks":[{"at":6.2,"end":6.61,"box":[0,-20,0,140,40,110]}]},
            {"motion":"b","ms":12.7},
            {"motion":"c","ms":12.7},
            {"motion":"d","ms":12.7}
        ]}))
    });
    let mut w = world(&*TRIAL, 1, &[100.]);
    assert!(w.input("A", true));
    w.advance(55.);
    assert_eq!(contacts(&w), ["t0"]);
    let hit = w
        .events()
        .iter()
        .find(|e| matches!(e.kind, EventKind::Accept { .. }))
        .unwrap();
    assert!((6.2..6.61).contains(&hit.time));
    let end = w
        .events()
        .iter()
        .find(|e| matches!(e.kind, EventKind::End { .. }))
        .unwrap();
    assert!((51.2..53.7).contains(&end.time));
}

fn passive_catalog(active: SkillRecord) -> (SkillRecord, SkillCatalog) {
    let mut passive = fixture(Value::Null);
    passive.kind = SkillKind::Passive;
    passive.skill = 123;
    passive.cases = json!({"scenarios":[{"type":"fixture"}]});
    let c = passive
        .registration
        .as_mut()
        .unwrap()
        .controls
        .as_mut()
        .unwrap();
    c.primary = Some(452);
    c.demo = Some(vec![452]);
    passive.manifest =
        json!({"live_passive":{"skill":123,"level":2,"primary":452,"kind":"modifier","seq":1}});
    let catalog = SkillCatalog {
        schema: 2,
        source: dnf_catalog::legacy_catalog().source.clone(),
        professions: vec![ProfessionCatalog {
            job: 1,
            branch: 1,
            slug: "test".into(),
            name: "test".into(),
            skills: vec![active, passive.clone()],
        }],
    };
    (passive, catalog)
}

#[test]
fn passive_proof_requires_the_same_profession_and_one_observed_primary() {
    let active = fixture(json!({"stages":[{"motion":"cast"}]}));
    let (mut passive, mut catalog) = passive_catalog(active);
    assert_eq!(
        observed_primary(&passive, &catalog).unwrap().key(),
        SkillKey::new(1, 1, 452)
    );
    for (field, bad) in [
        ("skill", json!(124)),
        ("primary", json!(123)),
        ("level", json!(0)),
        ("kind", json!(" ")),
        ("seq", json!(0)),
    ] {
        let mut invalid = passive.clone();
        invalid.manifest["live_passive"][field] = bad;
        assert!(observed_primary(&invalid, &catalog).is_none());
    }
    passive.branch = 3;
    assert!(observed_primary(&passive, &catalog).is_none());
    passive.branch = 1;
    catalog.professions[0].skills[0].kind = SkillKind::Passive;
    assert!(observed_primary(&passive, &catalog).is_none());
}

fn delegated() -> Value {
    json!({"key":"1:1:452","level":2,"action":15,"stages":[],"mp":17,"cooldown":200,
    "delegated":{"passive":123,"notify_seq":11,"objects":[
        {"id":6,"motion":"device.ani","ms":25,"rate":100,"at":0,"reverse":true},
        {"id":7,"motion":"shot.ani","ms":80,"rate":150,"at":30,"pos":[10,0,0],
         "path":[[0,[0,0,0]],[50,[100,0,0]]],
         "attacks":[{"windows":[[0,[[0,-10,0,10,20,70]]],[55,[]]]}],
         "fx":[{"motion":"burst.ani","ms":25,"on_hit":true}]}
    ]}})
}

fn delegate_trial(live: Value) -> Trial {
    let s = fixture(live);
    let (_, catalog) = passive_catalog(s.clone());
    let cast = Cast::decode_in(&s, 0, &catalog).unwrap();
    Trial(s, cast)
}

fn paired_cast() -> Value {
    json!({"key":"1:1:452","level":2,"action":15,"stages":[
        {"motion":"swing","ms":20,"attacks":[{"at":10,"box":[0,-10,0,100,20,70]}]},
        {"motion":"connected","when":"hit","ms":15},
        {"motion":"missed","when":"miss","ms":15}
    ],"empty":{"key":"1:1:452","level":2,"action":15,"idle_turn":true,"stages":[
        {"motion":"open","frame":1,"rate":200,"turn":true,"ms":20,"dx":20,
         "objects":[{"id":9,"at":30,"motion":"tail.ani","ms":30,
            "attacks":[{"windows":[[0,[[0,-10,0,20,20,70]]],[15,[]]]}]}]},
        {"motion":"recover","ms":5}
    ]}})
}

#[test]
fn empty_room_is_selected_before_contacts_and_preserved_for_delayed_objects() {
    static TRIAL: LazyLock<Trial> = LazyLock::new(|| Trial::new(paired_cast()));
    for dir in [-1, 1] {
        for (dx, next) in [(100., "connected"), (350., "missed")] {
            let mut w = world(&*TRIAL, dir, &[dx]);
            assert!(w.input("A", true));
            assert_eq!(w.active().unwrap().stage.motion, "swing");
            w.advance(20.);
            assert_eq!(w.active().unwrap().stage.motion, next);
            assert_eq!(contacts(&w).is_empty(), next == "missed");
            w.advance(15.);
            assert!(w.active().is_none() && w.objects().is_empty());
        }
        let mut w = world(&*TRIAL, dir, &[]);
        assert!(w.input("A", true));
        assert_eq!(w.active().unwrap().stage.motion, "open");
        w.advance(10.);
        assert_eq!(w.actor().pose.x, 613. - 10. * f64::from(dir));
        w.advance(10.);
        assert_eq!(w.active().unwrap().stage.motion, "recover");
        w.advance(5.);
        assert!(w.active().is_none() && w.objects().is_empty());
        assert_eq!(w.actor().pose.dir, dir);
        w.advance(10.);
        let t = &w.objects()[0].track;
        assert_eq!(t.object, Some(9));
        assert_eq!(t.pose.dir, -dir);
        assert_eq!(t.fields.as_ref().unwrap().len(), 1);
        // A later callback must use the original cast even if the supplied
        // room now has a target. The ordinary route has no object here.
        let occupied = world(&*TRIAL, dir, &[100.]);
        let mut out = vec![];
        TRIAL.event(&occupied, t, Signal::Update, &mut out);
        assert!(matches!(&out[..],[Command::Fields(fields)] if fields.len()==1));
        w.advance(10.);
        assert!(w.objects()[0].track.fields.as_ref().unwrap().is_empty());
        w.advance(15.);
        assert!(w.objects().is_empty() && contacts(&w).is_empty());
    }
}

#[test]
fn empty_recording_is_independent_and_must_match_the_original_request() {
    for (field, bad) in [
        ("key", json!("1:2:452")),
        ("key", Value::Null),
        ("level", json!(3)),
        ("action", json!(16)),
        ("stages", json!([])),
        ("stages", json!([{"motion":"invalid","rate":0}])),
        ("empty", Value::Null),
        ("empty", paired_cast()["empty"].clone()),
    ] {
        let mut live = paired_cast();
        live["empty"][field] = bad;
        assert!(Cast::decode(&fixture(live), 0).is_err(), "{field}");
    }
    let mut live = paired_cast();
    live["empty"] = Value::Null;
    assert!(Cast::decode(&fixture(live), 0).is_err());
    let mut live = paired_cast();
    live.as_object_mut().unwrap().remove("level");
    assert!(Cast::decode(&fixture(live), 0).is_err());
    static TRIAL: LazyLock<Trial> = LazyLock::new(|| {
        let mut live = paired_cast();
        live["empty"]["stages"][1]["motion"] = json!("missing");
        Trial::new(live)
    });
    let mut empty = world(&*TRIAL, 1, &[]);
    assert!(!empty.input("A", true));
    assert!(matches!(
        empty.events().last().unwrap().kind,
        EventKind::RejectCast {
            reason: "missingMotion"
        }
    ));
    assert!(world(&*TRIAL, 1, &[100.]).input("A", true));
}

fn active_device() -> Value {
    let mut live = delegated();
    let d = live["delegated"].as_object_mut().unwrap();
    d.remove("passive");
    d.insert("active".into(), json!(452));
    d.insert("controller_seq".into(), json!(8));
    live
}

#[test]
fn self_driven_objects_require_the_active_controller_and_cannot_prove_a_passive() {
    for (field, bad) in [
        ("active", json!(451)),
        ("controller_seq", json!(0)),
        ("controller_seq", Value::Null),
        ("notify_seq", json!(0)),
        ("passive", json!(123)),
        ("passive", Value::Null),
    ] {
        let mut live = active_device();
        live["delegated"][field] = bad;
        let s = fixture(live);
        let (_, catalog) = passive_catalog(s.clone());
        assert!(Cast::decode_in(&s, 0, &catalog).is_err(), "{field}");
    }
    let mut mixed = delegated();
    mixed["delegated"]["controller_seq"] = json!(8);
    let s = fixture(mixed);
    let (_, catalog) = passive_catalog(s.clone());
    assert!(Cast::decode_in(&s, 0, &catalog).is_err());
    let passive = delegate_trial(delegated());
    assert!(passive.1.permits_demo(123));
    assert!(!passive.1.permits_demo(124));
    static TRIAL: LazyLock<Trial> = LazyLock::new(|| delegate_trial(active_device()));
    assert!(!TRIAL.1.permits_demo(123));
    let mut w = world(&*TRIAL, 1, &[150.]);
    assert!(w.input("A", true));
    assert!(w.active().is_none());
    w.advance(80.);
    assert_eq!(contacts(&w), ["t0"]);
    assert_eq!(w.actor().mp, 9983);
}

#[test]
fn empty_device_retains_its_own_media_and_object_windows() {
    static TRIAL: LazyLock<Trial> = LazyLock::new(|| {
        let mut live = paired_cast();
        live["empty"] = active_device();
        delegate_trial(live)
    });
    assert!(!TRIAL.1.permits_demo(123));
    let mut w = world(&*TRIAL, 1, &[]);
    assert!(w.input("A", true));
    assert!(w.active().is_none());
    w.advance(40.);
    let t = &w.objects()[0].track;
    assert_eq!(t.stage.motion, "shot.ani");
    assert_eq!(t.fields.as_ref().unwrap().len(), 1);
    w.advance(70.);
    assert!(w.objects().is_empty() && contacts(&w).is_empty());
    let mut full = world(&*TRIAL, 1, &[350.]);
    assert!(full.input("A", true));
    assert_eq!(full.active().unwrap().stage.motion, "swing");
}

#[test]
fn delegation_requires_identity_passive_evidence_media_and_known_clocks() {
    let (_, mut catalog) = passive_catalog(fixture(delegated()));
    for (path, bad) in [
        ("/key", Value::Null),
        ("/action", Value::Null),
        ("/level", Value::Null),
        ("/stages", json!([{"motion":"standin"}])),
        ("/delegated/passive", json!(452)),
        ("/delegated/passive", json!(124)),
        ("/delegated/notify_seq", json!(0)),
        ("/delegated/objects", json!([])),
        ("/delegated/objects/0/id", json!(0)),
        ("/delegated/objects/0/ms", Value::Null),
        ("/delegated/objects/0/ms", json!(0)),
        ("/delegated/objects/0/rate", Value::Null),
        ("/delegated/objects/0/at", json!(-1)),
        ("/delegated/objects/0/motion", json!("")),
    ] {
        let mut live = delegated();
        *live.pointer_mut(path).unwrap() = bad;
        assert!(
            Cast::decode_in(&fixture(live), 0, &catalog).is_err(),
            "{path}"
        );
    }
    let mut live = delegated();
    live["delegated"]["objects"][0]
        .as_object_mut()
        .unwrap()
        .remove("at");
    assert!(Cast::decode_in(&fixture(live), 0, &catalog).is_err());
    let mut live = delegated();
    live["delegated"]["objects"][1]["on_hit"] = json!(true);
    assert!(Cast::decode_in(&fixture(live), 0, &catalog).is_err());
    catalog.professions[0].skills[1].level = 0;
    assert_eq!(
        Cast::decode_in(&fixture(delegated()), 0, &catalog).err(),
        Some("preset")
    );
}

#[test]
fn delegated_cast_and_demo_preflight_the_same_preset_before_payment() {
    static TRIAL: LazyLock<Trial> = LazyLock::new(|| delegate_trial(delegated()));
    static MISSING: LazyLock<Trial> = LazyLock::new(|| {
        let mut live = delegated();
        live["delegated"]["objects"][1]["motion"] = json!("missing.ani");
        delegate_trial(live)
    });
    let (passive, catalog) = passive_catalog(TRIAL.0.clone());
    let active = observed_primary(&passive, &catalog).unwrap();
    for level in [None, Some(0), Some(1), Some(2), Some(3)] {
        let mut w = with_preset(&*TRIAL, 1, &[], level);
        let demo = Request {
            key: passive.key(),
            ..w.selection()
        };
        let plan = prepare_selection(&w, demo, &passive, (active, 0, &TRIAL.1));
        if level == Some(2) {
            let plan = plan.unwrap();
            assert_eq!(plan.request.key, active.key());
            assert!(plan.stages.is_empty() && plan.autonomous.len() == 2);
            assert_eq!(plan.cost.mp, 17);
        } else {
            assert_eq!(plan.unwrap_err(), "preset");
            assert!(!w.input("A", true));
            assert_eq!(w.actor().mp, 10000);
            assert!(w.objects().is_empty());
        }
    }
    let mut w = with_preset(&*MISSING, 1, &[], Some(2));
    assert!(!w.input("A", true));
    assert!(matches!(
        w.events().last().unwrap().kind,
        EventKind::RejectCast {
            reason: "missingMotion"
        }
    ));
    w.advance(50.);
    assert_eq!(w.actor().mp, 10000);
    assert_eq!(w.cooldown(452), 0.);
    assert!(w.objects().is_empty());
}

#[test]
fn delegated_cast_requires_an_object_with_a_visible_image() {
    static HIDDEN: LazyLock<Trial> = LazyLock::new(|| {
        let mut live = delegated();
        live["delegated"]["objects"][0]["motion_end"] = json!(0);
        live["delegated"]["objects"][1]["motion"] = json!("boxes.ani");
        delegate_trial(live)
    });
    static VISIBLE: LazyLock<Trial> = LazyLock::new(|| {
        let mut live = delegated();
        live["delegated"]["objects"][0]["motion"] = json!("boxes.ani");
        delegate_trial(live)
    });
    let mut w = with_preset(&*HIDDEN, 1, &[150.], Some(2));
    assert!(!w.input("A", true));
    assert!(matches!(
        w.events().last().unwrap().kind,
        EventKind::RejectCast {
            reason: "missingImage"
        }
    ));
    w.advance(100.);
    assert_eq!(w.actor().mp, 10000);
    assert!(w.objects().is_empty() && w.effects().is_empty() && contacts(&w).is_empty());
    let mut w = with_preset(&*VISIBLE, 1, &[], Some(2));
    assert!(w.input("A", true));
    w.advance(30.);
    assert_eq!(w.objects()[0].track.stage.motion, "shot.ani");
}

#[test]
fn delegated_objects_run_after_paid_completion_without_an_actor_motion() {
    static TRIAL: LazyLock<Trial> = LazyLock::new(|| delegate_trial(delegated()));
    for dir in [-1, 1] {
        for targets in [&[150.][..], &[][..]] {
            let mut w = with_preset(&*TRIAL, dir, targets, Some(2));
            w.advance(100.);
            assert!(w.input("A", true));
            assert!(w.active().is_none());
            assert_eq!(w.actor().mp, 9983);
            assert_eq!(w.cooldown(452), 200.);
            assert_eq!(w.objects()[0].track.pose.dir, -dir);
            assert!(matches!(
                w.events().last().unwrap().kind,
                EventKind::End {
                    reason: "autonomous"
                }
            ));
            assert!(
                !w.events()
                    .iter()
                    .any(|e| matches!(e.kind, EventKind::Motion { .. } | EventKind::Frame { .. }))
            );
            assert!(w.input(if dir == 1 { "left" } else { "right" }, true));
            w.advance(25.);
            assert!(w.objects().is_empty());
            w.advance(5.);
            let shot = &w.objects()[0].track;
            assert_eq!((shot.start, shot.rate, shot.pose.dir), (130., 1.5, dir));
            assert_eq!(shot.pose.x, 613. + 10. * f64::from(dir));
            w.advance(20.);
            assert!(contacts(&w).is_empty());
            assert_eq!(w.objects()[0].track.pose.x, 613. + 50. * f64::from(dir));
            w.advance(30.);
            assert_eq!(contacts(&w).len(), targets.len());
            assert_eq!(w.effects().len(), targets.len());
            w.advance(30.);
            assert!(w.objects().is_empty() && w.effects().is_empty());
            assert!(
                !w.events()
                    .iter()
                    .any(|e| matches!(e.kind, EventKind::Write { .. }))
            );
            assert!(!w.input("A", true));
            assert_eq!(w.actor().mp, 9983);
        }
    }
}

#[test]
fn catalog_exposes_only_supported_routes_and_preserves_the_legacy_import() {
    for s in six_profession_catalog().skills() {
        let k = s.key();
        if s.is_legacy() {
            assert!(registered(k).is_some(), "{k}");
        } else if s.has_linked_observation() {
            let (active, variant, cast) = route(s, 0).unwrap_or_else(|why| panic!("{k}: {why}"));
            assert_eq!(s.controls().primary, Some(active.skill));
            assert!(std::ptr::eq(cast, rule(active, variant).unwrap()));
            assert!(registered(k).is_some());
            for v in 0..s.scenario_count() as u32 {
                assert!(available(k, v), "{k}/{v}");
            }
            assert!(!available(k, s.scenario_count() as u32));
            assert!(rule(s, 0).is_err());
        } else if s.manifest.get("live").is_some() || s.manifest.get("live_passive").is_some() {
            assert!(
                available(k, s.controls().selected),
                "{k}: {:?}",
                route(s, s.controls().selected).err()
            );
        } else {
            assert!(registered(k).is_none(), "{k}");
        }
    }
}

#[test]
fn aggressive_route_latches_the_same_skill_and_cost_at_cast_start() {
    fn paired() -> SkillRecord {
        let mut s = fixture(json!({
            "key":"14:5:309","action":164,"level":2,"cubes":2,
            "stages":[{"motion":"first"},{"motion":"second"}],
            "aggressive":{
                "key":"14:5:309","action":164,"level":2,
                "stages":[{"motion":"slam"}]
            }
        }));
        s.job = 14;
        s.branch = 5;
        s.skill = 309;
        s.action = Some(164);
        s
    }
    let s = paired();
    let cast = Cast::decode(&s, 0).unwrap();
    for (released, first, count) in [(false, "first", 2), (true, "slam", 1)] {
        let mut config = settings(1, &[], None);
        config.selection.key = s.key();
        config.initial.insert("infighterAggressive", f64::from(released));
        let w = World::new(Arc::new(Media), &REGISTRY, config);
        let plan = cast.prepare(&w, w.selection(), &s).unwrap();
        assert_eq!(plan.stages.len(), count);
        assert_eq!(plan.stages[0].motion, first);
        assert_eq!(plan.cost.cubes, 2);
        let tagged = plan.stages[0].cues.iter().any(|(_, op)| {
            matches!(op, Command::Local(AGGRESSIVE_ROUTE, 1.))
        });
        assert_eq!(tagged, released);
    }
    for (field, invalid) in [
        ("key", json!("14:5:311")),
        ("level", json!(3)),
        ("action", json!(165)),
        ("cubes", json!(0)),
        ("stages", json!([])),
        ("aggressive", json!({})),
        ("empty", json!({})),
    ] {
        let mut s = paired();
        s.manifest["live"]["aggressive"][field] = invalid;
        assert!(Cast::decode(&s, 0).is_err(), "{field}");
    }
    let mut s = paired();
    s.skill = 304;
    assert!(Cast::decode(&s, 0).is_err());
}
