//! Audio mixer and original sound-pack reader boundary.
//!
//! The bytes are read from the copied original SoundPacks NPKs by
//! `ResourceLibrary::find_audio`; this crate only handles OGG/Vorbis playback.

use std::{io::Cursor, num::NonZeroU32};

use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Source, mixer::Mixer};
use thiserror::Error;

mod prepared;
mod voices;
pub use prepared::{CueSource, PreparedCue};
pub use voices::{ActiveCues, Cue};

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("audio output unavailable: {0}")]
    Output(String),
    #[error("cannot decode OGG/Vorbis: {0}")]
    Decode(String),
}

pub struct AudioEngine {
    mixer: Mixer,
    rate: NonZeroU32,
    // Keep the device alive for normal playback. An offline run owns only
    // the mixer and its sample clock, without opening any output device.
    _stream: Option<MixerDeviceSink>,
}

/// Dropping the handle stops this loop without cutting off other players.
pub struct LoopingCue {
    _player: Player,
}

fn loop_source(decoder: Decoder<Cursor<Vec<u8>>>) -> Result<impl Source<Item = f32>, AudioError> {
    // The SACRI_LOOP Vorbis decoder initially reports a span of zero.
    // Repeating it directly caches an empty stream. Decode the short cue
    // once so the repeating source starts with a real sample buffer.
    let channels = decoder.channels();
    let rate = decoder.sample_rate();
    let samples: Vec<_> = decoder.collect();
    if samples.is_empty() {
        return Err(AudioError::Decode("empty loop".into()));
    }
    Ok(rodio::buffer::SamplesBuffer::new(channels, rate, samples).repeat_infinite())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OggProbe {
    pub channels: u32,
    pub sample_rate: u32,
    pub duration_ms: Option<f64>,
}

pub fn probe_ogg(bytes: &[u8]) -> Result<OggProbe, AudioError> {
    let decoder = Decoder::try_from(Cursor::new(bytes.to_vec()))
        .map_err(|error| AudioError::Decode(error.to_string()))?;
    Ok(OggProbe {
        channels: u32::from(decoder.channels().get()),
        sample_rate: decoder.sample_rate().get(),
        duration_ms: decoder
            .total_duration()
            .map(|value| value.as_secs_f64() * 1000.0),
    })
}

impl AudioEngine {
    pub fn open_default() -> Result<Self, AudioError> {
        let stream = DeviceSinkBuilder::open_default_sink()
            .map_err(|error| AudioError::Output(error.to_string()))?;
        Ok(Self {
            mixer: stream.mixer().clone(),
            rate: stream.config().sample_rate(),
            _stream: Some(stream),
        })
    }

    /// Tap the same stereo mixer that handles live cues, before any device
    /// or OS gain. Each pull advances its clock exactly one stereo frame.
    pub fn offline_stereo(rate: NonZeroU32) -> (Self, impl Iterator<Item = [f32; 2]>) {
        let channels = 2.try_into().unwrap();
        let (mixer, mut frames) = rodio::mixer::mixer(channels, rate);
        // Keep the clock running across quiet intervals between cues.
        mixer.add(rodio::source::Zero::new(channels, rate));
        (
            Self {
                mixer,
                rate,
                _stream: None,
            },
            std::iter::from_fn(move || Some([frames.next()?, frames.next()?])),
        )
    }

    /// Decode an original OGG/Vorbis sound-pack entry and start it on the
    /// default output. Each cue gets its own detached Player so cues overlap
    /// naturally (as the original rollback ledger records them on one clock).
    pub fn play_ogg(&self, bytes: Vec<u8>) -> Result<(), AudioError> {
        self.play_cue(bytes, 1.)
    }
    pub fn play_cue(&self, bytes: Vec<u8>, gain: f32) -> Result<(), AudioError> {
        let (player, decoder) = self.cue(bytes, gain)?;
        player.append(decoder);
        player.detach();
        Ok(())
    }
    pub fn play_loop(&self, bytes: Vec<u8>, gain: f32) -> Result<LoopingCue, AudioError> {
        let (player, decoder) = self.cue(bytes, gain)?;
        player.append(loop_source(decoder)?);
        Ok(LoopingCue { _player: player })
    }
    fn cue(
        &self,
        bytes: Vec<u8>,
        gain: f32,
    ) -> Result<(Player, Decoder<Cursor<Vec<u8>>>), AudioError> {
        let decoder = Decoder::try_from(Cursor::new(bytes))
            .map_err(|error| AudioError::Decode(error.to_string()))?;
        let player = Player::connect_new(&self.mixer);
        player.set_volume(gain.clamp(0., 1.));
        Ok((player, decoder))
    }
}

#[test]
fn thirst_charge_produces_audible_samples_and_wraps_at_the_end_of_the_ogg() {
    use dnf_assets::library::{PackDirs, ResourceLibrary};
    let root = std::env::var_os("DNF_RESOURCE_ROOT")
        .filter(|p| !p.is_empty())
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/115us")
        });
    let dirs = PackDirs::defaults(&root);
    if !dirs.images.is_dir() || !dirs.sounds.is_dir() {
        return;
    }
    let library = ResourceLibrary::open_embedded(&dirs).unwrap();
    let (data, _) = library
        .find_audio("sounds/char/swordman/effect/sacri_loop.ogg")
        .unwrap();
    let decode = || Decoder::try_from(Cursor::new(data.to_vec())).unwrap();
    let first: Vec<_> = decode().collect();
    assert!(first.iter().take(4410).any(|v| v.abs() > 0.001));
    let actual = loop_source(decode()).unwrap().take(first.len() + 4410);
    assert!(actual.eq(first.iter().chain(&first[..4410]).copied()));
}

/// 0:103 cue keys -> OGG entry paths in the copied 115us SoundPacks.
/// Values come from `authored/0/103/3/audio.json` `sources` (file field).
pub fn file_for_cue(key: &str) -> Option<&'static str> {
    Some(match key {
        "BLOODSWORD_READY" => "sounds/char/swordman/effect/bloodsword_ready.ogg",
        "SM_BOONGSAN" => "sounds/char/swordman/sm_boongsan.ogg",
        "BLOODSWORD" => "sounds/char/swordman/effect/bloodsword.ogg",
        "SQUARESWDB" => "sounds/char/swordman/weapon/sqrswdb.ogg",
        "SQUARESWDB_HIT" => "sounds/char/swordman/weapon/sqrswdb_hit.ogg",
        "P_BLOODR_FIRE" => "sounds/char/swordman/effect/p_bloodr_fire.ogg",
        "FIRE_PILLAR_HIT" => "sounds/effect/magic/fire_pillarhit.ogg",
        _ => return None,
    })
}
