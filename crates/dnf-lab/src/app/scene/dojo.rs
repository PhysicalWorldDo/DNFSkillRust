use super::*;

const ID: &str = "cn.poongjin.training.11100";

pub(in crate::app) struct Decorations {
    pub(in crate::app) default: Vec<RoomNpc>,
    infighter: Vec<RoomNpc>,
}

impl Decorations {
    pub(in crate::app) fn load(
        layout: &RoomScript,
        base: &ScriptSet,
        extension: &ScriptSet,
    ) -> Result<Self> {
        let trial = extension
            .room(ID)
            .with_context(|| format!("找不到房间脚本 {ID}"))?;
        Ok(Self {
            default: placements(layout, layout, base)?,
            infighter: placements(layout, trial, extension)?,
        })
    }

    // Resolve every draw. The player may switch jobs without reloading the map.
    pub(super) fn for_skill(&self, key: SkillKey) -> &[RoomNpc] {
        match (key.job, key.branch) {
            (14, 5) => &self.infighter,
            _ => &self.default,
        }
    }
}

fn placements(layout: &RoomScript, room: &RoomScript, scripts: &ScriptSet) -> Result<Vec<RoomNpc>> {
    room.animations
        .iter()
        .map(|animation| {
            let motion = scripts
                .motion(&animation.motion)
                .cloned()
                .with_context(|| format!("找不到房间动画 {}", animation.motion))?;
            let [world_x, world_y, z] = animation.position;
            Ok(RoomNpc {
                clock: FrameClock::new(&motion, &[]),
                motion,
                anchor: entity_anchor(layout, world_x, world_y, z),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trial_room_uses_the_7142_placements_and_doll_in_its_own_namespace() {
        let base = ScriptSet::embedded_scene().unwrap();
        let media = dnf_runtime::Media::embedded().unwrap();
        assert!(base.room(ID).is_none());
        let default = base.room(DEFAULT_ROOM).unwrap();
        assert_eq!(default.animations.len(), 4);
        let scripts = &media.scripts;
        let room = scripts.room(ID).unwrap();
        assert_eq!(room.source_size, default.source_size);
        assert_eq!(room.tile_width, default.tile_width);
        assert_eq!(room.tile_image, default.tile_image);
        assert_eq!(room.animations.len(), 18);
        for slot in &room.animations {
            let motion = scripts.motion(&slot.motion).unwrap();
            assert!(!motion.frames.is_empty());
            if slot.position == [1167., 60., 0.] {
                assert_eq!(motion.frames.len(), 8);
                assert!(motion.frames.iter().all(|f| f.images.iter().any(|i| {
                    i.path
                        .eq_ignore_ascii_case("cn/monster/dollmaster/masterdogri.img")
                })));
            }
        }
        for position in [[53., 273., 0.], [1167., 60., 0.], [1515., 174., 0.]] {
            assert!(room.animations.iter().any(|npc| npc.position == position));
        }
        let mut layout = default.clone();
        layout.view_scale = 2.4;
        let rooms = Decorations::load(&layout, &base, scripts).unwrap();
        for (job, branch, count) in [(14, 1, 4), (14, 5, 18), (0, 5, 4), (14, 5, 18)] {
            let active = rooms.for_skill(SkillKey::new(job, branch, 309));
            assert_eq!(active.len(), count);
            assert_eq!(active[3].anchor, entity_anchor(&layout, 1167., 60., 0.));
            assert_eq!(active[3].motion.id.starts_with("cn/"), count == 18);
        }
    }
}
