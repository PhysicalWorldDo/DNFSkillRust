use super::*;

fn route(w: &World) -> &'static [u32] {
    match w.actor().weapon.as_str() {
        "short" => &[29, 30, 31],
        "katana" => &[32, 33, 34, 35],
        "blunt" => &[36, 37, 38, 160],
        "heavy" => &[39, 40],
        _ => &[41, 42, 43],
    }
}

fn change_weapon(w: &World) -> InputAction {
    let mut r = w.selection();
    if w.actor().hp == 0 {
        return InputAction::Refuse("dead");
    }
    if w.active().is_some_and(|t| t.skill() != 0 || t.pose.z <= 0.) {
        return InputAction::Refuse("busy");
    }
    if w.now() < w.var("switchAt") {
        return InputAction::Refuse("cooldown");
    }
    let light = w.actor().weapon != "light";
    if light && learned(w, 33) == 0 {
        return InputAction::Refuse("state");
    }
    let hurt = r.key.id == 246 && r.variant == 1;
    let id = if !hurt && learned(w, 246) > 0 {
        246
    } else if learned(w, 37) > 0 {
        37
    } else {
        0
    };
    let license = record(r.key.profession().skill(33));
    let diff = row(license, license.level, 1) / 10.;
    let mut ops = vec![Command::Equip(
        if light { "light" } else { "short" },
        if light { diff } else { -diff },
    )];
    if hurt {
        ops.push(Command::Hp(-100));
    }
    r.key.id = id;
    r.variant = 0;
    r.level = learned(w, id);
    let cooldown = if id > 0 {
        grant(w, id, false, &mut ops);
        row(record(r.key), r.level, 0) * 100.
    } else {
        10000.
    };
    ops.push(Command::Set("switchAt", w.now() + cooldown));
    InputAction::Apply(vec![Command::Instant(r, ops)])
}

fn grant(w: &World, id: u32, vp: bool, out: &mut Vec<Command>) {
    let m = record(w.selection().key.profession().skill(id));
    let v = row(m, learned(w, id), if id == 246 { 2 } else { 1 });
    let speed = (v * if vp { 1.7 } else { 1. }).round() / 10.;
    out.extend([
        Command::Set("switchSpeed", speed),
        Command::Buff("weaponSwitch", field(m, 2)),
    ]);
    if id != 246 {
        return;
    }
    let air = w.actor().pose.z > 0. && !vp;
    let motion = if air {
        "mysticequipjump_body"
    } else {
        "mysticequip_body"
    };
    let art = if air {
        "mysticequipjump_shockwave"
    } else {
        "mysticequip_shockwave00"
    };
    let mut strike = Strike::new(
        "passiveobject/character/swordman/attackinfo/mysticequip.atk",
        1,
    );
    strike.sound = Some(String::new());
    out.push(Spawn::new(25952, 1).path(motion).strike(strike).into());
    out.push(Effect::new(art).rate(1.).into());
}

pub(super) fn input(w: &World, key: &str) -> Option<InputAction> {
    if key == "linked" && matches!(w.selection().key.id, 37 | 246) {
        return Some(change_weapon(w));
    }
    if key == "X"
        && let Some(a) = w.active()
        && a.skill() == 67
    {
        if a.index + 1 >= route(w).len() {
            return Some(InputAction::Refuse("window"));
        }
        let mut p = shared::basic::plan(w);
        if let InputAction::Play(ref mut plan) = p {
            plan.interrupt = true;
        }
        return Some(p);
    }
    None
}

pub(super) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    if r.key.id == 9 {
        return Ok(draw(w, r));
    }
    if w.active()
        .is_some_and(|a| a.stage.name == "basic" && w.combo() % 3 == 2)
    {
        return Err("window");
    }
    let weapon = w.actor().weapon.as_str();
    let mut stages = vec![];
    for (i, &n) in route(w).iter().enumerate() {
        let mut attack = Strike::new(if n == 160 { 95 } else { n - 3 }, i + 1);
        if matches!(weapon, "short" | "katana") {
            attack = attack
                .area([-42., -22., 0., 190., 44., 132.])
                .window(73., 205.);
        }
        let mut a = Stage::new(n)
            .strike(attack)
            .manual_media()
            .enter(voice("R_SM_ATK"));
        if r.variant == 0 {
            a = a.repeat();
        }
        match weapon {
            "light" => {
                for j in 1..=6 {
                    a = a.enter(
                        Effect::new(format!("light{}-{j}", i + 1))
                            .depth(if j < 4 { j - 4 } else { j - 3 })
                            .attach(),
                    );
                }
            }
            "short" => {
                let fx = format!("short_new_0{}", i + 1);
                a = a.enter(Effect::new(&fx).attach());
                if i != 1 {
                    a = a.enter(
                        Spawn::new(if i == 0 { 20149 } else { 20150 }, i + 1)
                            .path(format!("{fx}_wave"))
                            .speed(320.),
                    );
                }
            }
            "katana" => {
                for (name, depth) in [("under", -1), ("upper", 1)] {
                    a = a.enter(
                        Effect::new(format!("katana_new{}_{name}_effect", i % 2 + 1))
                            .depth(depth)
                            .attach(),
                    );
                }
            }
            "heavy" if mastery(w) >= 3 => {
                if n == 39 {
                    a = a.enter(Spawn::new(20098, 1).path("ura_ls_wind_05").x(104.));
                } else {
                    a = a.hold_at(40., 520.);
                }
            }
            "blunt" if n == 160 => a = a.frame(3, Effect::new("reslash_blunt03_dust01").behind()),
            _ => {}
        }
        stages.push(a);
    }
    Ok(stages)
}

fn draw(w: &World, r: Request) -> Vec<Stage> {
    let wpn = w.actor().weapon.as_str();
    let light = wpn == "light";
    let twin = matches!(wpn, "light" | "katana") && mastery(w) >= 7;
    let rate = rate(w, r.key);
    let v = r.variant;
    let mut ready = Stage::new(8)
        .manual_media()
        .enter(voice("SM_BAL_READY"))
        .enter(voice("DRAWING_SWORD_CAST"));
    if !light {
        ready = ready.enter(Effect::new("charge1").attach());
    }
    if v == 1 {
        ready = ready.rate(((rate * 1000.).round() * 1.43).trunc() / 1000.);
    }
    if wpn == "heavy" && mastery(w) >= 3 && v != 2 {
        ready = ready.hold_at(65., 520.);
    }
    let slash = |extra: bool| {
        // Light sword: CreateSlash and AddEffectAnimation are both on frame 1.
        // The VP1 arc follows the dummy's scale, independently of actor size.
        let create = if light { When::Frame(1) } else { When::Enter };
        let scale = if v == 1 { 1.45 } else { 1. };
        let arc = |name: &str, depth| {
            Effect::new(name)
                .depth(depth)
                .scale(if light { scale } else { 1. })
                .attach()
        };
        let mut a = Stage::new(9)
            .manual_media()
            .enter(voice("SM_BAL_SHOT"))
            .enter(voice("DRAWING_SWORD"))
            .on(create, arc("momentaryslash_none_under", -2))
            .on(create, arc("momentaryslash_none_upper", 1))
            .frame(9, voice("SWD_BAL_END"));
        if !extra && v == 2 && matches!(wpn, "short" | "blunt") {
            a = a.rate(rate / 0.6);
        }
        // VP2 draws both colors on a whiff. Its second hit belongs to
        // a per-target object created on contact, never a second area.
        let lightning = light && twin && v == 2;
        if lightning {
            a = a
                .on(create, arc("momentaryslash_white_ldodge_under", -1))
                .on(create, arc("momentaryslash_white_ldodge_upper", 2));
        }
        for additional in
            [extra, true]
                .into_iter()
                .take(if twin && v == 2 && !light { 2 } else { 1 })
        {
            let slot = if additional {
                if wpn == "light" { 177 } else { 175 }
            } else {
                match wpn {
                    "short" => 171,
                    "katana" => 172,
                    "blunt" => 173,
                    "heavy" => 174,
                    _ => 176,
                }
            };
            let key = if additional { 2 } else { 1 };
            let color = if additional { "red" } else { "blue" };
            a = a.on(
                create,
                Spawn::new(109133604, key)
                    .path("momentaryslashdummy")
                    .strike(Strike::new(slot, key).pause(0.))
                    .rate(if light { rate } else { 1. })
                    .scale(scale),
            );
            if let Some(wav) = w.weapon_cue(r.key, additional as usize) {
                a = a.enter(voice(wav));
            }
            for (name, depth) in [("upper", 2), ("under", -1)] {
                a = a.on(
                    create,
                    arc(&format!("momentaryslash_{color}_ldodge_{name}"), depth),
                );
            }
        }
        if lightning && let Some(wav) = w.weapon_cue(r.key, 1) {
            a = a.enter(voice(wav));
        }
        if wpn == "short" && mastery(w) >= 7 {
            a = a.enter(Spawn::new(20067, 2).path("start").speed(600.).life(650.));
        }
        a
    };
    if twin && v != 2 {
        vec![ready, slash(false), slash(true)]
    } else {
        vec![ready, slash(false)]
    }
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let weapon = w.actor().weapon.as_str();
    match (t.skill(), t.object, s) {
        (67, None, Signal::Contact(i)) if weapon == "light" => {
            if let Some(atk) = t.strike() {
                // DualSwordHit stays at the slash origin. Only its damage
                // targets the victim, with the blade's hit stop on its own track.
                let mut follow = Strike::new(&atk.slot, &atk.key);
                follow.direct = Some(i);
                follow.pause = t.table.as_ref().and_then(|table| table.pause);
                out.push(
                    Spawn::new(20029, "")
                        .from(t.pose)
                        .strike(follow)
                        .delay(55.)
                        .life(55.)
                        .hide()
                        .into(),
                );
            }
        }
        (67, None, Signal::Enter) if t.stage.motion == "40" && mastery(w) >= 3 && w.held("A") => {
            out.push(Effect::new("heavyweaponcombochargedodge").attach().into())
        }
        (67, None, Signal::Update) if t.held >= 520. && t.scale == 1. => {
            out.push(Command::Scale(1.3))
        }
        (9, None, Signal::Button("A")) => out.push(Command::Local("extra", 1.)),
        (9, None, Signal::Exit) if t.index == 1 && t.value("extra") == 0. => {
            out.push(Command::StopAfter)
        }
        (9, None, Signal::Frame(10))
            if t.index == 1 && t.origin.cast as f64 == w.var("gripCast") =>
        {
            out.push(Command::Retime(10, rate(w, t.request().key)))
        }
        (9, Some(109133604 | 20067), Signal::Contact(i)) => {
            if t.variant() == 2 && weapon == "light" && mastery(w) >= 7 {
                out.push(
                    Spawn::new(30582, "")
                        .strike(Strike::new(177, 2).pause(0.))
                        .lock(i)
                        .hide()
                        .life(2. * w.dt())
                        .into(),
                );
            }
            if t.variant() == 1
                && learned(w, 246) > 0
                && t.origin.cast as f64 != w.var("gripCast")
                && let Some(grip) = crate::registry::linked(w, 246, Some(0))
            {
                out.push(Command::Set("gripCast", t.origin.cast as f64));
                // The wave selects MysticEquip group 0. Keep the original
                // cast ID for the once-per-cast guard and subsequent targets.
                out.push(Command::Owner(grip));
                grant(w, 246, true, out);
                out.push(Command::Owner(t.request()));
            }
            let target = &w.targets()[i];
            if weapon == "blunt"
                && t.strike().is_some_and(|a| a.key == "attack1")
                && (target.fixed
                    || target.control_immune
                    || matches!(target.state, "down" | "armor"))
            {
                out.push(Spawn::new(0, 2).life(50.).hide().lock(i).into());
            }
        }
        _ => {}
    }
}
