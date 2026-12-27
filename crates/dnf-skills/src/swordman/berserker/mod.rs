mod advanced;
mod awakening;
pub(crate) mod buffs;
mod burst;
mod flurry;
mod hellbenter;
mod linked;
mod outrage;
mod s103_blood_sword;
use dnf_sim::{
    rule::*,
    world::{Track, World},
};
pub(crate) fn supports(id: u32) -> bool {
    matches!(
        id,
        85 | 278
            | 318
            | 345
            | 79
            | 81
            | 279
            | 348
            | 237
            | 238
            | 339
            | 346
            | 347
            | 23
            | 24
            | 103
            | 34
            | 40
            | 76
            | 249
    )
}
pub(crate) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    if matches!(r.key.id, 103 | 79 | 81 | 278 | 346) && !w.has("frenzy") {
        return Err("需要血之狂暴，开启角色设置中的前置状态");
    }
    match r.key.id {
        85 => Ok(hellbenter::plan(w, r)),
        345 => awakening::plan(w, r),
        278 | 318 => Ok(flurry::plan(w, r)),
        79 | 279 | 348 => linked::plan(w, r),
        81 => outrage::plan(w, r),
        34 | 40 | 76 | 249 => buffs::plan(w, r),
        237 | 238 | 339 | 346 | 347 => Ok(advanced::plan(w, r)),
        23 | 24 => Ok(burst::plan(w, r)),
        103 => Ok(s103_blood_sword::plan(w, r)),
        _ => Err("unimplemented"),
    }
}
pub(crate) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if matches!(s, Signal::Enter) {
        buffs::enter(w, t, out);
    }
    if t.object == Some(20122)
        && let Signal::Contact(i) = s
    {
        for layer in ["blastbloodhit1", "blastbloodhit2"] {
            let mut e = Effect::new(layer).rate(1.);
            e.target = Some(i);
            e.face = Some(1);
            if layer == "blastbloodhit1" {
                e.separate = Some("blastbloodhit2");
            }
            out.push(e.into());
        }
    }
    if matches!(t.skill(), 79 | 279 | 348) {
        linked::event(w, t, s, out);
    }
    if t.skill() == 81 {
        outrage::event(w, t, s, out);
    }
    if t.skill() == 85 {
        hellbenter::event(w, t, s, out);
    }
    if t.skill() == 345 {
        awakening::event(w, t, s, out);
    }
    if matches!(t.skill(), 278 | 318) {
        flurry::event(w, t, s, out);
    }
    if t.skill() == 23 {
        burst::thirst(w, t, s, out);
    }
    if matches!(t.skill(), 237 | 238 | 339 | 346 | 347) {
        advanced::event(w, t, s, out);
    }
    if t.skill() == 103 {
        s103_blood_sword::event(w, t, s, out);
    }
}
