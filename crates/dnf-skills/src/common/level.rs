//! Level interpolation uses the original truncation order, including descending ranges.
pub(crate) fn lerp_pair(values: &[u32], level: u32, maximum: u32) -> Option<i64> {
    let first = f64::from(*values.first()?);
    let last = f64::from(*values.get(1).unwrap_or(&values[0]));
    let progress = f64::from(level.saturating_sub(1));
    let span = f64::from(maximum.saturating_sub(1).max(1));
    Some((first + (last - first) * progress / span).trunc() as i64)
}
