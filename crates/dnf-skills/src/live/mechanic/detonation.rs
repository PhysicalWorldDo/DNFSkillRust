//! Detonation is an order, not an additional attack. Each deployment
//! consumes its own fuse and keeps the original cast and target checks.
use super::*;

pub(in crate::live) fn command(w: &World, t: &Track, out: &mut Vec<Command>) {
    let p = t.pose;
    for obj in w.objects() {
        let unit = &obj.track;
        if !matches!(unit.stage.name.as_str(), "mechanicRX" | "mechanicTimer")
            || unit.value("armed") != 0.
            || (unit.pose.x - p.x).hypot(unit.pose.y - p.y) > 1210.
        {
            continue;
        }
        out.push(Command::Object(
            unit.origin.entity,
            vec![Command::Trigger("mechanicIgnite")],
        ));
    }
}

pub(in crate::live) fn ignite(w: &World, t: &Track, out: &mut Vec<Command>) {
    if t.value("armed") != 0. {
        return;
    }
    let Some(s) = six_profession_catalog().find(t.request().key) else {
        return;
    };
    let Ok(cast) = rule(s, t.variant()) else {
        return;
    };
    let empty = t.value(EMPTY_ROUTE) != 0.;
    let route = if empty {
        cast.empty.as_deref().unwrap_or(cast)
    } else {
        cast
    };
    let index = if t.skill() == 105 {
        t.value("counterSlot") as usize
    } else {
        usize::from(t.value("second") != 0.)
    };
    let Some(blast) = route.delegated.as_ref().and_then(|d| d.objects.get(index)) else {
        return;
    };
    let mut child = blast.spawn(w, 0, index, None, empty);
    if t.object == Some(60060) {
        let Some(device) = route.delegated.as_ref() else {
            return;
        };
        for i in 1..device.objects.len() {
            if let Ok(sub) = counter_unit(w, t.request(), device, i) {
                out.push(sub.from(t.pose).into());
            }
        }
    }
    child.origin = Some(t.pose);
    child.offset = if t.skill() == 27 {
        [40., 0., 20.]
    } else {
        [0., 0., blast.layer.pos[2]]
    };
    out.extend([
        Command::Local("armed", 1.),
        Command::Limit(t.elapsed + blast.layer.ms.unwrap_or(405.)),
        child.into(),
    ]);
}

pub(super) fn counterattack(w: &World, r: Request, d: &Delegated) -> Result<Command, &'static str> {
    if d.objects.len() != 4
        || !matches!(
            d.controller,
            Controller::Passive {
                passive: 119,
                level: 14
            }
        )
        || d.objects
            .iter()
            .any(|o| o.id != 22215 || o.layer.pos[2] != 30.)
    {
        return Err("invalidSummon");
    }
    // Check both body clips before charging. Children are only registered
    // when the parent actually explodes, even on an early detonation.
    for i in 1..4 {
        counter_unit(w, r, d, i)?;
    }
    let main = counter_unit(w, r, d, 0)?;
    Ok(Command::Schedule(w.now() + 382., vec![main.into()]))
}

fn counter_unit(w: &World, r: Request, d: &Delegated, index: usize) -> Result<Spawn, &'static str> {
    let parent = &d.objects[0].layer;
    let layer = &d.objects[index].layer;
    let (template, at, x, y) = if index == 0 {
        (60060, 382., 0., 0.)
    } else {
        (60003, parent.at, parent.pos[0], parent.pos[1])
    };
    let fuse = layer.at - at;
    if fuse <= 0. {
        return Err("invalidSummon");
    }
    let life = fuse + layer.ms.ok_or("invalidSummon")?;
    let mut unit = deployment(w, r, template, life)?
        .at(layer.pos[0] - x, layer.pos[1] - y, 0.)
        .on(When::Enter, Command::Local("counterSlot", index as f64))
        .on(When::Time(fuse), Command::Trigger("mechanicIgnite"));
    unit.stage.name = "mechanicTimer".into();
    Ok(unit)
}
