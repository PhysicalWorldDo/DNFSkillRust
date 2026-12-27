use super::*;

const KALLA_A: &str = "kallanewbuffloopa_back_00";
const KALLA_B: &str = "kallanewbuffloopb_back_00";

pub(super) fn kalla_summoned(w: &World) -> bool {
    // The practice preset has cast 0, before the actor has drawn layer A.
    w.buffs().get("kalla").is_some_and(|b| {
        b.origin.cast != 0
            && b.origin.entity == 0
            && b.origin.request.key == w.selection().key.profession().skill(82)
    })
}

fn next_kalla_mode(w: &World) -> (Command, Effect) {
    // In Ghost Whip practice the first manual summon draws A. The buff
    // retains the initial skill key after the player selects Kalla.
    let whip_preset = w.buffs().get("kalla").is_some_and(|b| {
        b.origin.cast == 0 && b.origin.request.key == dnf_core::SkillKey::new(0, 2, 111)
    });
    let disabled = w.has("kalla") && !whip_preset && !w.flag("flameDisabled");
    let mut back = Effect::new(if disabled { KALLA_B } else { KALLA_A })
        .behind()
        .rate(1.);
    // Follow the actor across actions without binding the layer to the cast tail.
    back.follow = true;
    back.hold_last = true;
    (
        Command::Set("flameDisabled", if disabled { 1. } else { 0. }),
        back,
    )
}

pub(super) fn switch_kalla(w: &World) -> Option<InputAction> {
    let r = w.selection();
    if learned(w, 82) == 0 || r.level == 0 || r.level > record(r.key).maximum {
        return Some(InputAction::Refuse("level"));
    }
    // A profession preset has cast 0. Its first manual summon still uses 357/358.
    let origin = w.buffs().get("kalla")?.origin;
    if origin.cast == 0 || origin.request.key != r.key {
        return None;
    }
    let actor = w.actor();
    if actor.hp <= 0 {
        return Some(InputAction::Refuse("dead"));
    }
    if w.active().is_some() || actor.gait.moving() || w.flag("down") {
        return Some(InputAction::Refuse("busy"));
    }
    if actor.pose.z > 0. {
        return Some(InputAction::Refuse("airborne"));
    }
    // Target flames also belong to 82. Only retire the actor's old loop.
    let old = w.effects().iter().find(|fx| {
        fx.track.request().key == r.key
            && matches!(fx.track.stage.motion.as_str(), KALLA_A | KALLA_B)
    })?;
    let (mode, back) = next_kalla_mode(w);
    Some(InputAction::Apply(vec![
        Command::RemoveEntity(old.track.origin.entity),
        mode,
        back.into(),
    ]))
}

fn saya(w: &World, r: Request, x: f64) -> Vec<Command> {
    saya_field(w, r, x, false)
}

fn saya_field(w: &World, r: Request, x: f64, blade: bool) -> Vec<Command> {
    let (n, interval) = multi(w, r, "attack");
    let width = field(record(r.key), 1);
    let duration = |name: &str| {
        w.library()
            .motion(r.key, name, 1.)
            .map_or(0., |m| m.clock.duration_ms)
    };
    let circle = w.library().object_motion(20012, 0).map_or(0., duration);
    let body = "newsummonghostsayabodystart_00";
    // Both glows wrap in place. Only the figure changes clips before the
    // circle fades, so give its loop a separate, cast-local release group.
    let held = |name: &str, depth, group| {
        let mut fx = Effect::new(name).attach().depth(depth);
        fx.hold_last = true;
        fx.group = Some(group);
        fx
    };
    let floor = Spawn::new(20012, "attack")
        .x(x)
        .depth(-3)
        .radius(width)
        .pulses(n, interval)
        .on(
            When::Enter,
            held("newsummonghostsayabodyeffectaback_00", -2, r.key.id),
        )
        .on(
            When::Enter,
            held("newsummonghostsayabodyeffectb_00", 1, r.key.id),
        )
        // The empty-room recording shows Saya before "Create Saya Body".
        .on(When::Enter, Effect::new(body).behind().attach())
        .on(
            When::Time(duration(body)),
            held("newsummonghostsayabodyloop_00", -1, 20012),
        )
        .on(When::Time(circle), Command::Hide)
        .on(
            When::Time(circle),
            held("newsummoncirclesayaloop_00", -3, r.key.id),
        )
        .on(
            When::Time((n - 1) as f64 * interval),
            Command::Local("sayaLastPulse", 1.),
        );
    let floor = if blade {
        // Keep the real contact volume, target filtering and pulse clock.
        // Only this 20012 hands its contacts to children at the field
        // origin. The parent cannot apply damage or a hit reaction.
        let mut field = floor.map_hit(|mut hit| {
            hit.contact_only = true;
            hit
        });
        for pulse in 0..n {
            let at = When::Time(pulse as f64 * interval);
            field = field
                .on(at, Command::Recheck)
                .on(at, Command::Trigger("bladeSayaPulse"));
        }
        field
    } else {
        floor.relay()
    };
    vec![
        Command::Recall(vec![36]),
        Command::Set("lastGhost", 36.),
        floor.into(),
    ]
}

fn saya_fade(t: &Track, fade: f64) -> [Command; 3] {
    let mut end = Effect::new("newsummonghostsayabodyend_00")
        .behind()
        .attach();
    end.group = Some(t.skill());
    [
        Command::Limit(t.elapsed + fade),
        Command::ClearLayers(t.object),
        Command::Effect(end),
    ]
}

pub(super) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    let rate = (rate(w, r.key) * 100.).floor() / 100.;
    let m = record(r.key);
    let data = |i| row(m, r.level, i);
    Ok(match r.key.id {
        18 => {
            // 7142 links Keiga at AppendGhostStep, just before the back layer.
            let append = When::Marker("AppendGhostStep");
            let duration = if data(0) > 0. { data(0) } else { -1. };
            vec![
                Stage::new(430).rate(cast_rate(w, r, 430)),
                Stage::new(431)
                    .rate(rate)
                    .on(append, Command::Buff("keiga", duration))
                    .on(
                        append,
                        Effect::new("newghoststeponeffectback_00").behind().rate(1.),
                    ),
            ]
        }
        36 => {
            let mut stage = Stage::new(425).rate(rate);
            for c in saya(w, r, field(m, 0)) {
                stage = stage.frame(7, c);
            }
            vec![stage]
        }
        41 => {
            if learned(w, 244) > 0 {
                return Err("御鬼之极已让普戾蒙常驻，关闭该被动后再召唤");
            }
            let mut ghost = Spawn::new(109129011, "").x(field(m, 5));
            for (name, d) in [
                ("newsummoncirclebremenstart_00", -3),
                ("newsummonghostbremenbodyeffectaback_00", -1),
                ("newsummonghostbremenbodyeffectafront_00", 1),
                ("newsummonghostbremenbodyeffectb_00", 1),
            ] {
                ghost = ghost.on(When::Enter, Effect::new(name).depth(d));
            }
            ghost = ghost
                .on(When::Exit, Effect::new("newsummonghostbremenbodyloop_00"))
                .on(
                    When::Exit,
                    Effect::new("newsummoncirclebremenloop_00").depth(-3),
                );
            vec![
                Stage::new(185),
                Stage::new(186)
                    .enter(Command::Set("lastGhost", 41.))
                    .enter(Command::Buff("bremen", data(1)))
                    .enter(ghost),
            ]
        }
        82 => {
            let (mode, back) = next_kalla_mode(w);
            vec![
                Stage::new(357)
                    .whole()
                    .rate(cast_rate(w, r, 357))
                    .frame(3, Effect::new("kallanewcaststarteffect_00")),
                Stage::new(358)
                    .whole()
                    .rate(rate)
                    .frame(0, Effect::new("kallanewcastendeffect_00"))
                    .enter(mode)
                    .enter(Command::Buff("kalla", -1.))
                    .enter(back),
            ]
        }
        232 => vec![
            Stage::new("throw2")
                .rate(1.)
                .exit(Command::Recall(vec![41, 75])),
        ],
        _ => return Err("unknown"),
    })
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match (t.skill(), t.object, s) {
        (240, None, Signal::Trigger("bladePhantomSummon")) if t.variant() == 2 => {
            if let Some(r) = phantoms::available(w, 36)
                && let Some(mist) = w
                    .objects()
                    .iter()
                    .find(|o| o.track.object == Some(17024) && o.track.origin.cast == t.origin.cast)
            {
                let center = (mist.track.pose.x - t.pose.x) * f64::from(t.pose.dir);
                let x = center + field(record(r.key), 0);
                out.push(Command::Parallel(r, saya_field(w, r, x, true)));
            }
        }
        (36, Some(20012), Signal::Trigger("bladeSayaPulse")) => {
            for &i in &t.targets {
                out.push(phantoms::relay(t, i).into());
            }
        }
        (25 | 41, Some(id @ (109129010 | 109129011)), Signal::Update)
            if t.value("bladeGhostHold") > 0. =>
        {
            if w.now() - t.start >= t.value("bladeGhostHold") {
                out.push(Command::Local("bladeGhostHold", 0.));
                if let Some(path) = w.library().object_motion(id, 3) {
                    out.push(Command::ObjectMotion(path.into(), 1.));
                }
            } else if t.elapsed >= t.limit {
                if t.motion.clock.looped {
                    out.push(Command::LoopClip);
                } else if let Some(path) = w.library().object_motion(id, 2) {
                    out.push(Command::ObjectMotion(path.into(), 1.));
                }
            }
        }
        (5, None, Signal::Button("linked")) if w.selection().key.id == 265 => {
            if learned(w, 265) == 0 || learned(w, 6) == 0 {
                out.push(Command::Refuse("需要在噬灵鬼斩动作中解放"));
            } else if let Some(r) = linked(w, 36, Some(0)) {
                out.push(Command::Parallel(r, saya(w, r, 100.)));
            }
        }
        (232, None, Signal::Exit) => {
            // 7142: the existing circle enters state 4 at recovery, but its
            // pulse clock keeps running. Bind the deadline to that entity.
            let key = t.request().key.profession().skill(36);
            for obj in w.objects() {
                let saya = &obj.track;
                if saya.object == Some(20012)
                    && saya.request().key == key
                    && (1..t.origin.cast).contains(&saya.origin.cast)
                    && saya.value("sayaLastPulse") == 0.
                    && saya.value("sayaRecalled") == 0.
                {
                    let mut ops = vec![Command::Local("sayaRecalled", 1.)];
                    ops.extend(saya_fade(saya, field(record(key), 3)));
                    out.push(Command::Object(saya.origin.entity, ops));
                }
            }
        }
        (36, Some(20012), Signal::Update)
            if t.value("sayaLastPulse") != 0. || t.value("sayaRecalled") != 0. =>
        {
            // Time cues take effect after Update, before contact. Close only
            // after the final pulse, without restarting an earlier recall.
            let fade = field(record(t.request().key), 3);
            let last = t.value("sayaLastPulse") != 0. && t.strike().is_some_and(|hit| !hit.closed);
            if last {
                out.push(Command::Close);
            }
            if last && t.value("sayaRecalled") == 0. {
                out.extend(saya_fade(t, fade));
            } else if fade > 0. {
                let alpha = (255. * (t.limit - t.elapsed) / fade) as u8;
                out.push(Command::LayerAlpha(t.skill(), alpha));
            }
        }
        (36, Some(30582), Signal::Contact(i)) => {
            out.push(Command::Status(
                i,
                "freeze",
                row(record(t.request().key), t.request().level, 0),
            ));
        }
        (41, None, Signal::Enter) if t.index == 1 => {
            let p = t.pose;
            out.extend([
                Command::Set(
                    "bremenX",
                    p.x + field(record(t.request().key), 5) * p.dir as f64,
                ),
                Command::Set("bremenY", p.y),
            ]);
        }
        _ => {}
    }
}
pub(super) fn tick(w: &World, out: &mut Vec<Command>) {
    if let Some(b) = w.buffs().get("bremen") {
        let skill = record(b.origin.request.key);
        for (i, target) in w.targets().iter().enumerate() {
            let p = target.pose;
            if (p.x - w.var("bremenX")).hypot(2. * (p.y - w.var("bremenY"))) <= field(skill, 1) {
                out.push(Command::Status(i, "bremen", field(skill, 4)));
            }
        }
    }
}
