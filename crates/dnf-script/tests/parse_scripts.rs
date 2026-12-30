use std::path::PathBuf;

use dnf_core::Box6;
use dnf_script::{BlendMode, FlipMode, ScriptSet, Value, parse_document};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

#[test]
fn parses_the_project_motion_and_attack_scripts() {
    let set = ScriptSet::load_dir(&fixtures()).unwrap();
    assert_eq!(set.motions.len(), 1);
    assert_eq!(set.attacks.len(), 1);

    let motion = set.motion("DEMO_SLASH").unwrap();
    assert_eq!(motion.schema, 1);
    assert_eq!(motion.frames.len(), 1);
    let frame = &motion.frames[0];
    assert_eq!(frame.index, 0);
    assert_eq!(frame.duration_ms, 100.0);
    assert_eq!(frame.images[0].path, "sprite/.../demo_slash.img");
    assert_eq!(frame.images[0].index, 3);
    assert_eq!(frame.offset, [-30.0, 12.0]);
    assert_eq!(frame.scale, [1.2, 0.8]);
    assert!((frame.rotation_rad - (-15.0_f32).to_radians()).abs() < 1e-6);
    assert_eq!(frame.alpha, 0.5);
    assert_eq!(frame.blend, BlendMode::Additive);
    assert_eq!(frame.flip, FlipMode::Horizontal);
    assert_eq!(
        frame.attack_boxes,
        vec![Box6::new(-10.0, 0.0, 0.0, 20.0, 10.0, 30.0)]
    );
    assert_eq!(
        frame.damage_boxes,
        vec![Box6::new(-2.0, 0.0, 0.0, 4.0, 2.0, 8.0)]
    );
    assert_eq!(frame.events[0].tag, "play sound");
    assert_eq!(
        frame.events[0].args,
        vec![Value::String("BLOODSWORD".into())]
    );

    assert_eq!(motion.layers.len(), 1);
    assert_eq!(motion.layers[0].order, 10);
    assert_eq!(motion.layers[0].layer_id, Some(10001));
    assert_eq!(motion.layers[0].follow, "actor");
    assert_eq!(motion.layers[0].kind, "add");

    let attack = set.attack("demo_slash").unwrap();
    assert_eq!(attack.properties.len(), 3);
    assert_eq!(attack.properties[0].tag, "push aside");
    assert_eq!(attack.properties[0].args[0].as_i64(), Some(30));
    assert_eq!(attack.properties[2].args.len(), 2);
}

#[test]
fn palettes_are_optional_on_frames_and_avatar_layers() {
    let source = r#"
        motion "pose" schema 1 {
            frame 0 {
                time 10ms
                image "prop.img" 0
            }
            frame 1 {
                time 10ms
                image "prop.img" 0
                palette 8
            }
        }
        character "avatar" schema 1 {
            job 1
            weapon "fixture"
            body-pattern "body%04d.img"
            layer "skin" {
                image "body0000.img"
                palette 11
            }
            layer "hat" {
                order 1
                image "hat.img"
            }
        }
    "#;
    let doc = parse_document(source).unwrap();
    let motion = dnf_script::MotionScript::from_block(&doc.blocks[0]).unwrap();
    let avatar = dnf_script::CharacterScript::from_block(&doc.blocks[1]).unwrap();
    assert_eq!(motion.frames[0].palette, 0);
    assert_eq!(motion.frames[1].palette, 8);
    assert_eq!(avatar.layers[0].palette, 11);
    assert_eq!(avatar.layers[1].palette, 0);
    let bad = parse_document(&source.replace("palette ", "palette -")).unwrap();
    assert!(dnf_script::MotionScript::from_block(&bad.blocks[0]).is_err());
    assert!(dnf_script::CharacterScript::from_block(&bad.blocks[1]).is_err());
}

#[test]
fn semantic_errors_name_the_unknown_field() {
    let doc = parse_document(
        "motion \"x\" schema 1 {\n frame 0 {\n  mystery 1\n  time 10ms\n  image \"a\" 0\n }\n}\n",
    )
    .unwrap();
    let err = dnf_script::MotionScript::from_block(&doc.blocks[0]).unwrap_err();
    assert!(err.message.contains("mystery"), "{err}");
    assert_eq!(err.span.line, 3);
}

#[test]
fn graphic_effects_distinguish_dodge_from_lineardodge() {
    let doc = parse_document(
        r#"motion "shell" schema 1 {
            frame 0 {
                time 24ms
                event "image property: graphic effect" "LINEARDODGE"
            }
            frame 1 {
                time 24ms
                event "image property: graphic effect" "DODGE"
            }
            frame 2 {
                time 24ms
                event "graphic effect" "DODGE"
            }
        }"#,
    )
    .unwrap();
    let motion = dnf_script::MotionScript::from_block(&doc.blocks[0]).unwrap();
    assert_eq!(motion.frames[0].blend, BlendMode::Additive);
    assert_eq!(motion.frames[1].blend, BlendMode::Dodge);
    assert_eq!(motion.frames[2].blend, BlendMode::Dodge);
}

#[test]
fn reads_native_flip_events_from_converted_ani() {
    let doc = parse_document(
        "motion \"x\" schema 1 {\n frame 0 {\n  time 10ms\n  event \"flip type\" \"ALL\"\n }\n frame 1 {\n  time 10ms\n  event \"image property: flip type\" \"VERTICAL\"\n }\n}\n",
    ).unwrap();
    let motion = dnf_script::MotionScript::from_block(&doc.blocks[0]).unwrap();
    assert_eq!(motion.frames[0].flip, FlipMode::Both);
    assert_eq!(motion.frames[1].flip, FlipMode::Vertical);
    assert_eq!(motion.frames[0].events[0].tag, "flip type");
}
