use super::{AudioEngine, AudioError};
use rodio::{
    ChannelCount, Decoder, Player, SampleRate, Source, conversions::SampleRateConverter,
    mixer::Mixer, source::ChannelVolume,
};
use std::io::Cursor;

// The CN sound packs contain single-format OGG entries. Keep one converter
// per entry. Letting the mixer convert after queuing restarts interpolation
// at each queue or Vorbis span and inserts extra frames into 44.1 kHz cues.
struct CueSamples<S: Source> {
    samples: SampleRateConverter<S>,
    rate: SampleRate,
}

impl<S: Source> Iterator for CueSamples<S> {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        self.samples.next()
    }
}

impl<S: Source> Source for CueSamples<S> {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        self.samples.inner().channels()
    }
    fn sample_rate(&self) -> SampleRate {
        self.rate
    }
    fn total_duration(&self) -> Option<std::time::Duration> {
        self.samples.inner().total_duration()
    }
}

/// Playback parameters after a sound group has selected a concrete XML tag.
#[derive(Clone, Copy)]
pub struct Cue<'a> {
    pub key: &'a str,
    pub gain: f32,
    pub pan: f32,
    pub duplicate_limit: Option<u32>,
}

/// One practice session owns its one-shot sounds. Retaining the players lets
/// us limit simultaneous copies and stop long effects on reset or mute.
#[derive(Default)]
pub struct ActiveCues {
    playing: Vec<(u64, String, Player)>,
}

impl ActiveCues {
    pub fn clear(&mut self) {
        self.playing.clear();
    }

    pub fn prune(&mut self) {
        self.playing.retain(|(_, _, player)| !player.empty());
    }

    /// Drop only this cast's players for one resolved XML tag. Other
    /// casts can use the same file while a cancelled animation winds down.
    pub fn stop(&mut self, cast: u64, key: &str) -> usize {
        let count = self.playing.len();
        self.playing
            .retain(|(id, tag, _)| *id != cast || tag != key);
        count - self.playing.len()
    }

    /// Returns false if this tag already has as many live copies as allowed.
    pub fn play(
        &mut self,
        engine: &AudioEngine,
        cue: Cue<'_>,
        bytes: &[u8],
    ) -> Result<bool, AudioError> {
        self.play_for_cast(engine, 0, cue, bytes)
    }

    pub fn play_for_cast(
        &mut self,
        engine: &AudioEngine,
        cast: u64,
        cue: Cue<'_>,
        bytes: &[u8],
    ) -> Result<bool, AudioError> {
        self.start_for_cast(engine, cast, cue, || {
            Decoder::try_from(Cursor::new(bytes.to_vec()))
                .map_err(|error| AudioError::Decode(error.to_string()))
        })
    }

    pub(super) fn start_for_cast<S: Source + Send + 'static>(
        &mut self,
        engine: &AudioEngine,
        cast: u64,
        cue: Cue<'_>,
        decode: impl FnOnce() -> Result<S, AudioError>,
    ) -> Result<bool, AudioError> {
        self.start(&engine.mixer, cast, cue, || {
            let decoder = decode()?;
            let channels = decoder.channels();
            let rate = decoder.sample_rate();
            Ok(CueSamples {
                samples: SampleRateConverter::new(decoder, rate, engine.rate, channels),
                rate: engine.rate,
            })
        })
    }

    fn start<S: Source + Send + 'static>(
        &mut self,
        mixer: &Mixer,
        cast: u64,
        cue: Cue<'_>,
        decode: impl FnOnce() -> Result<S, AudioError>,
    ) -> Result<bool, AudioError> {
        self.prune();
        // XML limits concrete tags, including tags shared across groups.
        // Keep existing plays. The client's eviction priority is unverified.
        if let Some(limit) = cue.duplicate_limit
            && self
                .playing
                .iter()
                .filter(|(_, key, _)| key == cue.key)
                .count()
                >= limit as usize
        {
            return Ok(false);
        }
        let source = decode()?;
        // The mixer reads the channel count and sample rate at add time.
        // An empty queue would be read as mono for the first audio span.
        let (player, queued) = Player::new();
        player.set_volume(cue.gain.clamp(0., 1.));
        let pan = cue.pan.clamp(-1., 1.);
        if pan != 0. && source.channels().get() == 1 {
            let levels = vec![1. - pan.max(0.), 1. + pan.min(0.)];
            player.append(ChannelVolume::new(source, levels));
        } else {
            // ChannelVolume downmixes its input. Preserve original stereo
            // (notably the 309 VP1 impact and 316 awakening effects).
            player.append(source);
        }
        mixer.add(queued);
        self.playing.push((cast, cue.key.to_owned(), player));
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rodio::{buffer::SamplesBuffer, mixer::mixer};

    fn cue(key: &str) -> Cue<'_> {
        Cue {
            key,
            gain: 1.,
            pan: 0.,
            duplicate_limit: Some(2),
        }
    }

    fn mono() -> Result<SamplesBuffer, AudioError> {
        Ok(SamplesBuffer::new(
            1.try_into().unwrap(),
            48000.try_into().unwrap(),
            vec![0.125; 1000],
        ))
    }

    #[test]
    fn offline_output_keeps_a_continuous_clock_even_with_no_audio_device() {
        let (engine, mut frames) = AudioEngine::offline_stereo(48000.try_into().unwrap());
        let mut cues = ActiveCues::default();
        assert!(frames.by_ref().take(241).eq([[0., 0.]; 241]));
        cues.start(&engine.mixer, 0, cue("hit"), mono).unwrap();
        assert!(frames.by_ref().take(1000).eq([[0.125, 0.125]; 1000]));
        assert!(frames.by_ref().take(241).eq([[0., 0.]; 241]));
        cues.start(&engine.mixer, 0, cue("hit"), mono).unwrap();
        assert_eq!(frames.next(), Some([0.125, 0.125]));
    }

    #[test]
    fn caps_each_resolved_file_independently_until_it_finishes() {
        let (mixer, mut output) = mixer(2.try_into().unwrap(), 48000.try_into().unwrap());
        let mut cues = ActiveCues::default();
        let hit = cue("hit_01");
        assert!(cues.start(&mixer, 1, hit, mono).unwrap());
        assert!(cues.start(&mixer, 2, hit, mono).unwrap());
        assert!(
            !cues
                .start(&mixer, 3, hit, || -> Result<SamplesBuffer, AudioError> {
                    panic!("a suppressed cue should not be decoded")
                })
                .unwrap()
        );
        assert!(cues.start(&mixer, 1, cue("hit_02"), mono).unwrap());
        assert_eq!(output.next(), Some(0.375));
        assert_eq!(output.next(), Some(0.375));
        output.by_ref().take(4800).for_each(drop);
        assert!(cues.start(&mixer, 3, hit, mono).unwrap());
        assert_eq!(cues.playing.len(), 1);
    }

    #[test]
    fn stopping_one_cast_preserves_concurrent_tags_and_releases_only_its_slot() {
        let (engine, mut frames) = AudioEngine::offline_stereo(48000.try_into().unwrap());
        let mut cues = ActiveCues::default();
        for (cast, key) in [(7, "wind"), (7, "impact"), (8, "wind")] {
            assert!(cues.start(&engine.mixer, cast, cue(key), mono).unwrap());
        }
        assert_eq!(frames.next(), Some([0.375; 2]));
        assert!(!cues.start(&engine.mixer, 9, cue("wind"), mono).unwrap());
        assert_eq!(cues.stop(9, "wind"), 0);
        assert_eq!(cues.stop(7, "wind"), 1);
        assert_eq!(cues.stop(7, "wind"), 0);
        // Rodio polls its stop signal every 5 ms. By +10 ms the impact
        // from cast 7 and wind from cast 8 must still be audible.
        assert!(frames.by_ref().skip(480).take(80).all(|v| v == [0.25; 2]));
        assert!(cues.start(&engine.mixer, 9, cue("wind"), mono).unwrap());
        assert_eq!(frames.next(), Some([0.375; 2]));
    }

    #[test]
    fn unlimited_cues_overlap_and_reset_stops_their_tails() {
        let (mixer, mut output) = mixer(2.try_into().unwrap(), 48000.try_into().unwrap());
        let mut cues = ActiveCues::default();
        for _ in 0..4 {
            let voice = Cue {
                duplicate_limit: None,
                ..cue("unlimited")
            };
            assert!(cues.start(&mixer, 0, voice, mono).unwrap());
        }
        assert_eq!(output.next(), Some(0.5));
        cues.clear();
        // Rodio checks stop requests every 5 ms. By 10 ms no tail should remain.
        assert!(output.skip(960).take(240).all(|v| v == 0.));
        assert!(cues.playing.is_empty());
    }

    #[test]
    fn pans_mono_and_preserves_the_two_channels_of_stereo_effects() {
        for (pan, expected) in [(0.5, [0.0625, 0.125]), (-0.5, [0.125, 0.0625])] {
            let (mixer, mut output) = mixer(2.try_into().unwrap(), 48000.try_into().unwrap());
            let mut cues = ActiveCues::default();
            cues.start(&mixer, 0, Cue { pan, ..cue("mono") }, mono)
                .unwrap();
            assert_eq!(output.next(), Some(expected[0]));
            assert_eq!(output.next(), Some(expected[1]));
        }
        let (mixer, mut output) = mixer(2.try_into().unwrap(), 48000.try_into().unwrap());
        let mut cues = ActiveCues::default();
        cues.start(
            &mixer,
            0,
            Cue {
                gain: 0.5,
                ..cue("stereo")
            },
            || {
                Ok(SamplesBuffer::new(
                    2.try_into().unwrap(),
                    48000.try_into().unwrap(),
                    vec![0.5, -0.5].repeat(1000),
                ))
            },
        )
        .unwrap();
        assert_eq!(output.next(), Some(0.25));
        assert_eq!(output.next(), Some(-0.25));
    }
}
