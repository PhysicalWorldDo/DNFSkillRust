use dnf_assets::library::{PackDirs, ResourceLibrary};
use dnf_audio::{ActiveCues, AudioEngine, Cue};
use rodio::{Decoder, Source, conversions::SampleRateConverter};
use std::{io::Cursor, path::PathBuf};

#[test]
fn infighter_tension_and_cast_variants_play_from_the_cn_effects_pack() {
    let root = std::env::var_os("DNF_RESOURCE_ROOT")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../resources/115us"));
    let dirs = PackDirs::defaults(&root);
    let pack = "sounds_char_priest_f_effect_cn115.npk";
    if !dirs.sounds.join(pack).is_file() {
        return;
    }
    let resources = ResourceLibrary::open_embedded(&dirs).unwrap();
    for group in ["tension", "tension_cast"] {
        for n in 1..=5 {
            let file = format!("sounds/char/priest_f/effect/infighter_f_{group}_{n:02}.ogg");
            let (data, path) = resources
                .find_audio(&file)
                .unwrap_or_else(|| panic!("{file}"));
            assert!(path.ends_with(pack), "{file} routed to {}", path.display());
            let mut audio = Decoder::try_from(Cursor::new(data.to_vec())).unwrap();
            assert!(audio.any(|v| v.abs() > 0.001), "silent cue {file}");
        }
    }
}

#[test]
fn hollow_back_preserves_resampling_phase_across_vorbis_packets() {
    let root = std::env::var_os("DNF_RESOURCE_ROOT")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../resources/115us"));
    let dirs = PackDirs::defaults(&root);
    if !dirs
        .sounds
        .join("sounds_char_priest_f_effect_cn115.npk")
        .is_file()
    {
        return;
    }
    let resources = ResourceLibrary::open_embedded(&dirs).unwrap();
    let (bytes, _) = resources
        .find_audio("sounds/char/priest_f/effect/infighter_f_hollow_back_ready.ogg")
        .unwrap();
    let decoder = Decoder::try_from(Cursor::new(bytes.to_vec())).unwrap();
    let (channels, original) = (decoder.channels(), decoder.sample_rate());
    assert_eq!((channels.get(), original.get()), (1, 44100));
    let rate = 48000.try_into().unwrap();
    let (engine, mut frames) = AudioEngine::offline_stereo(rate);
    let mut playing = ActiveCues::default();
    let cue = Cue {
        key: "INFIGHTER_F_HOLLOW_BACK_READY",
        gain: 1.,
        pan: -0.5,
        duplicate_limit: None,
    };
    assert!(playing.play(&engine, cue, bytes).unwrap());
    // Reference converts the entire flattened signal with one interpolation
    // clock. Even a single inserted frame shifts all remaining transients.
    let reference = SampleRateConverter::new(
        decoder.collect::<Vec<_>>().into_iter(),
        original,
        rate,
        channels,
    );
    for (index, sample) in reference.enumerate() {
        assert_eq!(frames.next(), Some([sample, sample * 0.5]), "frame {index}");
    }
    assert_eq!(frames.next(), Some([0.; 2]));
}
