//! Collision substepping from `striker/arena.mjs::step`:
//!
//! ```text
//! if contactInterval > 0 && contactInterval <= dt {
//!   count = floor(dt / contactInterval) + 1
//!   run `count` updates with dt / count
//! } else run one update with dt
//! ```
//!
//! A 19.5 ms world step with a 5 ms contact interval therefore performs four
//! 4.875 ms collision updates. All returns are floating-point milliseconds.

pub fn collision_substeps(dt_ms: f64, contact_interval_ms: Option<f64>) -> Vec<f64> {
    if dt_ms <= 0.0 || !dt_ms.is_finite() {
        return Vec::new();
    }
    if let Some(interval) = contact_interval_ms
        && interval > 0.0
        && interval.is_finite()
        && interval <= dt_ms
    {
        let count = (dt_ms / interval).floor() as usize + 1;
        if count > 1 {
            let step = dt_ms / count as f64;
            return vec![step; count];
        }
    }
    vec![dt_ms]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collision_substeps_match_legacy_floor_plus_one_rule() {
        assert_eq!(collision_substeps(19.5, None), vec![19.5]);
        assert_eq!(collision_substeps(19.5, Some(0.0)), vec![19.5]);
        assert_eq!(collision_substeps(19.5, Some(30.0)), vec![19.5]);
        assert_eq!(collision_substeps(19.5, Some(5.0)), vec![4.875; 4]);
        assert_eq!(collision_substeps(19.5, Some(4.0)), vec![3.9; 5]);
        assert_eq!(collision_substeps(19.5, Some(19.5)), vec![9.75; 2]);
    }

    #[test]
    fn subdivision_preserves_the_whole_world_step() {
        for interval in [0.1, 1.0, 4.0, 5.0, 7.3, 19.5] {
            let steps = collision_substeps(19.5, Some(interval));
            let sum: f64 = steps.iter().sum();
            assert!((sum - 19.5).abs() < 1e-12, "interval {interval}: {sum}");
        }
        assert!(collision_substeps(0.0, Some(5.0)).is_empty());
    }
}
