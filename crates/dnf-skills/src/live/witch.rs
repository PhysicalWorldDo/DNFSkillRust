//! Witch actions and the lifetimes of her deployed machines.
use super::*;
mod snow_cone;

pub(super) fn prepare(_w: &World, p: &mut Plan) -> Result<(), &'static str> {
    if p.request.key.id == 87 {
        return snow_cone::prepare(p);
    }
    Ok(())
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.skill() == 87 {
        snow_cone::event(w, t, s, out);
    }
}
