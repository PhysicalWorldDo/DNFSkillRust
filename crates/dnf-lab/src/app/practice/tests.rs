use super::*;
use egui::Key;

mod audio;
mod command_input;

const STATUS_KEYS: [SkillKey; 4] = [
    SkillKey::new(1, 1, 40),
    SkillKey::new(7, 1, 40),
    SkillKey::new(16, 1, 41),
    SkillKey::new(16, 1, 42),
];

#[test]
fn complete_local_installation_can_open_every_registered_demo_in_the_skill_menu() {
    let root = resource_root();
    if !have_test_packs(&root) {
        return;
    }
    let mut game = Practice::load(&root, BLOOD_SWORD_KEY, 0).unwrap();
    let mut blocked = Vec::new();
    let mut tested = 0;
    for skill in six_profession_catalog().skills() {
        for variant in 0..skill.controls().tags.len() as u32 {
            let key = skill.key();
            let binding = Binding { key, variant };
            if binding.playable() {
                tested += 1;
                if !game.supports(binding) || game.enter(key, variant, true).is_err() {
                    blocked.push((key.to_string(), variant));
                }
            }
        }
    }
    assert!(tested > 657);
    assert!(
        blocked.is_empty(),
        "registered but unavailable in the window: {blocked:?}"
    );
}

#[test]
fn brutal_crusher_vp1_explodes_three_times_in_the_demo_and_on_u() {
    let root = resource_root();
    if !have_test_packs(&root) {
        return;
    }
    let key = SkillKey::new(0, 3, 348);
    let mut game = Practice::load(&root, key, 0).unwrap();
    let mut bar = Bar::preset(key.profession());
    let slot = KEYS.iter().position(|k| *k == Key::U).unwrap();
    bar.bind(slot, Binding { key, variant: 1 });
    for guided in [false, true] {
        if guided {
            game.enter(key, 1, true).unwrap();
            game.session.play_to(game.session.scene().until);
        } else {
            let trigger = Trigger::Key(Key::U);
            game.press(&bar, slot, trigger).unwrap();
            game.lift(trigger);
            game.session.advance(2500.);
        }
        assert_eq!(game.variant(), 1);
        let report = game.session.report();
        assert!(
            report.refused.is_empty() && report.missing.is_empty(),
            "guided={guided} {report:?}"
        );
        assert!(
            matches!(report.objects.as_slice(),
                [(a, 109128443), (b, 109128444), (c, 109128445)] if a < b && b < c),
            "guided={guided} {:?}",
            report.objects
        );
    }
}

#[test]
fn fatal_blood_and_bloody_rave_keep_their_slashes_in_demos_and_on_r_and_s() {
    let root = resource_root();
    if !have_test_packs(&root) {
        return;
    }
    let mut game = Practice::load(&root, BLOOD_SWORD_KEY, 0).unwrap();
    for (id, variant, button) in [(318, 1, Key::R), (79, 0, Key::S), (79, 2, Key::S)] {
        let key = SkillKey::new(0, 3, id);
        let mut bar = Bar::preset(key.profession());
        let slot = KEYS.iter().position(|k| *k == button).unwrap();
        bar.bind(slot, Binding { key, variant });
        for guided in [false, true] {
            if guided {
                game.enter(key, variant, true).unwrap();
                game.session.play_to(game.session.scene().until);
            } else {
                game.enter(BLOOD_SWORD_KEY, 0, false).unwrap();
                let trigger = Trigger::Key(button);
                game.press(&bar, slot, trigger).unwrap();
                game.lift(trigger);
                game.session.advance(2500.);
            }
            let r = game.session.report();
            let case = format!("{key} variant={variant} guided={guided}");
            assert_eq!(game.variant(), variant, "{case}");
            assert!(r.refused.is_empty() && r.missing.is_empty(), "{case} {r:?}");
            if id == 318 {
                let motions = r.motions.iter().map(|m| m.1.rsplit('/').next().unwrap());
                assert_eq!(
                    motions.collect::<Vec<_>>(),
                    [
                        "fatalblood1hitvp_body.ani",
                        "fatalblood2hit_body.ani",
                        "fatalblood3hitvp_body.ani",
                        "fatalblood2hit_body.ani",
                    ],
                    "{case}"
                );
                let count = |file: &str| r.effects.iter().filter(|e| e.1.ends_with(file)).count();
                assert_eq!(count("/2hitfrontb_00.ani"), 2, "{case}");
                assert_eq!(count("/fatalbloodvp1dashdust_00.ani"), 4, "{case}");
            } else {
                let slash = r
                    .effects
                    .iter()
                    .find(|e| e.1.ends_with("/bloodyraveback_01.ani"))
                    .unwrap()
                    .0;
                let impacts = r.objects.iter().filter(|o| o.1 == 20041).map(|o| o.0);
                assert_eq!(impacts.collect::<Vec<_>>(), [slash], "{case}");
                let mut attacks = r.hits.iter().filter(|h| h.2 == "attack");
                assert!(
                    attacks
                        .next()
                        .is_some_and(|h| h.0 > slash && h.0 < r.end[0].0),
                    "{case}"
                );
                assert!(attacks.next().is_none(), "{case}");
            }
        }
    }
}

#[test]
fn status_skills_run_from_the_demo_and_from_a_manual_shortcut() {
    let root = resource_root();
    if !have_test_packs(&root) {
        return;
    }
    let mut game = Practice::load(&root, BLOOD_SWORD_KEY, 0).unwrap();
    for key in STATUS_KEYS {
        let binding = Binding { key, variant: 0 };
        assert!(game.supports(binding), "{key}");
        let status = &binding.skill().manifest["live"]["status"];
        let mut bar = Bar::preset(key.profession());
        bar.bind(0, binding);
        assert_eq!(bar.slots[0], Some(binding));
        for guided in [true, false] {
            game.enter(key, 0, guided).unwrap();
            if guided {
                game.session.play_to(game.session.scene().until);
            } else {
                let trigger = Trigger::Key(Key::Q);
                game.press(&bar, 0, trigger).unwrap();
                game.lift(trigger);
                game.session.advance(1000.);
            }
            let report = game.session.report();
            assert!(
                report.refused.is_empty() && report.missing.is_empty(),
                "{report:?}"
            );
            assert!(
                matches!(report.begin.as_slice(), [(_, id)] if *id == key.id),
                "{report:?}"
            );
            assert!(
                report.motions.is_empty() && report.contacts.is_empty() && report.hits.is_empty()
            );
            if key.id == 40 {
                let world = game.session.world();
                assert!(world.flag("liveNenOff"));
                assert_eq!(
                    world.var("liveNenCount"),
                    if key.job == 1 { 2. } else { 5. }
                );
                assert!(report.effects.is_empty() && report.releases.is_empty());
            } else {
                let path = status["effect"]["motion"].as_str().unwrap();
                assert!(matches!(report.effects.as_slice(), [(_, p)] if p == path));
                assert!(matches!(report.releases.as_slice(), [(_, p)] if p == path));
            }
        }
    }
}

#[test]
fn status_requires_each_orb_frame_and_every_attached_effect_track() {
    let root = resource_root();
    if !have_test_packs(&root) {
        return;
    }
    let mut game = Practice::load(&root, BLOOD_SWORD_KEY, 0).unwrap();
    let media = game.session.media();
    let lib = test_library(&root);
    let mut incomplete = ScriptSet::default();
    for key in STATUS_KEYS {
        let skill = six_profession_catalog().find(key).unwrap();
        let status = &skill.manifest["live"]["status"];
        let effect = if key.id == 40 {
            status
        } else {
            &status["effect"]
        };
        let main = effect["motion"].as_str().unwrap();
        let mut scripts = ScriptSet::default();
        scripts
            .skills
            .insert(key, media.scripts.skills[&key].clone());
        let children = effect["children"].as_array().into_iter().flatten();
        for name in std::iter::once(main).chain(children.map(|c| c.as_str().unwrap())) {
            scripts
                .motions
                .insert(name.into(), media.scripts.motion(name).unwrap().clone());
        }
        let drawable = |scripts| status_drawable(&Media::new(Arc::new(scripts)), &lib, skill);
        assert!(drawable(scripts.clone()), "{key}");
        for (name, clip) in &scripts.motions {
            let mut missing = scripts.clone();
            missing.motions.remove(name);
            assert!(!drawable(missing), "{key} missing {name}");
            let mut partial = scripts.clone();
            let frames = &mut partial.motions.get_mut(name).unwrap().frames;
            let index = clip
                .frames
                .iter()
                .rposition(|f| !f.images.is_empty())
                .unwrap();
            frames[index].images.clear();
            assert!(!drawable(partial), "{key} missing frame {index} in {name}");
            let mut broken = scripts.clone();
            broken.motions.get_mut(name).unwrap().frames[index].images[0].index = u32::MAX;
            assert!(!drawable(broken), "{key} invalid IMG frame in {name}");
        }
        for i in 0..scripts.motions[main].layers.len() {
            let mut detached = scripts.clone();
            detached.motions.get_mut(main).unwrap().layers.remove(i);
            assert!(!drawable(detached), "{key} detached layer {i}");
        }
        // Keep a playable record and the rest of its images intact. Remove
        // just one orb cel or the last child from each local installation.
        if key.id == 40 {
            scripts.motions.get_mut(main).unwrap().frames[0]
                .images
                .clear();
        } else {
            let child = scripts.motions[main].layers.last().unwrap().clip.clone();
            scripts.motions.remove(&child);
        }
        incomplete.skills.append(&mut scripts.skills);
        incomplete.motions.append(&mut scripts.motions);
    }
    let partial = Arc::new(Media::new(Arc::new(incomplete)));
    for key in STATUS_KEYS {
        game.session = Session::new(partial.clone(), Scenario::new(key, 0).unwrap()).unwrap();
        let binding = Binding { key, variant: 0 };
        let mut bar = Bar::preset(key.profession());
        bar.bind(0, binding);
        assert_eq!(bar.slots[0], Some(binding));
        assert!(!game.supports(binding));
        assert!(game.enter(key, 0, true).is_err());
        assert!(game.enter(key, 0, false).is_err());
        assert!(game.press(&bar, 0, Trigger::Key(Key::Q)).is_err());
        assert!(game.session.events().is_empty());
    }
}

#[test]
fn roar_requires_resident_frames_and_nested_effect_images_before_binding() {
    let root = resource_root();
    let key = scene::roar::KEY;
    let Some(skill) = six_profession_catalog().find(key) else {
        return;
    };
    let live = &skill.manifest["live"];
    if live["roar"].is_null() || !have_test_packs(&root) {
        return;
    }
    let mut game = Practice::load(&root, BLOOD_SWORD_KEY, 0).unwrap();
    let media = game.session.media();
    let lib = test_library(&root);
    let binding = Binding { key, variant: 0 };
    assert!(roar_drawable(media, &lib, live));
    let mut subset = ScriptSet::default();
    subset
        .skills
        .insert(key, media.scripts.skills[&key].clone());
    let mut pending = vec![scene::roar::IDLE];
    pending.extend(scene::roar::BODY);
    for route in [live, &live["empty"]] {
        for fx in route["roar"]["fx"].as_array().unwrap() {
            pending.push(fx["motion"].as_str().unwrap());
        }
    }
    while let Some(name) = pending.pop() {
        let clip = media.scripts.motion(name).unwrap();
        if subset
            .motions
            .insert(name.to_owned(), clip.clone())
            .is_none()
        {
            pending.extend(clip.layers.iter().map(|layer| layer.clip.as_str()));
        }
    }
    let drawable = |scripts| roar_drawable(&Media::new(Arc::new(scripts)), &lib, live);
    assert!(drawable(subset.clone()));
    for path in std::iter::once(scene::roar::IDLE).chain(scene::roar::BODY) {
        let mut broken = subset.clone();
        broken
            .motions
            .get_mut(path)
            .unwrap()
            .frames
            .last_mut()
            .unwrap()
            .images
            .clear();
        assert!(!drawable(broken), "{path}");
    }
    let mut broken = subset.clone();
    broken
        .motions
        .get_mut(scene::roar::BODY[1])
        .unwrap()
        .layers
        .pop();
    assert!(!drawable(broken));
    let mut broken = subset.clone();
    let child = broken
        .motions
        .values_mut()
        .find(|m| m.id.ends_with("terribleroarwaveroof_hit01_01.ani"))
        .unwrap();
    child.frames[0].images[0].index = u32::MAX;
    assert!(!drawable(broken));
    let mut broken = subset.clone();
    let smoke = broken
        .motions
        .values_mut()
        .find(|m| m.id.ends_with("terribleroarwaveroofsmoke.ani"))
        .unwrap();
    smoke.frames[18].images[0].index = u32::MAX;
    assert!(!drawable(broken));
    let first = live["roar"]["fx"][0]["motion"].as_str().unwrap();
    subset.motions.remove(first);
    assert!(!drawable(subset.clone()));
    assert!(game.supports(binding));
    let mut bar = Bar::preset(key.profession());
    bar.bind(0, binding);
    for target in [0, 4] {
        game.target_type = target;
        game.spacing = 100;
        for guided in [true, false] {
            game.enter(key, 0, guided).unwrap();
            if !guided {
                let trigger = Trigger::Key(Key::Q);
                game.press(&bar, 0, trigger).unwrap();
                game.lift(trigger);
            }
            let world = game.session.world();
            assert!(world.var("liveRoarEnd") > 3000.);
            assert_eq!(world.flag("liveRoarEmpty"), target == 4);
        }
    }
    // Swapping the local installation must also invalidate the cached result.
    game.drawable_roar.take();
    let partial = Arc::new(Media::new(Arc::new(subset)));
    game.session = Session::new(partial, Scenario::new(key, 0).unwrap()).unwrap();
    assert!(!game.supports(binding));
    assert!(game.enter(key, 0, false).is_err());
    assert!(game.enter(key, 0, true).is_err());
    assert!(game.press(&bar, 0, Trigger::Key(Key::Q)).is_err());
    assert!(game.session.events().is_empty());
}

#[test]
fn effector_passive_keeps_the_selection_while_v_and_f3_use_the_verified_switch() {
    let root = resource_root();
    if !have_test_packs(&root) {
        return;
    }
    let passive = SkillKey::new(16, 1, 40);
    let Some(record) = six_profession_catalog().find(passive) else {
        return;
    };
    if record.manifest.get("live_passive").is_none() {
        return;
    }
    let binding = Binding::default_for(record);
    let source = shortcuts::demo_source(record, 0).unwrap();
    assert!(matches!(source.skill, 41 | 42));
    let path = source.manifest["live"]["status"]["effect"]["motion"]
        .as_str()
        .unwrap();
    let mut game = Practice::load(&root, passive, 0).unwrap();
    let mut bar = Bar::preset(passive.profession());
    assert!(!bar.bind(0, binding));
    assert!(!game.session.press_skill(passive, 0));
    let ctx = egui::Context::default();
    for button in [Key::V, Key::F3] {
        let mut out = ctx.run_ui(
            egui::RawInput {
                events: vec![key(button, true), key(button, false)],
                ..Default::default()
            },
            |ui| ui.input(|i| game.keyboard(i, &bar)).unwrap(),
        );
        out.textures_delta.clear();
        assert_eq!(game.guided, button == Key::F3);
        assert_eq!(game.selected().key(), passive);
        if game.guided {
            game.session.play_to(game.session.scene().until);
        } else {
            game.session.advance(1000.);
        }
        let report = game.session.report();
        assert!(matches!(report.begin.as_slice(), [(_, id)] if *id == source.skill));
        assert!(matches!(report.effects.as_slice(), [(_, p)] if p == path));
        assert!(matches!(report.releases.as_slice(), [(_, p)] if p == path));
    }
    game.target_type = 4;
    game.restart(true).unwrap();
    game.session.play_to(game.session.scene().until);
    let empty = game.session.report();
    assert!(empty.begin.is_empty() && empty.costs.is_empty() && empty.effects.is_empty());
    game.consume(None, None);
    assert_eq!(game.message, "此演练需要目标，按 F1 选择沙袋");
}

#[test]
fn roar_practice_uses_the_resident_for_both_rooms_and_explains_refusals() {
    let root = resource_root();
    let key = SkillKey::new(3, 5, 346);
    let Some(skill) = six_profession_catalog().find(key) else {
        return;
    };
    if skill.manifest["live"]["roar"].is_null() || !have_test_packs(&root) {
        return;
    }
    let mut game = Practice::load(&root, key, 0).unwrap();
    let mut bar = Bar::preset(key.profession());
    let binding = Binding { key, variant: 0 };
    bar.bind(0, binding);
    assert_eq!(bar.slots[0], Some(binding));
    let trigger = Trigger::Key(Key::Q);
    for (mode, count) in [(0, 25), (2, 25), (4, 29)] {
        game.target_type = mode;
        for guided in [true, false] {
            game.enter(key, 0, guided).unwrap();
            if guided {
                game.session.play_to(game.session.scene().until);
            } else {
                game.press(&bar, 0, trigger).unwrap();
                game.lift(trigger);
                game.session.advance(4000.);
            }
            let report = game.session.report();
            assert!(matches!(report.begin.as_slice(), [(_, 346)]), "{report:?}");
            assert!(
                report.motions.is_empty() && report.objects.is_empty() && report.summons.is_empty()
            );
            assert!(report.refused.is_empty() && report.missing.is_empty());
            assert!(report.contacts.is_empty() && report.hits.is_empty());
            assert_eq!(report.effects.len(), count);
            assert_eq!(report.releases.len(), count);
            assert_eq!(game.session.world().flag("liveRoarEmpty"), mode == 4);
            assert_eq!(game.session.world().var("liveRoarBody"), 0.);
            let restored = game.session.world().var("liveRoarEnd");
            assert!(report.releases.last().is_some_and(|(t, _)| *t > restored));
        }
    }
    check_resident_refusals(&mut game, &bar, key);
}

fn check_resident_refusals(game: &mut Practice, bar: &Bar, key: SkillKey) {
    let trigger = Trigger::Key(Key::Q);
    for (mode, dx, left) in [
        (1, 100, false),
        (3, 100, false),
        (0, 150, false),
        (0, 100, true),
    ] {
        game.target_type = mode;
        game.spacing = dx;
        game.enter(key, 0, false).unwrap();
        if left {
            game.session.input("left", true);
            game.session.input("left", false);
        }
        game.press(bar, 0, trigger).unwrap();
        game.lift(trigger);
        let report = game.session.report();
        assert!(report.begin.is_empty() && report.costs.is_empty() && report.effects.is_empty());
        game.consume(None, None);
        assert!(
            game.message.contains(if left { "朝右" } else { "100" }),
            "{}",
            game.message
        );
    }
}

#[test]
fn dragon_uses_the_existing_unit_from_the_bar_and_the_demo() {
    let root = resource_root();
    let key = SkillKey::new(12, 4, 129);
    let Some(skill) = six_profession_catalog().find(key) else {
        return;
    };
    let live = &skill.manifest["live"];
    if live["dragon"].is_null() || !have_test_packs(&root) {
        return;
    }
    let mut game = Practice::load(&root, key, 0).unwrap();
    let mut bar = Bar::preset(key.profession());
    let binding = Binding::default_for(skill);
    bar.bind(0, binding);
    assert_eq!(bar.slots[0], Some(binding));
    let trigger = Trigger::Key(Key::Q);
    for mode in [0, 2, 4] {
        game.target_type = mode;
        for guided in [true, false] {
            game.enter(key, 0, guided).unwrap();
            if !guided {
                game.press(&bar, 0, trigger).unwrap();
                game.lift(trigger);
            }
            for (at, state) in [(50., 4.), (200., 7.), (2200., 3.)] {
                if guided {
                    game.session.play_to(at);
                } else {
                    game.session.advance(at - game.session.world().time());
                }
                assert_eq!(game.session.world().var("liveDragonState"), state);
            }
            let report = game.session.report();
            assert!(matches!(report.begin.as_slice(), [(_, 129)]), "{report:?}");
            assert!(report.motions.is_empty() && report.effects.is_empty());
            assert!(report.objects.is_empty() && report.summons.is_empty());
            assert!(report.contacts.is_empty() && report.hits.is_empty());
            let w = game.session.world();
            assert_eq!(w.flag("liveDragonEmpty"), mode == 4);
            assert!(w.time() > w.var("liveDragonEnd"));
            assert_eq!(w.var("liveDragonDX"), -55.);
        }
    }
    check_resident_refusals(&mut game, &bar, key);

    // Use only the local resident and its authored layers. Losing a cel
    // (even the initially transparent one) must not leave a usable shortcut.
    let media = game.session.media();
    let lib = test_library(&root);
    let body = &live["dragon"]["body"];
    let stay = body[0]["motion"].as_str().unwrap();
    let breath = body[1]["motion"].as_str().unwrap();
    let layers = &media.scripts.motion(breath).unwrap().layers;
    let mut subset = ScriptSet::default();
    subset
        .skills
        .insert(key, media.scripts.skills[&key].clone());
    for name in [stay, breath]
        .into_iter()
        .chain(layers.iter().map(|l| l.clip.as_str()))
    {
        subset
            .motions
            .insert(name.into(), media.scripts.motion(name).unwrap().clone());
    }
    let drawable = |scripts| dragon_drawable(&Media::new(Arc::new(scripts)), &lib, live);
    assert!(drawable(subset.clone()));
    for name in subset.motions.keys() {
        let mut bad = subset.clone();
        bad.motions.get_mut(name).unwrap().frames[0].images[0].index = u32::MAX;
        assert!(!drawable(bad), "{name}");
    }
    subset.motions.get_mut(breath).unwrap().layers.pop();
    game.drawable_dragon.take();
    game.session = Session::new(
        Arc::new(Media::new(Arc::new(subset))),
        Scenario::new(key, 0).unwrap(),
    )
    .unwrap();
    assert!(!game.supports(binding));
    assert!(game.enter(key, 0, true).is_err());
    assert!(game.press(&bar, 0, trigger).is_err());
    assert!(game.session.events().is_empty());
}

#[test]
fn infighter_opening_buff_respects_free_practice_but_keeps_the_trial_preset() {
    let root = resource_root();
    if !have_test_packs(&root) {
        return;
    }
    let key = SkillKey::new(14, 5, 302);
    let mut g = Practice::load(&root, key, 0).unwrap();
    g.enter(key, 0, false).unwrap();
    assert!(g.session.world().has("bodySpiritBecomeOne"));
    g.prepared = false;
    g.restart(false).unwrap();
    assert!(!g.session.world().has("bodySpiritBecomeOne"));
    assert!(g.session.press_skill(key.profession().skill(299), 0));
    g.session.advance(400.);
    assert!(g.session.world().has("bodySpiritBecomeOne"));
    g.restart(false).unwrap();
    assert!(!g.session.world().has("bodySpiritBecomeOne"));
    g.enter(key, 0, true).unwrap();
    assert!(g.session.world().has("bodySpiritBecomeOne"));
    g.enter(BLOOD_SWORD_KEY, 0, false).unwrap();
    assert!(!g.session.world().has("bodySpiritBecomeOne"));
}

#[test]
fn setup_allows_threshold_and_brand_skills_without_changing_the_demo() {
    let root = resource_root();
    if !have_test_packs(&root) {
        return;
    }
    let key = BLOOD_SWORD_KEY.profession().skill(34);
    let mut g = Practice::load(&root, key, 0).unwrap();
    assert!(!g.session.press_skill(key, 0));
    g.start_hp = 1900;
    g.prepared = false;
    g.restart(false).unwrap();
    assert_eq!(g.session.world().actor().hp, 1900);
    assert!(!g.session.world().has("frenzy"));
    assert!(g.session.press_skill(key, 0));
    g.session.advance(1800.);
    assert!(g.session.world().actor().hp > 1900);
    g.prepared = true;
    g.start_brands = 2;
    g.enter("0:4:2".parse().unwrap(), 0, false).unwrap();
    assert_eq!(g.session.world().var("brands"), 2.);
    g.enter(BLOOD_SWORD_KEY, 0, true).unwrap();
    assert_eq!(g.session.world().actor().hp, 10000);
}

#[test]
fn a_custom_chain_advances_instead_of_restarting_on_every_press() {
    let root = resource_root();
    if !have_test_packs(&root) {
        return;
    }
    let mut g = Practice::load(&root, BLOOD_SWORD_KEY, 0).unwrap();
    let mut bar = Bar::preset(BLOOD_SWORD_KEY.profession());
    let chain = bar.profession.skill(452);
    bar.bind(
        0,
        shortcuts::Binding {
            key: chain,
            variant: 0,
        },
    );
    bar.chain = vec![77, 46];
    let trigger = Trigger::Key(Key::Q);
    for id in [77, 46] {
        g.press(&bar, 0, trigger).unwrap();
        assert_eq!(g.session.world().active().map(|t| t.skill()), Some(id));
        g.lift(trigger);
        for _ in 0..200 {
            if g.session.world().active().is_none() {
                break;
            }
            g.session.advance(19.5);
        }
        assert!(g.session.world().active().is_none());
    }
    assert!(g.session.world().cooldown(77) > 0.);
    g.restart(false).unwrap();
    g.press(&bar, 0, trigger).unwrap();
    assert_eq!(g.session.world().active().map(|t| t.skill()), Some(77));
}

#[test]
fn the_first_shortcut_does_not_change_the_manual_starting_state() {
    let root = resource_root();
    if !have_test_packs(&root) {
        return;
    }
    let mut g = Practice::load(&root, BLOOD_SWORD_KEY, 0).unwrap();
    let count = g.session.world().buffs().len();
    for (id, buff) in [(76, "frenzy"), (40, "derange")] {
        g.enter(BLOOD_SWORD_KEY.profession().skill(id), 0, false)
            .unwrap();
        assert_eq!(g.selected().skill, id);
        assert!(g.session.world().has(buff));
        assert_eq!(g.session.world().buffs().len(), count);
    }
    g.enter("1:2:190".parse().unwrap(), 0, false).unwrap();
    assert!(g.session.world().active().is_none());
    g.enter("0:4:47".parse().unwrap(), 0, false).unwrap();
    assert_eq!(g.session.world().var("brands"), 5.);
    assert!(g.session.world().has("wave"));
    g.enter("0:4:52".parse().unwrap(), 0, false).unwrap();
    assert!(g.session.world().has("wave"));
}

#[test]
fn practice_conditions_show_real_keys_not_the_legacy_single_skill_controls() {
    let root = resource_root();
    if !have_test_packs(&root) {
        return;
    }
    let mut g = Practice::load(&root, BLOOD_SWORD_KEY.profession().skill(190), 0).unwrap();
    let mut bar = Bar::preset(BLOOD_SWORD_KEY.profession());
    bar.bind(3, shortcuts::Binding::default_for(g.selected()));
    g.press(&bar, 3, Trigger::Key(Key::R)).unwrap();
    g.consume(None, None);
    assert_eq!(g.message, "先按 Z 模拟倒地");
    assert!(hud::note(g.selected(), 0, &bar, &g.keys).starts_with("Z 模拟倒地，按住 R"));
    assert!(g.session.input("linked", true));
    g.session.input("linked", false);
    g.session.advance(100.);
    g.press(&bar, 3, Trigger::Key(Key::R)).unwrap();
    assert_eq!(g.session.world().active().map(|t| t.skill()), Some(190));
}

#[test]
fn observed_trials_count_contacts_once_and_legacy_trials_still_count_writes() {
    let root = resource_root();
    if !have_test_packs(&root) {
        return;
    }
    let mut game = Practice::load(&root, BLOOD_SWORD_KEY, 0).unwrap();
    for key in [
        SkillKey::new(1, 1, 5),
        SkillKey::new(1, 1, 109),
        BLOOD_SWORD_KEY,
    ] {
        let binding = Binding { key, variant: 0 };
        if key != BLOOD_SWORD_KEY && !game.supports(binding) {
            continue; // Both catalog and local media can arrive in batches.
        }
        game.enter(key, 0, true).unwrap();
        game.session.play_to(game.session.scene().until);
        let events = game.session.events();
        let contacts: Vec<_> = events
            .iter()
            .filter(|e| matches!(e.kind, EventKind::Accept { .. }))
            .collect();
        let writes: Vec<_> = events
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Write { net, .. } => Some((e.time, *net)),
                _ => None,
            })
            .collect();
        eprintln!("{key} contacts={} writes={}", contacts.len(), writes.len());
        let (count, last, net) = if key == BLOOD_SWORD_KEY {
            assert!(
                writes.len() > contacts.len(),
                "periodic damage must remain visible"
            );
            (
                writes.len(),
                writes.last().unwrap().0,
                writes.iter().map(|(_, net)| *net).sum::<i64>(),
            )
        } else {
            assert!(!contacts.is_empty(), "{key}");
            assert!(writes.is_empty(), "unverified damage for {key}");
            (contacts.len(), contacts.last().unwrap().time, 0)
        };
        game.consume(None, None);
        game.consume(None, None);
        assert_eq!(game.hits as usize, count, "{key}");
        assert_eq!(game.last_hit, Some(last));
        assert_eq!(game.net, net);
        if key == BLOOD_SWORD_KEY {
            assert!(game.contact_summary().is_none());
        } else {
            assert_eq!(
                game.contact_summary(),
                Some(format!("{count} 次接触     伤害待核"))
            );
        }
        game.restart(false).unwrap();
        assert_eq!((game.hits, game.last_hit, game.net), (0, None, 0));
    }
}

#[test]
fn every_active_variant_routes_through_a_real_shortcut_in_a_shared_manual_room() {
    use crate::app::shortcuts::Binding;
    let root = resource_root();
    if !have_test_packs(&root) {
        return;
    }
    let mut g = Practice::load(&root, BLOOD_SWORD_KEY, 0).unwrap();
    let ctx = egui::Context::default();
    let mut legacy_count = 0;
    let mut attempted = 0;
    let mut rejected = std::collections::BTreeMap::<&str, usize>::new();
    let mut slots = [0; 14];
    for p in &six_profession_catalog().professions {
        let prof = dnf_core::ProfessionKey::new(p.job, p.branch);
        let mut bar = Bar::preset(prof);
        let primary = bar.primary().filter(|b| g.supports(*b));
        for s in p.skills.iter().filter(|s| s.kind == SkillKind::Active) {
            legacy_count += usize::from(s.is_legacy());
            let selected = Binding::default_for(s);
            if s.is_linked_active() {
                assert!(!bar.bind(0, selected));
                assert!(bar.index(s.key()).is_none());
                assert_ne!(primary, Some(selected));
                continue;
            }
            if !selected.playable() {
                assert!(!s.is_legacy());
                assert!(!bar.bind(0, selected));
                assert!(bar.index(s.key()).is_none());
                assert!(g.enter(s.key(), selected.variant, false).is_err());
                assert!(g.enter(s.key(), selected.variant, true).is_err());
                continue;
            }
            for v in 0..s.controls().tags.len() as u32 {
                let binding = Binding {
                    key: s.key(),
                    variant: v,
                };
                if !g.supports(binding) {
                    assert!(!s.is_legacy());
                    assert!(g.enter(s.key(), v, true).is_err());
                    continue;
                }
                let base = primary.unwrap_or(binding);
                g.enter(base.key, base.variant, false).unwrap();
                let i = attempted % KEYS.len();
                bar.bind(i, binding);
                assert_eq!(bar.slots[i], Some(binding));
                let button = KEYS[i];
                slots[i] += 1;
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        events: vec![key(button, true), key(button, false)],
                        ..Default::default()
                    },
                    |ui| {
                        ui.input(|i| g.keyboard(i, &bar)).unwrap();
                    },
                );
                output.textures_delta.clear();
                assert_eq!(g.selected().key(), s.key(), "{binding:?}");
                assert_eq!(g.variant(), v);
                assert!(!g.session.world().held("A"));
                assert!(
                    g.session.events().iter().any(|e| e.skill == s.key()
                        && matches!(&e.kind,EventKind::Input{key,down:true} if key=="A")),
                    "{binding:?}"
                );
                g.session.advance(400.);
                for e in g.session.events() {
                    match &e.kind {
                        EventKind::RejectCast { reason } => {
                            assert!(
                                !matches!(
                                    *reason,
                                    "unimplemented"
                                        | "unknown"
                                        | "missingMotion"
                                        | "missingTable"
                                        | "profession"
                                        | "emptyPlan"
                                ),
                                "{binding:?} {reason}"
                            );
                            *rejected.entry(reason).or_default() += 1;
                        }
                        EventKind::Missing { kind_name, name } if *kind_name == "motion" => {
                            panic!("{binding:?} {name}")
                        }
                        _ => {}
                    }
                }
                attempted += 1;
            }
        }
    }
    assert_eq!(legacy_count, 221);
    assert!(slots.iter().all(|&count| count > 0));
    eprintln!(
        "{legacy_count} original active skills / {attempted} total variants, restrictions {rejected:?}"
    );
}

#[test]
fn deterministic_ground_capture_uses_the_same_session_and_dust_as_live_input() {
    let root = resource_root();
    if !have_test_packs(&root) {
        return;
    }
    let mut g = Practice::load(&root, BLOOD_SWORD_KEY, 0).unwrap();
    g.ground_capture("rest", 5300.).unwrap();
    assert!(g.session.world().targets().is_empty());
    assert!(g.footsteps.0.is_empty());
    g.ground_capture("left,left", 410.).unwrap();
    assert_eq!(g.session.world().actor().gait, dnf_sim::world::Gait::Run);
    assert_eq!(g.session.world().actor().pose.dir, -1);
    assert_eq!(g.footsteps.0.len(), 1);
    g.ground_capture("right", 420.).unwrap();
    assert_eq!(g.session.world().actor().gait, dnf_sim::world::Gait::Walk);
    assert_eq!(g.footsteps.0[0].pose.dir, 1);
    g.ground_capture("down", 1900.).unwrap();
    assert_eq!(g.session.world().actor().pose.y, 368.);
    assert!(g.footsteps.0.is_empty());
}

#[test]
fn mouse_cast_is_held_on_press_and_released_even_outside_the_bar() {
    let root = resource_root();
    if !have_test_packs(&root) {
        return;
    }
    let lib = test_library(&root);
    let mut g = Practice::load(&root, BLOOD_SWORD_KEY, 0).unwrap();
    let ctx = egui::Context::default();
    let bar = Bar::preset(BLOOD_SWORD_KEY.profession());
    let mut icons = hud::Icons::default();
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1700., 956.));
    let mut frame = |g: &mut Practice, pos, pressed: Option<bool>| {
        let mut events = vec![egui::Event::PointerMoved(pos)];
        if let Some(pressed) = pressed {
            events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            });
        }
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(rect),
                events,
                ..Default::default()
            },
            |ui| {
                g.last_wall = Instant::now();
                g.tick(ui, true, true, &bar, &lib, None).unwrap();
                hud::Board::new(ui, rect, &lib, &mut icons).live(g, &bar, None);
            },
        );
        output.textures_delta.clear();
    };
    let point = egui::pos2(670., 901.);
    frame(&mut g, point, None);
    frame(&mut g, point, Some(true));
    assert_eq!(g.session.world().active().map(|a| a.skill()), Some(103));
    assert!(g.session.world().held("A"));
    frame(&mut g, egui::pos2(50., 350.), Some(false));
    assert!(!g.session.world().held("A"));
}

fn key(key: Key, pressed: bool) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: Some(key),
        pressed,
        repeat: false,
        modifiers: Default::default(),
    }
}

#[test]
fn chaser_shortcut_launches_after_x_and_f3_still_runs_punto_wave() {
    let root = resource_root();
    if !have_test_packs(&root) {
        return;
    }
    let k = SkillKey::new(3, 3, 320);
    let mut game = Practice::load(&root, BLOOD_SWORD_KEY, 0).unwrap();
    let b = Binding { key: k, variant: 0 };
    assert!(game.supports(b));
    let mut bar = Bar::preset(k.profession());
    assert!(bar.bind(0, b));
    game.enter(k, 0, false).unwrap();
    assert!(game.session.input("X", true));
    game.session.input("X", false);
    game.session.advance(198.);
    game.press(&bar, 0, Trigger::Key(Key::Q)).unwrap();
    game.lift(Trigger::Key(Key::Q));
    game.session.advance(700.);
    assert_eq!(game.session.report().contacts.len(), 2);
    game.restart(true).unwrap();
    game.session.replay();
    let r = game.session.report();
    assert_eq!(r.begin[0].1, 66);
    assert_eq!(r.contacts.len(), 21);
    game.restart(false).unwrap();
    assert!(!game.session.world().flag("spentResident"));
}

#[test]
fn linked_active_uses_the_owner_for_v_and_f3_but_rejects_a_stale_slot() {
    let root = resource_root();
    if !have_test_packs(&root) {
        return;
    }
    let mut game = Practice::load(&root, BLOOD_SWORD_KEY, 0).unwrap();
    let ctx = egui::Context::default();
    for s in six_profession_catalog()
        .skills()
        .filter(|s| s.is_linked_active())
    {
        let linked = Binding::default_for(s);
        let owner = shortcuts::demo_source(s, 0).unwrap();
        if !game.supports(linked) {
            assert!(game.enter(s.key(), 0, true).is_err());
            continue;
        }
        let mut bar = Bar::preset(s.key().profession());
        game.enter(s.key(), 0, false).unwrap();
        assert!(game.session.world().active().is_none());
        assert!(!game.session.select(s.key(), 0));
        assert!(!game.session.press_skill(s.key(), 0));
        bar.slots[0] = Some(linked);
        assert!(game.press(&bar, 0, Trigger::Key(Key::Q)).is_err());
        assert!(game.session.world().active().is_none());
        for button in [Key::V, Key::F3] {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    events: vec![key(button, true), key(button, false)],
                    ..Default::default()
                },
                |ui| ui.input(|i| game.keyboard(i, &bar)).unwrap(),
            );
            out.textures_delta.clear();
            assert_eq!(game.guided, button == Key::F3);
            assert_eq!(game.selected().key(), s.key());
            if game.guided {
                game.session.play_to(game.session.scene().until);
            }
            assert!(
                game.session
                    .events()
                    .iter()
                    .any(|e| e.skill == owner.key() && matches!(e.kind, EventKind::Begin { .. })),
                "{} via {}",
                s.key(),
                owner.key()
            );
            assert!(
                !game
                    .session
                    .events()
                    .iter()
                    .any(|e| e.skill == s.key() && matches!(e.kind, EventKind::Begin { .. }))
            );
        }
        bar.clear(0);
        assert!(bar.bind(0, Binding::default_for(owner)));
        game.press(&bar, 0, Trigger::Key(Key::Q)).unwrap();
        game.lift(Trigger::Key(Key::Q));
        assert!(!game.guided);
        assert_eq!(game.selected().key(), owner.key());
        eprintln!("linked demo {} via {}", s.key(), owner.key());
    }
}

#[test]
fn passive_practice_uses_v_and_the_bar_remains_live() {
    let root = resource_root();
    if !have_test_packs(&root) {
        return;
    }
    let key_id = BLOOD_SWORD_KEY.profession().skill(174);
    let mut g = Practice::load(&root, key_id, 0).unwrap();
    let bar = Bar::preset(key_id.profession());
    let ctx = egui::Context::default();
    let use_key = |g: &mut Practice, k| {
        let mut out = ctx.run_ui(
            egui::RawInput {
                events: vec![key(k, true), key(k, false)],
                ..Default::default()
            },
            |ui| {
                ui.input(|i| g.keyboard(i, &bar)).unwrap();
            },
        );
        out.textures_delta.clear();
    };
    assert!(hud::note(g.selected(), 0, &bar, &g.keys).contains("V 上挑"));
    use_key(&mut g, Key::V);
    assert_eq!(g.session.world().active().map(|t| t.skill()), Some(46));
    g.session.advance(900.);
    use_key(&mut g, Key::A);
    assert_eq!(g.session.world().active().map(|t| t.skill()), Some(103));
    assert!(!g.session.world().held("A"));
}

#[test]
fn hellbenter_y_can_interrupt_basic_and_still_replay_after_a_reset() {
    let root = resource_root();
    if !have_test_packs(&root) {
        return;
    }
    let skill = SkillKey::new(0, 3, 85);
    let mut game = Practice::load(&root, BLOOD_SWORD_KEY, 0).unwrap();
    let mut bar = Bar::preset(skill.profession());
    bar.bind(
        5,
        Binding {
            key: skill,
            variant: 0,
        },
    );
    let ctx = egui::Context::default();
    let tap = |game: &mut Practice, k| {
        let mut out = ctx.run_ui(
            egui::RawInput {
                events: vec![key(k, true), key(k, false)],
                ..Default::default()
            },
            |ui| ui.input(|i| game.keyboard(i, &bar)).unwrap(),
        );
        out.textures_delta.clear();
    };
    tap(&mut game, Key::Y);
    game.session.advance(900.);
    assert!(game.session.world().has("hellbenter"));
    tap(&mut game, Key::X);
    game.session.advance(80.);
    assert_eq!(game.session.world().active().unwrap().stage.name, "basic");
    tap(&mut game, Key::Y);
    assert!(game.session.world().active().unwrap().request().finish);
    game.session.advance(1500.);
    assert!(
        game.session
            .world()
            .objects()
            .iter()
            .any(|o| o.track.object == Some(20052))
    );
    tap(&mut game, Key::F4);
    assert!(game.paused && !game.session.world().objects().is_empty());
    tap(&mut game, Key::F5);
    assert!(!game.paused && !game.guided);
    let w = game.session.world();
    assert!(w.objects().is_empty() && w.effects().is_empty());
    assert!(!w.has("hellbenter") && !w.flag("bloodSwordArmed"));
    tap(&mut game, Key::F3);
    assert!(game.guided);
    game.session.play_to(game.session.scene().until);
    let report = game.session.report();
    assert_eq!(report.begin.len(), 2);
    assert_eq!(report.hits.iter().filter(|h| h.2 == "finish").count(), 27);
    assert!(report.missing.is_empty() && report.refused.is_empty());
}

#[test]
fn the_live_keyboard_routes_q_and_r_keeps_cooldowns_and_releases_on_menu_open() {
    let root = resource_root();
    if !have_test_packs(&root) {
        return;
    }
    let lib = test_library(&root);
    let mut g = Practice::load(&root, BLOOD_SWORD_KEY, 0).unwrap();
    let bar = Bar::preset(BLOOD_SWORD_KEY.profession());
    let ctx = egui::Context::default();
    let frame = |g: &mut Practice, events, enabled| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                g.last_wall = Instant::now();
                g.tick(ui, enabled, false, &bar, &lib, None).unwrap();
            },
        );
        output.textures_delta.clear();
    };
    frame(&mut g, vec![key(Key::Q, true)], true);
    assert_eq!(g.session.world().active().map(|t| t.skill()), Some(46));
    assert!(g.session.world().held("A"));
    frame(&mut g, vec![], false);
    assert!(!g.session.world().held("A"));
    frame(&mut g, vec![key(Key::Q, false)], false);
    g.session.advance(800.);
    frame(&mut g, vec![key(Key::A, true), key(Key::A, false)], true);
    assert_eq!(g.session.world().active().map(|t| t.skill()), Some(103));
    g.session.advance(1300.);
    frame(&mut g, vec![key(Key::R, true)], true);
    assert_eq!(g.session.world().active().map(|t| t.skill()), Some(23));
    assert!(g.session.world().cooldown(103) > 0.);
    let pause = || vec![key(Key::F4, true), key(Key::F4, false)];
    frame(&mut g, pause(), true);
    assert!(g.paused && !g.session.world().held("A"));
    let time = g.session.world().time();
    frame(
        &mut g,
        vec![
            key(Key::R, false),
            key(Key::Space, true),
            key(Key::Space, false),
        ],
        true,
    );
    assert!(g.paused);
    assert_eq!(g.session.world().time(), time);
    frame(&mut g, pause(), true);
    assert!(!g.paused);
    assert!(g.session.world().cooldown(103) > 0.);
    frame(&mut g, vec![key(Key::F5, true)], true);
    assert_eq!(g.session.world().cooldown(103), 0.);
    assert!(!g.session.world().held("A"));
    frame(
        &mut g,
        vec![
            key(Key::ArrowLeft, true),
            key(Key::ArrowLeft, false),
            key(Key::ArrowLeft, true),
        ],
        true,
    );
    assert_eq!(g.session.world().actor().gait, dnf_sim::world::Gait::Run);
}
