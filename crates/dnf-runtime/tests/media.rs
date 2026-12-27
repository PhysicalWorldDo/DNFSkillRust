use dnf_runtime::Media;
use dnf_sim::media::Library;

#[test]
fn prepared_data_separates_characters_and_preserves_frame_signals() {
    let media = Media::embedded().unwrap();
    let k = "1:2:1".parse().unwrap();
    let m = media.motion(k, "47", 1.678).unwrap();
    assert!(m.clock.path.ends_with("shouldercharge.ani"));
    assert_eq!(m.clock.frames[1].start_ms, 59.);
    assert_eq!(m.clock.frames[1].attack_boxes.len(), 1);
    assert_eq!(m.cues[0].key, "R_SHOULDER_DASH");
    assert!(media.motion(k, "0", 1.).is_none());
    assert_eq!(
        media
            .motion("0:2:1".parse().unwrap(), "0", 1.)
            .unwrap()
            .clock
            .duration_ms,
        20_000.
    );
    assert_eq!(
        media
            .table("0:1:46".parse().unwrap(), "attackInfo3")
            .unwrap()
            .launch,
        300.
    );
    assert_eq!(
        media.object_motion(20028, 0).unwrap().rsplit('/').next(),
        Some("gorecrossend_00.ani")
    );
    assert_eq!(media.sound("RG_FT_BTD_02", 88).unwrap().keys.len(), 0);
    assert_eq!(media.sound("G_LOWKICK", 0).unwrap().keys.len(), 2);
}
