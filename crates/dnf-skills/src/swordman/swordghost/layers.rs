//! Local frame cues for the two independent swordsmen.
use super::*;

// The figure in the idle ANI is not a summoned spirit. Its two fade layers
// stay at the pre-cast location, even when the very first update moves us.
pub(crate) fn leave_idle(w: &World, first: &Track) -> Vec<Command> {
    let key = first.request().key.profession().skill(5);
    let Some(rest) = w.library().motion(key, "rest", 1.) else {
        return vec![];
    };
    let elapsed = w.now() - w.actor().pose_since;
    if rest
        .clock
        .frame_at(elapsed, true)
        .is_none_or(|f| f.frame < 5)
    {
        return vec![];
    }
    let mut pose = first.from;
    if first.stage.motion == "283" {
        pose.dir *= -1;
    }
    let effects = [("back", -1), ("front", 1)]
        .into_iter()
        .map(|(side, depth)| {
            let path =
                format!("character/swordman/effect/animation/bladespirit_2nd/disappear{side}.ani");
            Command::EffectAt(pose, draw(&path, depth, -23., depth as f64).rate(1.))
        })
        .collect();
    vec![Command::Schedule(w.now() + w.dt(), effects)]
}

pub(super) fn exits(tag: &str) -> bool {
    tag.to_lowercase()
        .replace(' ', "")
        .contains("disappeareffect")
}
fn draw(name: &str, z: i32, x: f64, y: f64) -> Effect {
    Effect::new(name).at(x, y, 0.).depth(z)
}
fn disappear(w: &World, t: &Track, out: &mut Vec<Command>) {
    let path = &t.motion.clock.path;
    let mut parts: Vec<_> = path.split('/').skip(1).collect();
    parts.pop();
    for prefix in [
        parts.join("/"),
        parts.iter().take(4).copied().collect::<Vec<_>>().join("/"),
    ] {
        let back = format!("{prefix}/disappearback");
        if w.library().motion(t.request().key, &back, 1.).is_some() {
            out.extend([
                draw(&back, -1, 0., -1.).rate(1.).into(),
                draw(&format!("{prefix}/disappearfront"), 1, 0., 1.)
                    .rate(1.)
                    .into(),
            ]);
            break;
        }
    }
}
fn aura(z: i32, out: &mut Vec<Command>) {
    out.extend([
        Command::Local("aura", 1.),
        Effect::new("vengeancespirit_auraloop")
            .depth(z)
            .attach()
            .into(),
    ]);
}
fn white(name: &str) -> Option<&'static str> {
    Some(match name {
        "vsend_body" => "vsend_body_white",
        "speedslashvs_endbody" => "speedslashvs_endbody_white",
        "speedslashvsis_body" => "speedslashvsis_body_white",
        "moonspiritslashcspirit_body" => "moonspiritslashcspirit_body_white",
        "moonspiritslashbbody_body" => "moonspiritslashbbody_white",
        "vsspinningslashfinish_body" => "vsspinningslashfinish_body_white",
        "vpspinningslashvsattack_body" => "vpspinningslashvsbody_white",
        "suddenstrikevs_end_body" => "suddenstrikevs_white",
        "suddenstrikevsvp2_end_body" => "suddenstrikevs_white",
        "windspiritvsc_body" => "windspiritvsc_white",
        "windspiritvscbodyvp1_body" => "windspiritvsc_white",
        "vsattackb_body" => "vsattackb_body_white",
        "vsultimatecrossslashendattack_body" => "vsultimatecrossslashendattack_white",
        "vphellslashvsattack_vsbody" => "vphellslashvsattack_vsbody_white",
        "ultimatespeedslashvs_finish" => "ultimatespeedslashvs_finish_white",
        _ => return None,
    })
}
pub(super) fn frame(w: &World, t: &Track, f: i32, out: &mut Vec<Command>) {
    let Some(id) = t.object else {
        let n = t.stage.motion.parse::<u32>().unwrap_or(0);
        if f == 0
            && matches!(
                n,
                209 | 208 | 235 | 238 | 246 | 255 | 251 | 252 | 248 | 283 | 300 | 400
            )
        {
            let aura =
                "character/swordman/effect/animation/bladespiritaura/bladespiritauraend_00.ani";
            out.push(draw(aura, -1, 0., -1.).rate(1.).into());
        }
        if (n, f) == (209, 4) {
            out.extend([
                draw("vsappear_01", 1, 50., 0.).rate(1.).into(),
                draw("start_01", 1, 10., 0.).rate(1.).into(),
            ]);
        }
        return;
    };
    let name = t
        .motion
        .clock
        .path
        .rsplit('/')
        .next()
        .unwrap_or("")
        .trim_end_matches(".ani");
    match id {
        26767 if f == 0 => {
            if name == "vsstart_body" {
                out.push(Effect::new("vsstartground_00").depth(-3).into());
            }
            if name == "vsend_body" {
                out.push(Effect::new("vsendground_00").depth(-3).rate(1.).into());
            }
        }
        26762 => {
            if f == 0 && name == "speedslashvs_readybody" {
                out.extend([
                    draw("speedslashvs/disappearback", -1, 0., -1.)
                        .rate(1.)
                        .into(),
                    draw("speedslashvs/disappearfront", 1, 0., 1.)
                        .rate(1.)
                        .into(),
                ]);
            }
            for (i, key) in spirit::SLASHES.iter().enumerate() {
                if let Some(pos) = marker(t, f, key) {
                    out.extend([
                        draw(&format!("dust0{}_00", i + 1), -3, pos[0], 0.).into(),
                        draw(&format!("speedslasheffect_0{}", i + 1), 1, pos[0], 0.)
                            .scale(t.scale)
                            .into(),
                    ]);
                }
            }
        }
        26808 if name == "moonspiritslashbbody_body" && f == 0 => {
            for layer in ["moonspiritslashcspirit_00", "moonspiritslashcspirit_03"] {
                out.push(Effect::new(layer).rate(1.1).into());
            }
        }
        26808 if name == "moonspiritslashbbody_body" && f == 8 => out.push(
            draw("moonspiritslashbeffect01_01", 1, 0., 1.)
                .scale(t.scale)
                .into(),
        ),
        _ => {}
    }
    if t.value("aura") == 0. {
        if f == 0
            && matches!(
                name,
                "vsreadya_body"
                    | "vsreadyb_body"
                    | "moonspiritslashcspirit_body"
                    | "vphellslashvsstart_vsbody"
                    | "ultimatespeedslashvs_finish"
            )
        {
            aura(2, out);
        } else if name == "vsattack_body" && f == 0
            || marker(t, f, "StartBusy").is_some()
                && matches!(id, 26762 | 26808 | 109037715 | 109037667 | 109037668)
        {
            aura(if id == 109037668 { 2 } else { 1 }, out);
        }
    }
    if marker(t, f, "BusyEnd").is_some()
        && !(id == 26762 && t.value("stage") == 2. && learned(w, 336) > 0)
    {
        if let Some(overlay) = white(name) {
            let mut layer = Effect::new(overlay).rate(1.1).attach();
            layer.sync_frame = Some((f as usize, t.elapsed - t.frame_start(f as usize)));
            out.push(layer.into());
        }
        if id != 109037707 {
            out.push(Command::Recover(1.1));
        }
    }
    if !t.hidden
        && t.motion
            .markers
            .iter()
            .any(|m| m.frame == f && exits(&m.tag))
    {
        disappear(w, t, out);
    }
}
