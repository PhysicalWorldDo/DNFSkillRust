//! Legacy deterministic PRNG and its independent domains from
//! `striker/damage.mjs::randomStream` and `striker/arena.mjs::reset`.

pub const DEFAULT_SEED: u32 = 20_261_220;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SimRng {
    state: u32,
}

impl SimRng {
    pub const fn new(seed: u32) -> Self {
        Self { state: seed }
    }

    pub const fn state(&self) -> u32 {
        self.state
    }

    /// LCG step `(imul(value, 1664525) + 1013904223) >>> 0`.
    pub fn next_u32(&mut self) -> u32 {
        self.state = self
            .state
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        self.state
    }

    /// JS `value / 4294967296`.
    pub fn next_unit(&mut self) -> f64 {
        f64::from(self.next_u32()) / 4_294_967_296.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RandomDomains {
    pub sound: SimRng,
    /// A denied input must not reroll the next successful attack.
    pub cooldown_voice: SimRng,
    pub effect: SimRng,
    pub hit: SimRng,
    pub periodic: SimRng,
    pub status: SimRng,
    pub accuracy: SimRng,
}

impl RandomDomains {
    pub const fn new(seed: u32) -> Self {
        Self {
            sound: SimRng::new(seed),
            cooldown_voice: SimRng::new(seed ^ u32::from_le_bytes(*b"cool")),
            effect: SimRng::new(seed ^ 0x48b1),
            hit: SimRng::new(seed ^ 0x16bc2a),
            periodic: SimRng::new(seed ^ 0x4f23c),
            status: SimRng::new(seed ^ 0x25ce),
            accuracy: SimRng::new(seed ^ 0x954fe),
        }
    }
}

impl Default for RandomDomains {
    fn default() -> Self {
        Self::new(DEFAULT_SEED)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_stream_matches_the_js_lcg_vector() {
        let mut rng = SimRng::new(DEFAULT_SEED);
        let expected_states = [
            2_237_916_531,
            942_173_238,
            3_269_457_437,
            1_723_007_192,
            3_673_427_543,
        ];
        for (index, expected) in expected_states.into_iter().enumerate() {
            assert_eq!(rng.next_u32(), expected, "draw {index}");
        }
        let mut again = SimRng::new(DEFAULT_SEED);
        let expected_unit = [0.5210555463563651, 0.2193668014369905];
        for expected in expected_unit {
            let actual = again.next_unit();
            assert!((actual - expected).abs() < 1e-15, "{actual} vs {expected}");
        }
    }

    #[test]
    fn domains_are_independently_seeded_and_do_not_advance_together() {
        let mut domains = RandomDomains::new(DEFAULT_SEED);
        assert_eq!(domains.sound.state(), DEFAULT_SEED);
        assert_eq!(
            domains.cooldown_voice.state(),
            DEFAULT_SEED ^ u32::from_le_bytes(*b"cool")
        );
        assert_eq!(domains.effect.state(), DEFAULT_SEED ^ 0x48b1);
        assert_eq!(domains.hit.state(), DEFAULT_SEED ^ 0x16bc2a);
        assert_eq!(domains.periodic.state(), DEFAULT_SEED ^ 0x4f23c);
        assert_eq!(domains.status.state(), DEFAULT_SEED ^ 0x25ce);
        assert_eq!(domains.accuracy.state(), DEFAULT_SEED ^ 0x954fe);
        let sound_before = domains.sound.state();
        let hit_before = domains.hit.state();
        domains.cooldown_voice.next_u32();
        assert_eq!(domains.sound.state(), sound_before);
        domains.sound.next_u32();
        assert_ne!(domains.sound.state(), sound_before);
        assert_eq!(domains.hit.state(), hit_before);
    }
}
