//! Short cues can be prepared without a device. Only the playback thread
//! creates players, applies voice limits and starts or stops live sounds.
use super::{ActiveCues, AudioEngine, AudioError, Cue, LoopingCue};
use rodio::{ChannelCount, Decoder, Player, SampleRate, Source, buffer::SamplesBuffer};
use std::{io::Cursor, mem::size_of_val, sync::Arc, time::Duration};

/// Cheap clones have independent read positions and share the PCM.
#[derive(Clone)]
pub struct PreparedCue {
    pcm: SamplesBuffer,
    // The normal rodio mixer reinitializes its resampler at decoder span
    // boundaries. Keep the original span lengths, including an initial 0.
    spans: Arc<[(usize, Option<usize>)]>,
    position: usize,
    duration: Option<Duration>,
}

impl PreparedCue {
    pub fn storage_bytes(&self) -> usize {
        (self.pcm.len() + self.position) * size_of::<f32>() + size_of_val(self.spans.as_ref())
    }

    /// Leave oversized or variable-format streams on the regular streaming path.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > 1024 * 1024 {
            return None;
        }
        let mut decoder = Decoder::try_from(Cursor::new(bytes.to_vec())).ok()?;
        let channels = decoder.channels();
        let rate = decoder.sample_rate();
        let duration = decoder.total_duration();
        let mut samples = Vec::new();
        let mut spans = vec![(0, decoder.current_span_len())];
        while let Some(sample) = decoder.next() {
            if samples.len() >= 512 * 1024
                || decoder.channels() != channels
                || decoder.sample_rate() != rate
            {
                return None;
            }
            samples.push(sample);
            let span = decoder.current_span_len();
            if spans.last()?.1 != span {
                if spans.len() >= 4096 {
                    return None;
                }
                spans.push((samples.len(), span));
            }
        }
        if samples.is_empty() {
            return None;
        }
        Some(Self {
            pcm: SamplesBuffer::new(channels, rate, samples),
            spans: spans.into(),
            position: 0,
            duration,
        })
    }
}

impl Iterator for PreparedCue {
    type Item = f32;
    fn next(&mut self) -> Option<Self::Item> {
        let sample = self.pcm.next()?;
        self.position += 1;
        Some(sample)
    }
}

impl Source for PreparedCue {
    fn current_span_len(&self) -> Option<usize> {
        let end = self
            .spans
            .partition_point(|(offset, _)| *offset <= self.position);
        self.spans[end - 1].1
    }
    fn channels(&self) -> ChannelCount {
        self.pcm.channels()
    }
    fn sample_rate(&self) -> SampleRate {
        self.pcm.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.duration
    }
}

pub enum CueSource<'a> {
    Encoded(&'a [u8]),
    Prepared(PreparedCue),
}

impl CueSource<'_> {
    pub fn play(self, engine: &AudioEngine, gain: f32) -> Result<(), AudioError> {
        match self {
            Self::Encoded(data) => engine.play_cue(data.to_vec(), gain),
            Self::Prepared(src) => {
                let player = Player::connect_new(&engine.mixer);
                player.set_volume(gain.clamp(0., 1.));
                player.append(src);
                player.detach();
                Ok(())
            }
        }
    }

    pub fn play_loop(self, engine: &AudioEngine, gain: f32) -> Result<LoopingCue, AudioError> {
        match self {
            Self::Encoded(data) => engine.play_loop(data.to_vec(), gain),
            Self::Prepared(src) => {
                let player = Player::connect_new(&engine.mixer);
                player.set_volume(gain.clamp(0., 1.));
                player.append(src.pcm.repeat_infinite());
                Ok(LoopingCue { _player: player })
            }
        }
    }

    pub fn play_for_cast(
        self,
        engine: &AudioEngine,
        active: &mut ActiveCues,
        cast: u64,
        cue: Cue<'_>,
    ) -> Result<bool, AudioError> {
        match self {
            Self::Encoded(data) => active.play_for_cast(engine, cast, cue, data),
            Self::Prepared(src) => active.start_for_cast(engine, cast, cue, || Ok(src)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnf_assets::library::{PackDirs, ResourceLibrary};

    #[test]
    fn prepared_rejects_invalid_or_oversized_payloads() {
        assert!(PreparedCue::decode(b"not an ogg").is_none());
        assert!(PreparedCue::decode(&vec![0; 1024 * 1024 + 1]).is_none());
    }

    #[test]
    fn prepared_mixes_match_original_players_at_both_rates() {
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
        let lib = ResourceLibrary::open_embedded(&dirs).unwrap();
        let (bytes, _) = lib
            .find_audio("sounds/char/swordman/effect/sacri_loop.ogg")
            .unwrap();
        let pcm = PreparedCue::decode(bytes).unwrap();
        for rate in [44100_u32, 48000] {
            let (left, mut original) = AudioEngine::offline_stereo(rate.try_into().unwrap());
            let (right, mut prepared) = AudioEngine::offline_stereo(rate.try_into().unwrap());
            let compare = |a: &mut dyn Iterator<Item = [f32; 2]>,
                           b: &mut dyn Iterator<Item = [f32; 2]>| {
                let n = rate as usize * 2;
                let mut audible = false;
                for _ in 0..n {
                    let x = a.next().unwrap();
                    audible |= x != [0., 0.];
                    assert_eq!(Some(x), b.next());
                }
                assert!(audible);
            };
            left.play_cue(bytes.to_vec(), 0.4).unwrap();
            CueSource::Prepared(pcm.clone()).play(&right, 0.4).unwrap();
            compare(&mut original, &mut prepared);
            let cue = Cue {
                key: "shared",
                gain: 0.75,
                pan: 0.2,
                duplicate_limit: Some(1),
            };
            let (mut a, mut b) = (ActiveCues::default(), ActiveCues::default());
            for accepted in [true, false] {
                assert_eq!(a.play_for_cast(&left, 5, cue, bytes).unwrap(), accepted);
                assert_eq!(
                    CueSource::Prepared(pcm.clone())
                        .play_for_cast(&right, &mut b, 5, cue)
                        .unwrap(),
                    accepted
                );
            }
            compare(&mut original, &mut prepared);
            let _a = left.play_loop(bytes.to_vec(), 0.8).unwrap();
            let _b = CueSource::Prepared(pcm.clone())
                .play_loop(&right, 0.8)
                .unwrap();
            compare(&mut original, &mut prepared);
        }
    }
}
