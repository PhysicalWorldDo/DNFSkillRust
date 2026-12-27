//! Float-volume rules shared by the legacy Arena collision path.
//!
//! A volume is `[min_x, min_y, min_z, max_x, max_y, max_z]`. The legacy shape-0
//! path rejects empty volumes and treats touching faces/edges/corners as a hit.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct VolumeOrigin {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub dir: i32,
}

impl VolumeOrigin {
    pub const fn new(x: f64, y: f64, z: f64, dir: i32) -> Self {
        Self { x, y, z, dir }
    }
}

/// Port of legacy `bounds([x,y,z,w,d,h], origin)`, including left-facing
/// mirroring around the origin and adding origin Z to the local Z box.
pub fn bounds(local: [f64; 6], origin: VolumeOrigin) -> [f64; 6] {
    let [x, y, z, w, d, h] = local;
    let reversed = origin.dir == -1;
    let near = origin.x + if reversed { -x } else { x };
    let z = z + origin.z;
    let min_x = if reversed { near - w } else { near };
    let max_x = if reversed { near } else { near + w };
    [min_x, origin.y + y, z, max_x, origin.y + y + d, z + h]
}

/// Native shape-0 overlap: both volumes must have positive extent on every
/// axis, and touching faces still count as overlapping.
pub fn overlaps(a: [f64; 6], b: [f64; 6]) -> bool {
    for axis in 0..3 {
        if !(a[axis] < a[axis + 3] && b[axis] < b[axis + 3])
            || a[axis + 3] < b[axis]
            || b[axis + 3] < a[axis]
        {
            return false;
        }
    }
    true
}

/// Port of `sweptHit(attack, hurt, delta)` for one open collision frame.
/// `delta` is the hurt volume's movement relative to the attack volume.
pub fn swept_hit(attack: [f64; 6], hurt: [f64; 6], delta: [f64; 3]) -> bool {
    let mut enter = 0.0f64;
    let mut leave = 1.0f64;
    for axis in 0..3 {
        if attack[axis + 3] <= attack[axis] || hurt[axis + 3] <= hurt[axis] {
            return false;
        }
        let movement = delta[axis];
        let lower = attack[axis] - hurt[axis + 3];
        let upper = attack[axis + 3] - hurt[axis];
        if movement == 0.0 {
            if lower > 0.0 || upper < 0.0 {
                return false;
            }
            continue;
        }
        let a = lower / movement;
        let b = upper / movement;
        enter = enter.max(a.min(b));
        leave = leave.min(a.max(b));
        if leave < enter {
            return false;
        }
    }
    enter <= 1.0 && leave >= 0.0
}

pub fn scale_box(local: [f64; 6], scale: f64) -> [f64; 6] {
    if scale == 1.0 {
        return local;
    }
    local.map(|value| value * scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_mirror_left_facing_volumes_around_the_origin() {
        let box6 = [-19.0, -13.0, 0.0, 38.0, 26.0, 108.0];
        let right = bounds(box6, VolumeOrigin::new(100.0, 200.0, 3.0, 1));
        assert_eq!(right, [81.0, 187.0, 3.0, 119.0, 213.0, 111.0]);
        let left = bounds(box6, VolumeOrigin::new(100.0, 200.0, 3.0, -1));
        assert_eq!(left, [81.0, 187.0, 3.0, 119.0, 213.0, 111.0]);
        // A positive local X shifts to the left of a left-facing origin, but
        // the original local width still extends away from the origin.
        let right_shift = [10.0, 0.0, 0.0, 30.0, 10.0, 10.0];
        assert_eq!(
            bounds(right_shift, VolumeOrigin::new(0.0, 0.0, 0.0, 1)),
            [10.0, 0.0, 0.0, 40.0, 10.0, 10.0]
        );
        assert_eq!(
            bounds(right_shift, VolumeOrigin::new(0.0, 0.0, 0.0, -1)),
            [-40.0, 0.0, 0.0, -10.0, 10.0, 10.0]
        );
    }

    #[test]
    fn overlap_is_inclusive_but_rejects_empty_volumes() {
        let unit = [0.0, 0.0, 0.0, 10.0, 10.0, 10.0];
        assert!(overlaps(unit, [10.0, 10.0, 10.0, 20.0, 20.0, 20.0]));
        assert!(overlaps(unit, [-5.0, -5.0, -5.0, 0.0, 0.0, 0.0]));
        assert!(!overlaps(unit, [10.001, 0.0, 0.0, 20.0, 10.0, 10.0]));
        assert!(!overlaps([0.0, 0.0, 0.0, 0.0, 10.0, 10.0], unit));
        assert!(!overlaps(unit, [2.0, 2.0, 2.0, 2.0, 3.0, 3.0]));
    }

    #[test]
    fn swept_hit_handles_tunneling_and_rejects_disjoint_paths() {
        // A 10-wide attack at x=0..10 and a 10-wide target starting at x=20
        // move left by 15 during one frame: the target's x=20..30 reaches
        // x=5..15, so the moving volume crosses the stationary attack volume.
        let attack = [0.0, 0.0, 0.0, 10.0, 10.0, 10.0];
        let hurt = [20.0, 0.0, 0.0, 30.0, 10.0, 10.0];
        assert!(!overlaps(attack, hurt));
        assert!(swept_hit(attack, hurt, [-15.0, 0.0, 0.0]));
        assert!(!swept_hit(attack, hurt, [15.0, 0.0, 0.0]));
        assert!(!swept_hit(attack, hurt, [-3.0, 0.0, 0.0]));
        // Empty volumes invalidate the sweep just like the static overlap.
        let empty = [0.0, 0.0, 0.0, 0.0, 10.0, 10.0];
        assert!(!swept_hit(empty, hurt, [-15.0, 0.0, 0.0]));
    }
}
