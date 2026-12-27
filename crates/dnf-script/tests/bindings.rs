use dnf_core::SkillKey;
use dnf_script::{ObjectScript, SkillScript, SoundScript, parse_document};

fn skill(source: &str) -> Result<SkillScript, dnf_script::ParseError> {
    SkillScript::from_block(&parse_document(source)?.blocks[0])
}

#[test]
fn bindings_use_qualified_keys_and_keep_separate_slot_spaces() {
    let source = r#"skill "1:2:1" schema 1 {
        source "fighter/charge.skl"
        motion "11" "throw.ani"
        attack "11" "charge.atk"
        motion "idle" "stay.ani"
        object 20000
        clip "fx/start.ani"
        voice "FT_START"
    }"#;
    let s = skill(source).unwrap();
    assert_eq!(s.key, SkillKey::new(1, 2, 1));
    assert_eq!(s.motions["11"], "throw.ani");
    assert_eq!(s.attacks["11"], "charge.atk");
    assert_eq!(s.voices, ["FT_START"]);
    assert_eq!(s.objects, [20000]);
    assert!(skill(&source.replace("1:2:1", "1:1")).is_err());
    assert!(skill(&source.replace("idle", "11")).is_err());
    assert!(skill(&source.replace("schema 1", "schema 2")).is_err());
    assert!(skill(&source.replace("object 20000", "object -1")).is_err());
    assert!(skill(&source.replace("clip ", "typo ")).is_err());
}

#[test]
fn object_tracks_and_weighted_choices_retain_source_order() {
    let doc = parse_document(
        r#"object "42" schema 1 {
       source "projectile.obj"
       motion "base.ani"
       motion "other.ani"
       attack "hit.atk"
       sound "THROW"
    }
    sound "THROW" schema 1 {
       choice "A" 40
       choice "B" 50
       choice null 10
    }"#,
    )
    .unwrap();
    let obj = ObjectScript::from_block(&doc.blocks[0]).unwrap();
    assert_eq!(obj.id, 42);
    assert_eq!(obj.motions, ["base.ani", "other.ani"]);
    assert_eq!(obj.sounds, ["THROW"]);
    let sound = SoundScript::from_block(&doc.blocks[1]).unwrap();
    assert_eq!(
        sound.choices,
        vec![(Some("A".into()), 40), (Some("B".into()), 50), (None, 10)]
    );
    let invalid =
        parse_document("sound \"BAD\" schema 1 {\nfile \"foo.ogg\"\nmember \"foo\"\n}").unwrap();
    assert!(SoundScript::from_block(&invalid.blocks[0]).is_err());
}
