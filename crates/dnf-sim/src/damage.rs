//! Local PvE trial calculation. These constants describe the reference bag,
//! not an authoritative server HP result. Preserve the original f32 operations.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TrialStats {
    pub base: f32,
    pub physical: f32,
    pub strength: f32,
    pub divisor: f32,
    pub reduction: f32,
    pub independent_base: f32,
    pub independent_bonus: f32,
    pub power_variation: f32,
    pub light_factor: f32,
    pub variation: f32,
    pub crit_base: f32,
    pub crit_multiplier: f32,
    pub target_factor: f32,
    pub secondary: f32,
    pub final_factor: f32,
}
impl Default for TrialStats {
    fn default() -> Self {
        Self {
            base: 300.,
            physical: 593.,
            strength: 5182.,
            divisor: 250.,
            reduction: 0.961_620_87,
            independent_base: 1116.,
            independent_bonus: 190.,
            power_variation: 35.2,
            light_factor: 1.14,
            variation: 3.28,
            crit_base: 1.5,
            crit_multiplier: 1.51,
            target_factor: 0.00001,
            secondary: 0.232,
            final_factor: 0.001,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct DamageInput {
    pub attack: i64,
    pub power: Option<f32>,
    pub light: bool,
}
impl TrialStats {
    pub fn resolve(self, input: DamageInput, roll: u32, critical: bool) -> i64 {
        let pct = 0.01f32;
        let mut x = self.base + input.power.unwrap_or(self.physical);
        x *= 1. + pct * input.attack as f32;
        x *= pct * 100.;
        x *= 1. + self.strength / self.divisor;
        let hi = if input.power.is_some() {
            self.power_variation
        } else {
            self.variation
        };
        let delta = match roll {
            0 => -hi,
            999 => hi,
            _ => ((hi + hi) * roll as f32) / 999. - hi,
        };
        if input.light {
            x *= self.light_factor;
        }
        x = (x + delta) * (1. - self.reduction);
        if critical {
            x *= self.crit_base * self.crit_multiplier;
        }
        for _ in 0..2 {
            x = x * 100. * pct;
        }
        for _ in 0..2 {
            x *= pct * 100.;
        }
        x *= self.target_factor;
        let finish = |mut lane: f32| {
            if lane > 1. && self.final_factor > 0. {
                lane *= self.final_factor;
            }
            lane.max(0.) as i64
        };
        let secondary = if self.secondary > 0. {
            x * self.secondary
        } else {
            x
        };
        finish(x)
            .saturating_add(finish(secondary))
            .max(i64::from(self.final_factor > 0.))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bag_minimum_and_independent_lanes() {
        let mut s = TrialStats::default();
        let input = DamageInput {
            attack: 543698,
            ..Default::default()
        };
        assert_eq!(s.resolve(input, 52, false), 1);
        s.target_factor = 1.;
        s.final_factor = 1.;
        assert_eq!(s.resolve(input, 52, false), 4989012);
        s.strength = 5178.;
        assert_eq!(
            s.resolve(
                DamageInput {
                    power: Some(11222128.),
                    ..Default::default()
                },
                52,
                false
            ),
            11521060
        );
    }
}
