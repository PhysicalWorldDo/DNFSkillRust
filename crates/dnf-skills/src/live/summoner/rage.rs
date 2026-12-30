//! Running Amok issues an order to an existing Kuruta. The summoner
//! recovers well before the last attack, or stays idle with VP2.
use super::*;

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let key = p.request.key.profession().skill(311);
    let unit = w
        .objects()
        .iter()
        .map(|o| &o.track)
        .rfind(|t| {
            t.stage.name == ring::MEMBER
                && t.object == Some(917)
                && t.request().key == key
                && t.value("dismissAt") == 0.
        })
        .ok_or("missingLead")?;
    let mut center = w.actor().pose;
    let v = p.request.variant;
    if v == 2 {
        // The option specifies 2000 px. Use maximum HP to rank the
        // available practice targets. No teleport path was observed.
        center = w
            .targets()
            .iter()
            .filter(|b| {
                b.hp > 0
                    && b.mode != "immune"
                    && (center.x - b.pose.x).hypot(center.y - b.pose.y) <= 2000.
            })
            .max_by_key(|b| b.start_hp)
            .ok_or("noTarget")?
            .pose;
    }
    let order = Command::Object(
        unit.origin.entity,
        vec![
            Command::Local("rageAt", w.now()),
            Command::Local("rageOption", f64::from(v)),
            Command::Local("rageStep", 0.),
            Command::Local("rageX", center.x),
            Command::Local("rageY", center.y),
            Command::Local("rageDir", f64::from(center.dir)),
            Command::Local("tauPattern", 0.),
            Command::Local("tauAttack", 0.),
            Command::Local("waited", 0.),
        ],
    );
    if v == 2 {
        p.stages.clear();
        p.autonomous.push(order);
    } else {
        let [charge, shoot] = p.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        charge.cues.push((When::Enter, order));
        shoot.duration = Some(364.);
    }
    Ok(())
}

pub(super) fn attack(w: &World, t: &Track, out: &mut Vec<Command>) {
    let v = t.value("rageOption") as u32;
    let (times, resume): (&[f64], f64) = match v {
        1 => (&[445., 1702.], 3040.),
        2 => (&[7., 562., 951., 1335., 1721., 2202.], 3210.),
        _ => (&[443., 995., 1379., 1764., 2149., 2632.], 3700.),
    };
    let n = t.value("rageStep") as usize;
    let Some(&due) = times.get(n) else { return };
    let start = t.value("rageAt");
    if w.now() - start < due {
        return;
    }
    // The roar has a target resolution, but no HP request. An axe
    // swung away from the bag resolves on a different entity.
    for (i, b) in w.targets().iter().enumerate() {
        let dx = b.pose.x - t.value("rageX");
        if b.hp > 0
            && b.mode != "immune"
            && dx.abs() <= 100.
            && (b.pose.y - t.value("rageY")).abs() <= 18.
            && (n == 0 || v == 2 || dx * t.value("rageDir") >= 0.)
        {
            out.push(Command::Targeted(i, Strike::contact_only()));
        }
    }
    out.push(Command::Local("rageStep", (n + 1) as f64));
    if n + 1 == times.len() {
        out.push(Command::Local("rageAt", 0.));
        // Restart the opener after the order, never catch up on an
        // interrupted charge or slash. Preserve the member's own VP.
        let opener = if t.variant() == 2 { 2406. } else { 2315. };
        out.push(Command::Local("awakened", start + resume - opener));
    }
}
