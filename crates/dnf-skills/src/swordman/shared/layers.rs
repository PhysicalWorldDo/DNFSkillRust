//! Runtime additions to an actor or an object's ANI. The layer owns an
//! independent clock but inherits the pause and lifetime of its parent.
use crate::profile::learned;
use dnf_sim::{
    rule::*,
    world::{Track, World},
};

pub(crate) fn frame(w: &World, t: &Track, f: i32, ops: &mut Vec<Command>) {
    let branch = t.request().key.branch;
    let mut add = |name: &str, layer: i32, x: f64, z: f64| {
        let mut e = Effect::new(name).attach().rate(1.).at(x, 0., z);
        e.depth = layer;
        ops.push(e.into());
    };
    if let Some(id) = t.object {
        match (id, f) {
            (20120, 0) => {
                add("blastbloodfloor1", 0, 0., 0.);
                add("blastbloodfloor2", 1, 0., 0.);
            }
            (109137243 | 109137242, 0) => add("vaneslashnormal", -1, 0., 0.),
            _ => {}
        }
        return;
    }
    let n = t.stage.motion.parse::<i32>().unwrap_or(-1);
    match (t.skill(), n, f) {
        (3 | 38, _, 0 | 8) if n == 271 || t.stage.motion == "buff" => {
            let name = if f == 0 {
                "selfbuff_start"
            } else {
                "selfbuff_loop"
            };
            // Both 7142 casts report 100% on insertion, then run both
            // layers at their own body rate (Auto Guard 90.4%, Overdrive 126.6%).
            if branch == 1
                && (t.skill() == 3 && t.stage.motion == "buff" || t.skill() == 38 && n == 271)
            {
                ops.push(Effect::new(name).attach().at(0., 0., 149.).into());
            } else {
                add(name, 1, 0., 149.);
            }
        }
        // In 7142 both opening layers enter at the Weapon Master's body
        // rate, although layer_insert still reports the initial 100%.
        (8, 3, 0) if branch == 1 && t.index == 0 => {
            ops.push(Effect::new("tripleslash/slash1").attach().depth(2).into());
            ops.push(Effect::new("tripleslash/move1").attach().into());
        }
        (8, 3..=7, 0) => {
            add(&format!("tripleslash/slash{}", n - 2), 2, 0., 0.);
            add(&format!("tripleslash/move{}", t.index % 2 + 1), 1, 0., 0.);
        }
        // In 7142 the sword arc inherits Wave.ani's speed after insertion.
        // The separate NormalWaveFire object still advances at 100%.
        (20, 10, 1) if branch == 1 => {
            ops.push(Effect::new("normalwaveslash").attach().into());
        }
        (20, 10, 1) => add(
            if branch == 4 && learned(w, 230) > 0 {
                "light_normalwaveslash"
            } else {
                "normalwaveslash"
            },
            1,
            0.,
            0.,
        ),
        (23, 263, 0) => add("giveblood/givebloodstay", 1, 0., 0.),
        (23, 264, 0) => add("giveblood/givebloodshoot", 1, 0., 0.),
        (46, n, 3) if n != 17 => {
            if (branch == 1 && w.actor().weapon == "light")
                || (branch == 2 && n == 432 && w.actor().weapon == "katana")
            {
                // UpperSlash1 enters at the body rate after insertion.
                // Its fourth cel stays visible until Attack3 or GhostStepUpper ends.
                let mut arc = Effect::new("upperslash1").attach();
                arc.hold_last = true;
                ops.push(arc.into());
            } else if branch == 4 {
                add("upperslash1", 1, 5., 18.)
            } else {
                add("upperslash1", 1, 0., 0.)
            }
        }
        (47, 130, 0) => add("wavemark/cast", 1, 0., 0.),
        (58, 15, 0) if branch == 1 && w.actor().weapon == "light" => {
            // In 7142 both layers start at 100% on insertion, then run
            // at VaneSlashTry's 105.5% on both contact and miss.
            ops.push(Effect::new("vaneslash/upper").attach().into());
            ops.push(Effect::new("vaneslash/dust").attach().depth(2).into());
        }
        (58, 15, 0) => {
            add("vaneslash/upper", 1, 0., 0.);
            add("vaneslash/dust", 2, 0., 0.);
        }
        (58, 16, 0) if branch == 4 => add("vaneslash/smash", 2, 0., 0.),
        (77, 62, 2) => {
            let arc = "character/swordman/effect/animation/moonlightslash1.ani";
            if branch == 1 && w.actor().weapon == "light" {
                // 7142 inserts the arc at 100%, then all five frames
                // inherit MoonlightSlash1's 105.5% on both hit and miss.
                ops.push(Effect::new(arc).attach().into());
            } else {
                add(arc, 1, 0., 0.);
            }
        }
        _ => {}
    }
}
