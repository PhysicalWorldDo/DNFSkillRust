//! Explicit 7142 training targets. Ordinary bags and other professions
//! keep their existing hull, reaction policy and damage settings.
use super::Target;
use crate::damage::TrialStats;

#[derive(Clone, Copy, Debug)]
pub(super) enum Training {
    Skasa { calibrated: bool },
    Doll(super::doll::Doll),
    KingNugol { age: f64 },
}

impl Target {
    /// 109015602 Skasa_Training.mob → Stay_Training.act → Stay.ani.
    /// The ten frames share SUPERARMOR and the same local damage box.
    pub fn set_skasa_training(&mut self, calibrated: bool) {
        self.training = Some(Training::Skasa { calibrated });
        self.pose.dir = -1;
        self.previous.dir = -1;
        self.fixed = true;
        self.control_immune = true;
        // Target hulls are already world-facing. Mirror X once for
        // [fix direction] [left], independently of the caster.
        self.hull = [119. - 618., -17., -50., 618., 55., 463.];
    }

    pub fn is_skasa_training(&self) -> bool {
        matches!(self.training, Some(Training::Skasa { .. }))
    }

    /// KingNugol_Doll has both FORT ARMOR and FIXTURE. The union is
    /// for display and coarse bounds only. The three hurt boxes come
    /// from the frame selected by training_motion.
    pub fn set_king_nugol(&mut self) {
        self.training = Some(Training::KingNugol { age: 0. });
        self.fixed = true;
        self.hull = [
            if self.pose.dir < 0 { -32. } else { -90. },
            -20.,
            1.,
            122.,
            36.,
            212.,
        ];
    }

    pub fn is_king_nugol(&self) -> bool {
        matches!(self.training, Some(Training::KingNugol { .. }))
    }

    pub fn training_motion(&self) -> Option<(&'static str, i32)> {
        if let Some(Training::KingNugol { age }) = self.training {
            return Some((
                "monster/poongjintrainingroom/kingnugol/animation/stay.ani",
                (age / 80.) as i32 % 10,
            ));
        }
        self.doll_motion()
    }

    /// WORM124x01: a fixed worm can be held, but neither displaced nor
    /// thrown. Do not make other stationary bodies eligible for a grab.
    pub fn can_hold_in_place(&self) -> bool {
        self.is_king_nugol()
            && self.hp > 0
            && !self.control_immune
            && !matches!(self.mode.as_str(), "immune" | "ungrabbable")
    }

    pub(in crate::world) fn begin_hold(&mut self) {
        if let Some(Training::KingNugol { age }) = &mut self.training {
            // Stay restarts on IMG 9 at the lift. The separate floating
            // notification outlives the hold and cannot extend it.
            *age = 0.;
        }
        self.state = "held";
        self.velocity = [0.; 3];
    }

    pub(super) fn advance_fixture(&mut self, dt: f64) {
        if let Some(Training::KingNugol { age }) = &mut self.training
            && self.state != "held"
            && !self.statuses.contains_key("freeze")
        {
            *age = (*age + dt) % 800.;
        }
    }

    pub(in crate::world) fn calibrate_damage(&self, stats: &mut TrialStats) {
        if !matches!(self.training, Some(Training::Skasa { calibrated: true })) {
            return;
        }
        // 56.8.12.0, 14:5, Lv115. ice_fit.py: 36 distinct observations
        // in ICE125/130/137/141, held out ICE139 and ICE141 x01/x02/x04.
        // The intervals per unit of resolved percentage are
        // [0.00206497597, 0.00206505292) and [0.00048100555, 0.00048103983).
        // Their midpoints are effective actor/target products. The trial
        // does not expose separate physical attack and defence values.
        const PRIMARY: f32 = 0.002_065_014_4;
        const EXTRA: f32 = 0.000_481_022_7;
        // Retain changes in Holy Fist Training: the reference attack is
        // the neutral profile with its recorded rank-10 +25% modifier.
        let reference = TrialStats::default().base * 1.25 / 100.;
        stats.reduction = 0.;
        stats.variation = 0.;
        stats.crit_multiplier = 1.;
        stats.target_factor = PRIMARY / reference;
        stats.secondary = EXTRA / PRIMARY;
        stats.final_factor = 1.;
    }
}
