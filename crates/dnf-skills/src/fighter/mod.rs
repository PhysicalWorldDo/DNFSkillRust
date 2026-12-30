pub mod striker;

// Shared by the two observed female fighter jump-to-stomp sequences.
pub(crate) mod jump {
    pub const GRAVITY: f64 = 1650.;
    pub const LIFT: f64 = 735.;
    pub const REBOUND: f64 = 588.;

    pub fn height(z: f64, velocity: f64, sec: f64) -> f64 {
        (z + (velocity - 0.5 * GRAVITY * sec) * sec).round().max(0.)
    }
}
