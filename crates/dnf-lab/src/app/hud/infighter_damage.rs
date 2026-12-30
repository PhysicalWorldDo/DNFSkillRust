//! Match damage digits to settlement events, independently of arena HP locking.
//! Both the live room and the recorder use the same simulation clock.
use super::{BRASS, Board, Color, GLASS, GOLD, MUTED, PAPER};
use dnf_render::{FrameTransform, SceneSprite};
use dnf_runtime::Session;
use dnf_script::{FrameImage, FrameScript, MotionScript};
use dnf_sim::world::{EventKind, World};
use std::collections::VecDeque;
use std::sync::LazyLock;

const FONT: &str = "cn/common/etc/damagefontskin/damagefont00.img";
const RISE_MS: f64 = 600.;
const FADE_MS: f64 = 100.;
const CRIT_FLASH_MS: f64 = 150.;
const NORMAL_FLASH_MS: f64 = 200.;
const CRIT: u32 = 10;
const NORMAL: u32 = 50;

// C08x03 / C16x01 (312 VP2) and C06x01 (305) first match the orange
// glyph at 149.97, 150.01 and 158.33 ms after the first visible stroke.
// Orange expands a second time. Yellow settles directly (C03x00 / C18x00).
fn pop_duration(critical: bool) -> f64 {
    if critical {
        2. * CRIT_FLASH_MS
    } else {
        NORMAL_FLASH_MS
    }
}

fn lifetime(critical: bool) -> f64 {
    pop_duration(critical) + RISE_MS + FADE_MS
}

#[derive(Debug, PartialEq)]
struct DigitPose {
    white: bool,
    zoom: f32,
    rise: f32,
    alpha: u8,
}

impl DigitPose {
    // The easing is a fit to the visible silhouette, not a hit clock. The
    // last 100 ms carry the glyph about 38 px at the 2.4x trial scale.
    // Fitted half opacity is at +929 ms for orange and +829 ms for yellow.
    fn sample(age: f64, critical: bool) -> Option<Self> {
        if !(0.0..lifetime(critical)).contains(&age) {
            return None;
        }
        let flash = if critical {
            CRIT_FLASH_MS
        } else {
            NORMAL_FLASH_MS
        };
        let pop = pop_duration(critical);
        let white = age < flash;
        let zoom = if white {
            let initial = if critical { 0.5 } else { 1.2 };
            1. + (initial - 1.) * (1. - age / flash).powi(2)
        } else if age < pop {
            let t = (age - flash) / (pop - flash);
            1. + t * (1. - t)
        } else {
            1.
        };
        let rise = 1. - (1. - ((age - pop) / RISE_MS).clamp(0., 1.)).powi(2);
        let opacity = ((lifetime(critical) - age) / FADE_MS).min(1.).powi(2);
        Some(Self {
            white,
            zoom: zoom as f32,
            rise: (10. * rise + 16. * (1. - opacity)) as f32,
            alpha: (255. * opacity).round() as u8,
        })
    }

    fn transform(&self, frame: &FrameScript) -> Option<FrameTransform> {
        if self.white {
            Some(FrameTransform::with_avatar_overlay(frame, None, [255; 4]))
        } else {
            FrameTransform::with_instance(frame, None, [1.; 2], [false; 2], self.alpha, false)
        }
    }
}

static DIGITS: LazyLock<MotionScript> = LazyLock::new(|| MotionScript {
    id: FONT.into(),
    frames: (0..60)
        .map(|index| FrameScript {
            index,
            duration_ms: 1.,
            images: vec![FrameImage {
                path: FONT.into(),
                index,
            }],
            scale: [1.; 2],
            alpha: 1.,
            ..Default::default()
        })
        .collect(),
    ..Default::default()
});

#[derive(Clone, Copy)]
enum Impact {
    /// Freeze the impact point as the target is knocked away.
    Room([f32; 3]),
    Copy,
    Finish {
        cast: u64,
        caster: [f32; 2],
        dir: i32,
    },
}

struct Number {
    time: f64,
    target: usize,
    impact: Impact,
    row: usize,
    digits: Vec<u32>,
    critical: bool,
}

impl Number {
    // ICE125, ICE130 and ICE137 at 2.4 px/unit. Between consecutive
    // glyphs we see 43–44 px in orange, 34–35 px in yellow, and 22 px
    // after a 1 in either colour. Keep the original terminal cell anchor
    // for a single glyph and zoom around the whole number.
    fn advance(&self, index: u32) -> f32 {
        if index == NORMAL + 1 || index == CRIT + 1 {
            9.
        } else if self.critical {
            18.
        } else {
            14.4
        }
    }

    fn active(&self, now: f64) -> bool {
        (0.0..lifetime(self.critical)).contains(&(now - self.time))
    }
}

#[derive(Default)]
pub(in crate::app) struct DamageHud {
    pub(in crate::app) contacts: u32,
    cursor: usize,
    recent: VecDeque<Number>,
    last: Option<(usize, i64, i64)>,
}

impl DamageHud {
    pub(in crate::app) fn active(&self, now: f64) -> bool {
        self.recent.iter().any(|hit| hit.active(now))
    }

    // In live play the session drains its entire event queue immediately after this.
    pub(in crate::app) fn consume(&mut self, session: &Session) {
        self.sync(session);
        self.cursor = 0;
    }

    // Recorders retain events. Repeated samples must not replay older writes.
    pub(in crate::app) fn sync(&mut self, session: &Session) {
        let w = session.world();
        let key = w.selection().key;
        if (key.job, key.branch) != (14, 5) {
            return;
        }
        let events = session.events();
        for e in &events[self.cursor.min(events.len())..] {
            match &e.kind {
                EventKind::Accept { .. } => self.contacts += 1,
                EventKind::Write {
                    target,
                    target_pose,
                    key,
                    amount,
                    net,
                    critical,
                    damage_input: Some(_),
                    ..
                } => {
                    let Some((index, t)) = w
                        .targets()
                        .iter()
                        .enumerate()
                        .find(|(_, t)| t.id == *target)
                    else {
                        continue;
                    };
                    self.last = Some((index, *amount, *net));
                    if *amount <= 0 {
                        continue;
                    }
                    let impact = match (e.skill.job, e.skill.branch, e.skill.id, key.as_str()) {
                        // C08, B01 and C16: hideObject remains in force for
                        // attack1. Retain the writes and the HP panel above.
                        (14, 5, 316, "attack1") => continue,
                        (14, 5, 316, "attack2") => Impact::Copy,
                        (14, 5, 316, "attack3") => {
                            let p = w.actor().pose;
                            Impact::Finish {
                                cast: e.cast,
                                caster: [p.x as f32, p.y as f32],
                                dir: p.dir,
                            }
                        }
                        _ => Impact::Room([
                            target_pose.x as f32,
                            target_pose.y as f32,
                            (target_pose.z + t.hull[2] + t.hull[5] * 0.56) as f32,
                        ]),
                    };
                    // Choose the row at settlement time. A number that
                    // expired before the next rendered frame could still
                    // have occupied a row when a later hit landed.
                    self.recent.retain(|n| n.active(e.time));
                    let row = self
                        .recent
                        .iter()
                        .rev()
                        .find(|n| n.target == index)
                        .map_or(0, |n| (n.row + 1) % 8);
                    let base = if *critical { CRIT } else { NORMAL };
                    // A settled write and its simulation step can round to
                    // adjacent f64 values. Preserve the event timestamp, but
                    // do not discard its very first sample as a future hit.
                    let time = if e.time.next_down() == w.now() {
                        w.now()
                    } else {
                        e.time
                    };
                    self.recent.push_back(Number {
                        time,
                        target: index,
                        impact,
                        row,
                        digits: amount
                            .to_string()
                            .bytes()
                            .map(|b| base + u32::from(b - b'0'))
                            .collect(),
                        critical: *critical,
                    });
                }
                _ => {}
            }
        }
        self.cursor = events.len();
        // A later yellow number may expire before a preceding critical hit.
        self.recent.retain(|n| n.active(w.now()));
    }

    pub(in crate::app) fn sprites(
        &self,
        w: &World,
        project: impl Fn(f32, f32, f32) -> [f32; 2],
        scale: f32,
        canvas: [u32; 2],
    ) -> Vec<SceneSprite<'static>> {
        let mut out = Vec::new();
        for n in &self.recent {
            let Some(pose) = DigitPose::sample(w.now() - n.time, n.critical) else {
                continue;
            };
            // copyMonster uses the cinematic centre. moveDamageToFinishPos
            // follows the upper blast, even when its camera returns to the
            // room. K79/K88/K89 are displaced horizontally by the same
            // amount as the nameplate and bag, relative to C08/B01.
            let [width, height] = canvas.map(|v| v as f32);
            let unit = height / 600.;
            let ([cx, cy], scale, gap, line) = match n.impact {
                Impact::Room([x, y, z]) => (project(x, y, z), scale, 25., 22.),
                Impact::Copy => ([width * 0.5, 260. * unit], unit, 10., 12.),
                Impact::Finish {
                    cast,
                    caster: [x, y],
                    dir,
                } => {
                    let dx = dir as f32 * 177.;
                    let height_above_floor = 330.;
                    let point = if crate::app::scene::actor_motion_for_scene(w)
                        .is_some_and(|t| t.origin.cast == cast)
                    {
                        let [sx, sy] = w.screen_shake();
                        [
                            width * 0.5 + (dx + sx) * unit,
                            height * 2. / 3. + (sy - height_above_floor) * unit,
                        ]
                    } else {
                        project(x + dx, y, height_above_floor)
                    };
                    (point, unit, 10., 12.)
                }
            };
            let zoom = scale * pose.zoom;
            let terminal = if n.critical { 18. } else { 16. };
            let wide = n
                .digits
                .windows(2)
                .fold(terminal, |w, pair| w + n.advance(pair[0]));
            let side = if n.row % 2 == 0 { -1. } else { 1. };
            let mut left = cx + side * (gap + wide * 0.5) * scale - wide * zoom * 0.5;
            let rise = pose.rise + line * (n.row / 2) as f32;
            let top = cy - (rise + 10.) * scale;
            for &frame_index in &n.digits {
                let frame = &DIGITS.frames[frame_index as usize];
                out.push(SceneSprite {
                    motion: &DIGITS,
                    frame_index,
                    transform: pose.transform(frame),
                    anchor: [left, top],
                    facing: 1,
                    avatar: None,
                    scale: zoom,
                });
                left += n.advance(frame_index) * zoom;
            }
        }
        out
    }

    pub(super) fn target_panel(&self, board: &Board<'_>, w: &World) {
        let i = self.last.map_or(0, |(idx, ..)| idx);
        let Some(target) = w.targets().get(i) else {
            return;
        };
        let locked = target.mode == "lock";
        let label = if locked {
            "HP  ∞".to_owned()
        } else {
            format!("HP  {} / {}", target.hp, target.start_hp)
        };
        let ratio = if locked {
            1.
        } else {
            (target.hp as f32 / target.start_hp.max(1) as f32).clamp(0., 1.)
        };
        board.panel(board.area(532., 22., 636., 86.), GLASS, BRASS);
        let name = if target.is_skasa_training() {
            "冰龙".to_owned()
        } else if target.is_king_nugol() {
            "虫王戮蛊".to_owned()
        } else if target.is_balrog() {
            "巴洛克".to_owned()
        } else if target.goblin_motion().is_some() {
            "机械哥布林".to_owned()
        } else {
            format!("沙袋 {}", i + 1)
        };
        board.text(552., 48., 20., GOLD, format!("{name}    {label}"));
        if let Some((_, amount, net)) = self.last {
            board.text(
                858.,
                48.,
                18.,
                PAPER,
                format!("本次伤害 {amount}    扣血 {net}"),
            );
        } else {
            board.text(1010., 48., 18., MUTED, "等待命中");
        }
        let bar = board.area(552., 72., 596., 15.);
        board
            .paint
            .rect_filled(bar, 2., Color::from_rgb(75, 37, 38));
        if ratio > 0. {
            let hp = board.area(552., 72., 596. * ratio, 15.);
            board
                .paint
                .rect_filled(hp, 2., Color::from_rgb(197, 45, 38));
            board.paint.rect_filled(
                board.area(552., 72., 596. * ratio, 3.),
                1.,
                Color::from_rgb(249, 97, 78),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnf_runtime::{Media, Scenario};
    use dnf_skills::SkillKey;
    use serde_json::json;
    use std::sync::Arc;

    static MEDIA: LazyLock<Arc<Media>> = LazyLock::new(|| Arc::new(Media::embedded().unwrap()));

    fn test_session(id: u32, critical: bool) -> Session {
        let mut scene = Scenario::new(SkillKey::new(14, 5, id), 0).unwrap();
        scene.options["criticalChance"] = u32::from(critical).into();
        scene.options["targets"] = json!([
            {"id":"limited", "dx":100, "hp":3},
            {"id":"locked", "dx":100, "hp":1000, "mode":"lock"}
        ]);
        scene.options["stats"] = json!({
            "base":0., "physical":100., "strength":0., "divisor":250.,
            "variation":0., "reduction":0., "targetFactor":1.,
            "secondary":0.25, "finalFactor":1.
        });
        Session::new(MEDIA.clone(), scene).unwrap()
    }

    #[test]
    fn fatal_impact_write_on_a_step_boundary_survives_all_sampling_orders() {
        // ICE151x02 / x03. The simulated attack3 is emitted at
        // 376.00000000000006 ms while that step ends at exactly 376 ms.
        for ticks in [
            &[0., 376., 400., 1000.][..],
            &[0., 400., 1000.],
            &[0., 1000.],
        ] {
            let mut scene = Scenario::new(SkillKey::new(14, 5, 312), 2).unwrap();
            scene.options["criticalChance"] = 1.into();
            scene.options["targets"] =
                json!([{"body":"skasaTraining", "calibration":"cn7142", "dx":100}]);
            let mut s = Session::new(MEDIA.clone(), scene).unwrap();
            let mut hud = DamageHud::default();
            for &time in ticks {
                s.play_to(time);
                hud.sync(&s);
                hud.sync(&s);
                if time == 0. {
                    assert!(hud.recent.is_empty());
                    continue;
                }
                assert_eq!(hud.last, Some((0, 14503, 0)));
                assert_eq!(hud.recent.len(), 1, "{ticks:?} at {time}");
                let sprites = hud.sprites(s.world(), |x, y, _| [x, y], 2.4, [2560, 1440]);
                let ids: Vec<_> = sprites.iter().map(|s| s.frame_index).collect();
                assert_eq!(ids, [11, 14, 15, 10, 13]);
            }
            s.play_to(1380.);
            hud.sync(&s);
            assert!(hud.recent.is_empty());
        }
    }

    #[test]
    fn sparse_capture_keeps_grab_blow_labels_at_the_three_hit_positions() {
        // GOB201x00 and GOB202x00 show three digits near the grip while
        // the mechanical goblin has already flown away to the right.
        for dir in [-1, 1] {
            let mut scene = Scenario::new(SkillKey::new(14, 5, 291), 0).unwrap();
            scene.options["x"] = 600.into();
            scene.options["dir"] = dir.into();
            scene.options["criticalChance"] = 0.into();
            scene.options["targets"] = json!([{"body":"mechanicalGoblin","dx":100}]);
            let mut s = Session::new(MEDIA.clone(), scene).unwrap();
            let mut dense = DamageHud::default();
            for step in 1..=265 {
                s.play_to(f64::from(step * 4));
                dense.sync(&s);
                if !matches!(step, 205 | 265) {
                    continue;
                }
                let mut sparse = DamageHud::default();
                sparse.sync(&s);
                sparse.sync(&s);
                let world = s.world();
                assert!((world.targets()[0].pose.x - 600.).abs() > 140.);
                let anchors = |hud: &DamageHud| {
                    hud.sprites(world, |x, y, z| [x, y - z], 1., [1700, 956])
                        .into_iter()
                        .map(|digit| digit.anchor)
                        .collect::<Vec<_>>()
                };
                let expected = anchors(&dense);
                // The first digit expires between the two samples. Its
                // expiry must not move the two remaining ones to new rows.
                assert_eq!(expected.len(), if step == 205 { 3 } else { 2 });
                assert_eq!(anchors(&sparse), expected, "step {step} facing {dir}");
                assert!(expected.iter().all(|p| (p[0] - 600.).abs() < 110.));
            }
        }
    }

    #[test]
    fn pugnus_keeps_settlements_and_moves_only_the_visible_digits() {
        for dir in [-1, 1] {
            let mut scene = Scenario::new(SkillKey::new(14, 5, 316), 0).unwrap();
            scene.options["dir"] = dir.into();
            scene.options["targets"] = json!([{"id":"bag","dx":100,"mode":"lock"}]);
            let mut session = Session::new(MEDIA.clone(), scene).unwrap();
            let mut hud = DamageHud::default();
            for (ms, contacts, visible) in [
                (1040., 5, 0),
                (4920., 6, 1),
                (6452., 11, 5),
                (6668., 11, 5),
                (6980., 11, 5),
            ] {
                session.play_to(ms);
                hud.sync(&session);
                assert_eq!(hud.contacts, contacts);
                assert_eq!(hud.recent.len(), visible);
                let (_, amount, net) = hud.last.unwrap();
                assert!(amount > 0 && net == 0);
                let world = session.world();
                let caster = world.actor().pose;
                let render = |shift: f32| {
                    hud.sprites(
                        world,
                        |x, y, z| {
                            [
                                1280. + shift + (x - caster.x as f32) * 2.4,
                                1092. + (y - caster.y as f32 - z) * 2.4,
                            ]
                        },
                        2.4,
                        [2560, 1440],
                    )
                };
                let sprites = render(0.);
                // K79/K88/K89 return 120 px to the right of C08/B01.
                // While the cut-in is active the room pan has no effect.
                let offset = if ms < 6660. { 0. } else { 120. };
                for (a, b) in sprites.iter().zip(render(120.)) {
                    assert!((b.anchor[0] - a.anchor[0] - offset).abs() < 0.01);
                    assert_eq!(a.anchor[1], b.anchor[1]);
                }
                assert_eq!(
                    sprites.len(),
                    hud.recent.iter().map(|n| n.digits.len()).sum::<usize>()
                );
                if contacts == 6 {
                    assert!(sprites.iter().all(|s| (510.0..620.).contains(&s.anchor[1])));
                } else if contacts == 11 {
                    assert_eq!(world.active().is_some(), ms < 6681.);
                    let range = if ms < 6660. { 20.0..170. } else { 120.0..300. };
                    assert!(sprites.iter().all(|s| range.contains(&s.anchor[1])), "{ms}");
                    assert!(
                        sprites
                            .iter()
                            .all(|s| (s.anchor[0] - 1280.) * (dir as f32) > 0.)
                    );
                }
            }
            session.play_to(7600.);
            hud.sync(&session);
            assert!(hud.recent.is_empty());
        }
    }

    #[test]
    fn independent_targets_show_full_damage_on_overkill_and_lock_without_fake_hp_loss() {
        for critical in [true, false] {
            let mut s = test_session(305, critical);
            let mut digits = DamageHud::default();
            s.play_to(800.);
            digits.sync(&s);
            digits.sync(&s);
            assert_eq!(digits.recent.len(), 2);
            assert_eq!(digits.contacts, 3); // one dash plus two wave contacts
            assert_eq!(s.world().targets()[0].hp, 0);
            assert_eq!(s.world().targets()[1].hp, 1000);
            let (i, amount, net) = digits.last.unwrap();
            assert_eq!((i, net), (1, 0));
            assert!(amount > 3);
            let sprites = digits.sprites(s.world(), |x, y, z| [x, y - z], 1., [1700, 956]);
            let expected: Vec<_> = s
                .events()
                .iter()
                .filter_map(|e| {
                    if let EventKind::Write { amount, .. } = e.kind {
                        Some(amount.to_string())
                    } else {
                        None
                    }
                })
                .collect();
            let expected = expected
                .concat()
                .bytes()
                .map(|b| u32::from(b - b'0') + if critical { CRIT } else { NORMAL })
                .collect::<Vec<_>>();
            assert_eq!(
                sprites.iter().map(|s| s.frame_index).collect::<Vec<_>>(),
                expected
            );
            assert!(
                sprites
                    .iter()
                    .all(|s| s.motion.frames[s.frame_index as usize].images[0].path == FONT)
            );
            assert!(digits.active(s.world().now()));
            s.advance(lifetime(critical));
            digits.sync(&s);
            assert!(!digits.active(s.world().now()));
            assert!(digits.recent.is_empty());
            assert_eq!(digits.last, Some((1, amount, 0)));
        }
    }

    #[test]
    fn multi_digit_advances_match_the_native_ice_dragon_labels() {
        // WGC source pixels at 2560x1440. Integer colour masks locate a
        // single glyph within ~2 px. Both colours advance less after “1”.
        let mut s = test_session(305, false);
        s.play_to(500.);
        for (critical, value, dx) in [
            (true, "124", &[22., 44.][..]),        // ICE137 x00
            (true, "1944", &[22., 44., 43.][..]),  // ICE125 x00
            (true, "3685", &[44., 43., 44.][..]),  // ICE130 x04
            (false, "1295", &[22., 34., 34.][..]), // ICE137 x02
            (false, "8217", &[37., 33., 22.][..]), // ICE125 x01
            (false, "6489", &[34., 34., 37.][..]), // ICE130 x02
        ] {
            let mut hud = DamageHud::default();
            let base = if critical { CRIT } else { NORMAL };
            hud.recent.push_back(Number {
                time: 0.,
                target: 0,
                impact: Impact::Room([0.; 3]),
                row: 0,
                digits: value.bytes().map(|b| base + u32::from(b - b'0')).collect(),
                critical,
            });
            for scale in [1., 2.4] {
                let row = hud.sprites(s.world(), |_, _, _| [500.; 2], scale, [2560, 1440]);
                assert_eq!(row.len(), dx.len() + 1);
                for (pair, gap) in row.windows(2).zip(dx) {
                    let pixels = (pair[1].anchor[0] - pair[0].anchor[0]) * 2.4 / scale;
                    assert!((pixels - gap).abs() < 2.5, "{value}: {pixels} vs {gap}");
                    assert_eq!(pair[0].anchor[1], pair[1].anchor[1]);
                }
            }
        }
    }

    #[test]
    fn glyphs_enter_white_then_follow_their_own_pulse_and_native_fade() {
        // From the first visible white stroke, first colour score > 0.94
        // and 50% opacity, measured with float_audit.fade_crossing.
        for (crit, index, flash, initial, samples) in [
            (
                true,
                CRIT + 1,
                150.,
                0.5,
                &[(149.974, 928.942), (150.010, 927.324), (158.329, 925.308)][..],
            ),
            (
                false,
                NORMAL + 1,
                200.,
                1.2,
                &[(200., 830.514), (208.333, 832.249)][..],
            ),
        ] {
            let frame = &DIGITS.frames[index as usize];
            assert!(DigitPose::sample(-1., crit).is_none());
            assert_eq!(DigitPose::sample(0., crit).unwrap().zoom, initial);
            let before = DigitPose::sample(flash - 0.1, crit).unwrap();
            assert_eq!(
                before.transform(frame),
                Some(FrameTransform::with_avatar_overlay(frame, None, [255; 4]))
            );
            let colored = DigitPose::sample(flash, crit).unwrap();
            assert_eq!(colored.transform(frame), None);
            assert_eq!(colored.zoom, 1.);
            assert_eq!(
                DigitPose::sample(225., crit).unwrap().zoom,
                if crit { 1.25 } else { 1. }
            );
            let hold = DigitPose::sample(lifetime(crit) - 100., crit).unwrap();
            assert_eq!((hold.zoom, hold.alpha, hold.rise), (1., 255, 10.));
            let half = (0..=1000)
                .find(|&ms| DigitPose::sample(ms as f64, crit).unwrap().alpha <= 127)
                .unwrap();
            for &(colored, observed) in samples {
                assert!((flash - colored).abs() <= 10.);
                assert!((half as f64 - observed).abs() <= 10.);
            }
            let fading = DigitPose::sample(lifetime(crit) - 50., crit).unwrap();
            assert_eq!(fading.rise, 22.);
            assert_eq!(fading.transform(frame).unwrap().alpha, 64. / 255.);
            assert!(DigitPose::sample(lifetime(crit), crit).is_none());
        }
    }

    #[test]
    fn an_earlier_critical_digit_can_outlast_the_last_hit() {
        let mut session = test_session(305, true);
        session.play_to(800.);
        let mut hud = DamageHud::default();
        hud.sync(&session);
        let initial = hud.recent.front().unwrap().time;
        let later = hud.recent.back_mut().unwrap();
        later.critical = false;
        later.time = initial + 20.;
        assert!(hud.active(initial + 940.));
        session.play_to(initial + 940.);
        hud.sync(&session);
        assert_eq!(hud.recent.len(), 1);
        assert!(hud.recent[0].critical);
        assert!(!hud.active(initial + 1000.));
    }

    #[test]
    fn retained_and_drained_events_keep_the_same_independent_object_damage() {
        let mut recorder = test_session(315, false);
        let mut live = test_session(315, false);
        let mut rec = DamageHud::default();
        let mut game = DamageHud::default();
        for frame in 0..=140 {
            let ms = frame as f64 * 40.;
            live.play_to(ms);
            recorder.play_to(ms);
            rec.sync(&recorder);
            game.consume(&live);
            live.drain_events();
            assert_eq!(game.recent.len(), rec.recent.len());
            assert_eq!(game.contacts, rec.contacts);
            assert_eq!(game.last, rec.last);
        }
        assert!(game.last.is_some());
        assert_eq!(game.last.unwrap().0, 1);
    }
}
