//! Torbellino locks its delayed cuts to the contact point. A ground
//! input with no target is refused, while a missed dive still lands.
use super::*;
const START: &str = "character/fighter/animation/torbellino_jump_start_talisman.ani";
const CATCH: &str = "character/fighter/animation/torbellino_jumpattacksuccess_body_talisman.ani";

pub(in crate::live) fn target(w: &World) -> Option<Pose> {
    let p = w.actor().pose;
    w.targets()
        .iter()
        .filter(|b| {
            let dx = (b.pose.x - p.x) * p.dir as f64;
            b.hp > 0
                && (b.pose.y - p.y).abs() <= 50.
                && dx.abs() <= 155.
                && (p.z > 0. || dx >= -20.)
        })
        .min_by(|a, b| (a.pose.x - p.x).abs().total_cmp(&(b.pose.x - p.x).abs()))
        .map(|b| b.pose)
}

pub(super) fn prepare(w: &World, plan: &mut Plan) -> Result<(), &'static str> {
    let p = w.actor().pose;
    let jump = w
        .active()
        .is_some_and(|a| a.stage.name == "airWalkJump" && p.z > 0.);
    plan.air = jump;
    plan.interrupt = jump;
    let Some(victim) = target(w) else {
        if !jump {
            return Err("noTarget");
        }
        plan.stages = vec![
            Stage::new(START)
                .ms(84.)
                .travel(Travel::Linear(10.))
                .arc(0., p.z * 0.95),
            Stage::new("character/fighter/animation/torbellino_jump_loop_talisman.ani")
                .ms(p.z / 0.59)
                .travel(Travel::Linear((p.z * 2.74).round()))
                .arc(0., 0.),
            Stage::new("character/fighter/animation/torbellino_dashend_body.ani")
                .ms(477.)
                .dx(85.),
        ];
        for stage in &mut plan.stages {
            stage.name = "torbellinoMiss".into();
            stage.rate = Some(1.558);
        }
        return Ok(());
    };
    let dx = (victim.x - p.x) * p.dir as f64;
    if jump {
        plan.stages[0] = Stage::new(START)
            .rate(1.558)
            .ms(37.)
            .manual_media()
            .travel(Travel::Linear(0.));
        plan.stages[1].motion = CATCH.into();
        // Entering from behind skips the secondary 50 ms pause.
        if dx < 0. {
            plan.stages[1].duration = Some(266.);
        }
    }
    plan.stages[0]
        .cues
        .push((When::Enter, Command::Local("spinX", victim.x)));
    plan.stages[0]
        .cues
        .push((When::Enter, Command::Local("spinY", victim.y)));
    plan.stages[1].travel = Travel::Stay;
    if plan.request.variant == 2 {
        plan.stages[3].travel = Travel::Stay;
        plan.stages[4].travel = Travel::Stay;
        plan.stages[3].cues.push((When::Enter, Command::Face(-1)));
        plan.stages[4].cues.push((When::Exit, Command::Face(1)));
    }
    Ok(())
}

pub(super) fn event(t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if s == Signal::Update && t.variant() == 2 && t.index == 3 {
        for cmd in out.iter_mut() {
            if let Command::Spawn(spawn) = cmd
                && spawn.id == 109129370
            {
                spawn.face = Some(-1);
            }
        }
    }
    if s != Signal::Travel {
        return;
    }
    let x = t.value("spinX");
    let y = t.value("spinY");
    let u = (t.elapsed / t.limit).min(1.);
    let p = match t.index {
        1 if u >= 1. => [x, y + 1., 34.],
        1 if t.from.z > 0. => {
            let target = x - 40. * f64::from(t.pose.dir);
            let progress = (t.elapsed / 155.).min(1.);
            let f = 1. - (1. - progress).powi(2);
            [
                t.from.x + (target - t.from.x) * f,
                y + 1.,
                t.from.z + (74. - t.from.z) * f,
            ]
        }
        3 if t.variant() == 2 => {
            // Both directions enter the right-hand dive. Hold the pose
            // at the impact point for 250 ms, then move to the landing.
            let ms = t.elapsed.min(66.) + (t.elapsed - 316.).max(0.);
            let f = (ms / 96.).min(1.);
            [x + 187. - 240. * f, y, 224. * (1. - f)]
        }
        4 if t.variant() == 2 => [x - 120. + 67. * (1. - u).powi(2), y, 0.],
        _ => return,
    };
    out.push(Command::Position(p));
}
