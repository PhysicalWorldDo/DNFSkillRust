use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Point3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// The laboratory's six-number volume: `(x, y, z, width, depth, height)`.
///
/// Spatial contact includes faces, edges and corners. Time intervals are kept
/// separately and are half-open in the simulation layer.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Box6 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub width: f32,
    pub depth: f32,
    pub height: f32,
}

impl Box6 {
    pub const fn new(x: f32, y: f32, z: f32, width: f32, depth: f32, height: f32) -> Self {
        Self {
            x,
            y,
            z,
            width,
            depth,
            height,
        }
    }

    pub const fn from_array(v: [f32; 6]) -> Self {
        Self::new(v[0], v[1], v[2], v[3], v[4], v[5])
    }

    pub fn is_positive_volume(&self) -> bool {
        self.width > 0.0 && self.depth > 0.0 && self.height > 0.0
    }

    /// Closed-volume overlap: touching a face, edge or corner counts.
    pub fn overlaps(&self, other: &Self) -> bool {
        self.x <= other.x + other.width
            && other.x <= self.x + self.width
            && self.y <= other.y + other.depth
            && other.y <= self.y + self.depth
            && self.z <= other.z + other.height
            && other.z <= self.z + self.height
    }
}

#[cfg(test)]
mod tests {
    use super::Box6;

    #[test]
    fn touching_faces_count_as_overlap() {
        let a = Box6::new(0.0, 0.0, 0.0, 10.0, 10.0, 10.0);
        let b = Box6::new(10.0, 0.0, 0.0, 5.0, 10.0, 10.0);
        assert!(a.overlaps(&b));
    }

    #[test]
    fn separated_on_any_axis_does_not_overlap() {
        let a = Box6::new(0.0, 0.0, 0.0, 10.0, 10.0, 10.0);
        let b = Box6::new(0.0, 10.5, 0.0, 10.0, 10.0, 10.0);
        assert!(!a.overlaps(&b));
    }
}
