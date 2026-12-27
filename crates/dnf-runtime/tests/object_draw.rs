use dnf_core::SkillKey;
use dnf_runtime::Media;
use dnf_script::{
    FrameScript, LayerScript, MotionScript, ObjectScript, ScriptSet, SkillScript, Value,
    ast::NumberValue,
};
use dnf_sim::{
    media::Library,
    rule::{Command, Effect, ObjectDrawRule, Plan, Request, Rules, Signal, Spawn, When},
    world::{EventKind, Settings, Track, World},
};
use std::sync::Arc;

const KEY: SkillKey = SkillKey::new(6, 1, 75);
const RULE: ObjectDrawRule<'static> = ObjectDrawRule {
    object: 26129,
    parent: "passiveobject/character/thief/animation/verticalspiralex/exp_dodge.ani",
    frame: 0,
    slot: 2,
    child: "passiveobject/character/thief/animation/verticalspiralex/bottom_broken.ani",
    args: [0., 0., -1000.],
};

fn explicit() -> Effect {
    let mut effect = Effect::new(RULE.child).rate(1.);
    effect.life = Some(1045.917);
    effect
}

fn object() -> Spawn {
    Spawn::new(RULE.object, "")
        .path(RULE.parent)
        .life(802.855)
        .on(When::Time(0.551), explicit())
}

fn bound() -> Spawn {
    let mut obj = object();
    assert!(obj.replace_draw_only_object(0, RULE));
    obj
}

struct Fixture(fn() -> Vec<Spawn>);
impl Rules for Fixture {
    fn prepare(&self, _: &World, _: Request) -> Result<Plan, &'static str> {
        unreachable!()
    }
    fn init(&self, _: &World) -> Vec<Command> {
        (self.0)().into_iter().map(Command::from).collect()
    }
    fn event(&self, w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
        if signal == Signal::Clock && t.object.is_some() && t.frame < 0 {
            out.push(Command::ClockAt(w.now() - t.start));
        }
    }
}

fn start(media: Arc<Media>, rules: &'static Fixture) -> World {
    let mut world = World::new(
        media,
        rules,
        Settings {
            selection: Request {
                key: KEY,
                variant: 0,
                level: 23,
                linked: false,
                finish: false,
            },
            actor: Default::default(),
            targets: vec![],
            step_ms: 4.,
            update_steps: vec![],
            seed: 1,
            critical_chance: 0.,
            initial: Default::default(),
        },
    );
    world.advance(4.);
    world
}

fn heights(w: &World) -> Vec<f64> {
    w.effects()
        .iter()
        .filter(|fx| fx.track.motion.clock.path == RULE.child)
        .map(|fx| fx.track.pose.z)
        .collect()
}

fn number(value: f64) -> Value {
    Value::Number(NumberValue {
        raw: value.to_string(),
        value,
        unit: None,
    })
}

// One ordinary child and four independent rules all reference the same ANI.
// This fixture works without any of the local practice assets.
fn scripts() -> ScriptSet {
    let mut set = ScriptSet::default();
    set.skills.insert(
        KEY,
        SkillScript {
            key: KEY,
            source: "test.skl".into(),
            motions: Default::default(),
            attacks: Default::default(),
            clips: vec![],
            objects: vec![RULE.object],
            voices: vec![],
            effects: vec![],
            cues: Default::default(),
        },
    );
    set.objects.insert(
        RULE.object,
        ObjectScript {
            id: RULE.object,
            source: "test.obj".into(),
            motions: vec![RULE.parent.into()],
            attacks: vec![],
            sounds: vec![],
        },
    );
    for id in [RULE.parent, RULE.child] {
        set.motions.insert(
            id.into(),
            MotionScript {
                id: id.into(),
                source: Some(id.into()),
                schema: 1,
                frames: (0..2)
                    .map(|index| FrameScript {
                        index,
                        duration_ms: 40.,
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            },
        );
    }
    let parent = set.motions.get_mut(RULE.parent).unwrap();
    for (order, z) in [0., -1., -1000., -3., -4.].into_iter().enumerate() {
        parent.layers.push(LayerScript {
            name: format!("layer{order}"),
            order: order as i32,
            start_frame: i32::from(order == 4),
            kind: if order == 0 {
                "add"
            } else {
                "create-draw-only-object"
            }
            .into(),
            clip: RULE.child.into(),
            follow: "actor".into(),
            args: vec![number(0.), number(0.), number(z)],
            ..Default::default()
        });
    }
    set
}

fn media(set: ScriptSet) -> Arc<Media> {
    Arc::new(Media::new(Arc::new(set)))
}

#[test]
fn only_the_bound_slot_of_one_object_is_replaced() {
    let m = media(scripts());
    assert_eq!(m.object_draw_index(KEY, RULE), Some(1));
    let mut w = start(
        m.clone(),
        &Fixture(|| {
            vec![
                bound().on(When::Time(0.551), explicit().at(0., 0., 8.)),
                object(),
            ]
        }),
    );
    assert_eq!(heights(&w), [-1., -3., 0., 8., -1., -1000., -3., 0.]);
    w.advance(36.);
    assert!(heights(&w).ends_with(&[-4., -4.]));
    assert_eq!(m.resolve(KEY, RULE.parent).unwrap().layers[0].kind, "add");
    assert_eq!(m.draws(RULE.parent, RULE.frame).len(), 3);
}

#[test]
fn revisiting_the_same_parent_frame_allocates_again() {
    let w = start(
        media(scripts()),
        &Fixture(|| {
            let mut obj = Spawn::new(RULE.object, "")
                .path(RULE.parent)
                .on(When::Enter, Command::Local("liveObject", 1.))
                .on(When::Enter, explicit())
                .on(When::Enter, Command::Seek(0));
            assert!(obj.replace_draw_only_object(1, RULE));
            vec![obj]
        }),
    );
    assert_eq!(heights(&w), [-1., -3., 0., -1., -1000., -3.]);
}

#[test]
fn restarting_motion_before_the_bound_frame_restores_its_rule() {
    let mut w = start(
        media(scripts()),
        &Fixture(|| {
            let mut obj = object();
            obj.stage.cues[0].0 = When::Time(40.);
            let rule = ObjectDrawRule {
                frame: 1,
                slot: 4,
                args: [0., 0., -4.],
                ..RULE
            };
            assert!(obj.replace_draw_only_object(0, rule));
            let restarted = obj
                .clone()
                .on(When::Enter, Command::ObjectMotion(RULE.parent.into(), 1.));
            vec![obj, restarted]
        }),
    );
    w.advance(36.);
    assert!(heights(&w).ends_with(&[0.]));
    assert!(!heights(&w).contains(&-4.));
    w.advance(4.);
    assert!(heights(&w).ends_with(&[-4., 0.]));
}

#[test]
fn unverified_metadata_does_not_authorize_replacement() {
    let m = media(scripts());
    let mismatches: &[fn(&mut ObjectDrawRule<'static>)] = &[
        |r| r.object += 1,
        |r| r.parent = RULE.child,
        |r| r.child = "bottom_broken.ani",
        |r| r.child = RULE.parent,
        |r| r.frame = 1,
        |r| r.slot = 1,
        |r| r.slot = 5,
        |r| r.args = [0.; 3],
    ];
    for change in mismatches {
        let mut rule = RULE;
        change(&mut rule);
        assert_eq!(m.object_draw_index(KEY, rule), None, "{rule:?}");
    }
    assert_eq!(m.object_draw_index(SkillKey::new(6, 1, 76), RULE), None);
    let reject = |change: fn(&mut ScriptSet)| {
        let mut set = scripts();
        change(&mut set);
        assert_eq!(media(set).object_draw_index(KEY, RULE), None);
    };
    reject(|s| s.skills.get_mut(&KEY).unwrap().objects.clear());
    reject(|s| s.objects.get_mut(&RULE.object).unwrap().motions.clear());
    reject(|s| s.motions.get_mut(RULE.child).unwrap().source = None);
    reject(|s| s.motions.get_mut(RULE.parent).unwrap().source = Some(RULE.child.into()));
    reject(|s| s.motions.get_mut(RULE.parent).unwrap().layers[1].order = 2);
    let invalid_rules: &[fn(&mut LayerScript)] = &[
        |l| l.order = 1,
        |l| l.name = "layer1".into(),
        |l| l.kind = "add".into(),
        |l| l.kind += "-follow-parent",
        |l| l.clip = RULE.child.replace('/', "\\"),
        |l| l.follow = "world".into(),
        |l| l.layer_id = Some(2),
        |l| l.start_frame = -1,
        |l| l.args[0] = Value::Word("0".into()),
        |l| l.args.push(number(0.)),
        |l| l.args.truncate(2),
        |l| {
            if let Value::Number(n) = &mut l.args[2] {
                n.unit = Some("px".into());
            }
        },
    ];
    for change in invalid_rules {
        let mut set = scripts();
        change(&mut set.motions.get_mut(RULE.parent).unwrap().layers[2]);
        assert_eq!(media(set).object_draw_index(KEY, RULE), None);
    }
}

#[test]
fn a_different_missing_or_late_cue_cannot_hide_the_template() {
    assert!(!object().replace_draw_only_object(1, RULE));
    assert!(!object().path(RULE.child).replace_draw_only_object(0, RULE));
    assert!(!object().draw_first().replace_draw_only_object(0, RULE));
    assert!(!bound().replace_draw_only_object(0, RULE));
    for (when, fx) in [
        (When::Contact, explicit()),
        (When::Enter, Effect::new(RULE.child)),
        (
            When::Enter,
            Effect {
                name: RULE.parent.into(),
                ..explicit()
            },
        ),
        (When::Enter, explicit().attach()),
        (When::Time(900.), explicit()),
        (When::Time(0.), explicit().rate(0.)),
    ] {
        let mut obj = object().on(when, fx);
        assert!(!obj.replace_draw_only_object(1, RULE));
    }
    let w = start(
        media(scripts()),
        &Fixture(|| {
            let mut changed = bound();
            changed.stage.cues[0].1 = explicit().at(0., 0., 2.).into();
            let mut different = bound();
            different.id += 1;
            let mut late = object();
            late.stage.cues[0].0 = When::Time(8.);
            assert!(late.replace_draw_only_object(0, RULE));
            vec![changed, different, late]
        }),
    );
    assert_eq!(
        heights(&w),
        [-1., -1000., -3., 2., -1., -1000., -3., 0., -1., -1000., -3.]
    );
}

#[test]
fn measured_floor_draw_outlives_object_and_releases_once() {
    let media = Arc::new(Media::embedded().unwrap());
    assert_eq!(media.object_draw_index(KEY, RULE), Some(0));
    let original = start(media.clone(), &Fixture(|| vec![object()]));
    assert_eq!(heights(&original), [-1000., 0.]);
    let mut w = start(media, &Fixture(|| vec![bound()]));
    assert_eq!(heights(&w), [0.]);
    w.advance(1044.);
    assert!(w.objects().is_empty());
    assert_eq!(heights(&w), [0.]);
    w.advance(4.);
    assert!(heights(&w).is_empty());
    let events: Vec<_> = w
        .events()
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::FxCreate { path } if path == RULE.child => Some(("create", e.time)),
            EventKind::FxRelease { path } if path == RULE.child => Some(("release", e.time)),
            _ => None,
        })
        .collect();
    assert_eq!(events, [("create", 4.), ("release", 1052.)]);
}
