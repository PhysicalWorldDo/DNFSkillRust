//! Equipment weapon visibility on body images. The 115us swordman and fighter
//! *weaponanimationdata.cos tables use the zero-based ANI frame, not the IMG
//! cel shared by the body and costume. Only `type weapon` / `code` applies.
//! `file` and equipment-specific `custom` rows have different semantics.
//!
//! Normalized from equipment/character/{job}/{job}weaponanimationdata.cos:
//! swordman SHA-256 5a44c506ea679ed53a2a92b9aa8dbf069482792c463aa0be24e68e0f880486a2
//! fighter  SHA-256 c04ffa99f7c3b5be921ee2899c843350969b56d6ebaef57beec4acd61be7ce4a
use dnf_script::{FrameScript, Value};

pub(crate) const WEAPON_LAYER: i32 = 12;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum WeaponDraw {
    Full,
    Hidden,
    AboveFeet,
}

pub(crate) fn weapon_draw(job: u32, motion: &str, frame: &FrameScript) -> WeaponDraw {
    if matches!(job, 0 | 1) {
        let file = motion.rsplit(['/', '\\']).next().unwrap_or_default();
        if hidden(job, &file.to_ascii_lowercase(), frame.index) {
            return WeaponDraw::Hidden;
        }
    }
    // The ANI importer expands ClipWeapon up to (excluding) ReleaseClipWeapon.
    // Reading the current frame also handles interruption and seeking.
    if frame
        .events
        .iter()
        .any(|e| e.tag == "clip-weapon" && e.args.first().and_then(Value::as_f64) == Some(1.))
    {
        WeaponDraw::AboveFeet
    } else {
        WeaponDraw::Full
    }
}

// A lone -1 means the entire motion. Every explicit set in these two tables
// is contiguous. The trailing -1 on rampantmadnessattackc is not a wildcard.
fn hidden(job: u32, file: &str, frame: u32) -> bool {
    match (job, file) {
        (0, "bloodyraveslash.ani") => (1..=5).contains(&frame),
        (0, "bloodrivencast.ani") => (11..=16).contains(&frame),
        (0, "asura_3rd_asura.ani") => (11..=79).contains(&frame),
        (0, "ghostsidewind.ani") => (3..=7).contains(&frame),
        (0, "brutalcrusher_body.ani") => (4..=20).contains(&frame),
        (0, "darkflameslash_atk3_body.ani" | "new_darkflameslash_atk3_body.ani") => {
            (4..=9).contains(&frame)
        }
        (0, "sworddancebs04body_body.ani") => (5..=25).contains(&frame),
        (0, "terriblekillingstartbs_body.ani") => (6..=11).contains(&frame),
        (0, "spiritmovesworddancebs.ani") => frame <= 16,
        (0, "fatalbloodvpbodystart_body.ani") => frame <= 3,
        (0, "fatalbloodvpbodyhit_body.ani" | "fatalbloodvpbodymiss_body.ani") => frame <= 7,
        (0, "rampantmadnessattackc_body.ani") => frame <= 9,
        (
            0,
            "bloodrivenchange.ani"
            | "bloodrivencharge.ani"
            | "bloodrivenjump.ani"
            | "bloodsnatchcast_body.ani"
            | "bloodsnatchcatch_00.ani"
            | "bloodsnatchcatch_01.ani"
            | "bloodsnatchcatch_body.ani"
            | "bloodsnatchdash_00.ani"
            | "bloodsnatchdash_01.ani"
            | "bloodsnatchdash_body.ani"
            | "bloodsnatchdashcatch_00.ani"
            | "bloodsnatchdashcatch_01.ani"
            | "bloodsnatchdashcatch_body.ani"
            | "bloodsnatchfinish_00.ani"
            | "bloodsnatchfinish_01.ani"
            | "bloodsnatchfinish_body.ani"
            | "bloodsnatchspin_00.ani"
            | "bloodsnatchspin_01.ani"
            | "bloodsnatchspin_body.ani"
            | "bloodswordcharge.ani"
            | "bloodswordexplosion.ani"
            | "bloodswordmake.ani"
            | "certainexterminationbody_body.ani"
            | "certainexterminationpartybody_body.ani"
            | "chargecrashexvpbody_body.ani"
            | "darkflameslash_finish_body.ani"
            | "extreambloodattack1_body.ani"
            | "extreambloodattack2_body.ani"
            | "extreambloodattack3_body.ani"
            | "extreambloodattack4_body.ani"
            | "extreambloodattack5_body.ani"
            | "extreambloodattack6_body.ani"
            | "extreambloodend_body.ani"
            | "extreambloodfinal_body.ani"
            | "extreambloodready_body.ani"
            | "fatalblood1hit_body.ani"
            | "fatalblood1hitvp_body.ani"
            | "fatalblood2hit_body.ani"
            | "fatalblood3hit_body.ani"
            | "fatalblood3hitfail_body.ani"
            | "fatalblood3hitvp_body.ani"
            | "flashcutatk_body.ani"
            | "flashcutend_body.ani"
            | "flashcutready_body.ani"
            | "flashcutvp2airend_body.ani"
            | "flashcutvp2airready_body.ani"
            | "ghost.ani"
            | "ghost_dodge.ani"
            | "ghostgatebody_body.ani"
            | "ghostgatepartyscreen_body.ani"
            | "gluttonycrevassebladeslash1_05.ani"
            | "gluttonycrevassebladeslash2_10.ani"
            | "hellbenterfinish.ani"
            | "hundredswordmoveready1.ani"
            | "hundredswordmoveready2.ani"
            | "hundredswordmoveready3.ani"
            | "hundredswordmoveready4.ani"
            | "hundredswordmoveready5.ani"
            | "hundredswordmoveslash1.ani"
            | "hundredswordmoveslash2.ani"
            | "hundredswordmoveslash3.ani"
            | "hundredswordmoveslash4.ani"
            | "hundredswordmoveslash5.ani"
            | "infinitykillingattack_body.ani"
            | "infinitykillingattackpartyview_body.ani"
            | "infinitykillingendbs_body.ani"
            | "infinitykillingstart_body.ani"
            | "infinitykillingstartpartyview_body.ani"
            | "outragebreakready.ani"
            | "outragebreakslash.ani"
            | "rampantmadnessattackb_body.ani"
            | "spiritmoveunlimitedspeedslashafterimage.ani"
            | "swordofmindmiragebody.ani"
            | "ultimatespeedslashb_13.ani"
            | "ultimatespeedslashbsm_06.ani"
            | "ultimatespeedslashfinish_13.ani",
        ) => true,
        (1, "grappler_3rd_body.ani") => (10..=43).contains(&frame),
        (
            1,
            "event_dance1.ani"
            | "event_dance2.ani"
            | "event_dance3.ani"
            | "finaleofthequeenphase1front_neograppler_party.ani"
            | "ghost.ani"
            | "ghost_dodge.ani"
            | "simple_move.ani"
            | "simple_rest.ani"
            | "spiralnencast.ani"
            | "spiralnenend.ani",
        ) => true,
        _ => false,
    }
}
