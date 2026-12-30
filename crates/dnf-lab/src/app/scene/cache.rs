//! Only immutable script data is cached here. Local motion instances such as
//! footstep dust keep their own clocks because they can disappear mid-scene.
use super::*;
use std::collections::{HashMap, VecDeque};
use std::sync::Weak;

#[derive(Default)]
pub(in crate::app) struct SceneCache {
    pub(super) animations: Animations,
    pub(super) gauge: infighter::gauge::Cache,
    pub(super) spirit: infighter::spirit::Cache,
    resources: Weak<ResourceLibrary>,
}

impl SceneCache {
    pub(super) fn bind(&mut self, scripts: &Arc<ScriptSet>, resources: &Arc<ResourceLibrary>) {
        self.animations.bind(scripts);
        if self.resources.as_ptr() != Arc::as_ptr(resources) {
            self.resources = Arc::downgrade(resources);
            self.gauge = Default::default();
            self.spirit = Default::default();
        }
    }
}

#[derive(Default)]
pub(super) struct Animations {
    scripts: Weak<ScriptSet>,
    clocks: HashMap<(usize, u64), Option<Arc<Clip>>>,
    inserted: VecDeque<(usize, u64)>,
    order: HashMap<usize, Arc<[usize]>>,
}

impl Animations {
    // ScriptSet holds motions in an immutable map or a OnceLock<Box<_>>.
    // The weak owner prevents address reuse across script replacements.
    pub(super) fn bind(&mut self, scripts: &Arc<ScriptSet>) {
        if self.scripts.as_ptr() != Arc::as_ptr(scripts) {
            *self = Self {
                scripts: Arc::downgrade(scripts),
                ..Default::default()
            };
        }
    }

    pub(super) fn clock(&mut self, motion: &MotionScript, rate: f64) -> Option<Arc<Clip>> {
        let key = (std::ptr::from_ref(motion).addr(), rate.to_bits());
        if let Some(clock) = self.clocks.get(&key) {
            return clock.clone();
        }
        let clock = convert_clip(motion, rate).map(Arc::new);
        // Rate modifiers are continuous. Cap the number of combinations
        // without pausing a large effect to evict an entire generation.
        if self.inserted.len() >= 2048
            && let Some(oldest) = self.inserted.pop_front()
        {
            self.clocks.remove(&oldest);
        }
        self.inserted.push_back(key);
        self.clocks.insert(key, clock.clone());
        clock
    }

    pub(super) fn layer_order(&mut self, motion: &MotionScript) -> Arc<[usize]> {
        let key = std::ptr::from_ref(motion).addr();
        self.order
            .entry(key)
            .or_insert_with(|| {
                let mut order = motion
                    .layers
                    .iter()
                    .enumerate()
                    .filter(|(_, layer)| {
                        layer.start_frame >= 0 && !layer.kind.contains("create-draw-only")
                    })
                    .map(|(index, _)| index)
                    .collect::<Vec<_>>();
                order.sort_by_key(|&index| {
                    let layer = &motion.layers[index];
                    (layer.layer_id.unwrap_or(0), layer.order)
                });
                order.into()
            })
            .clone()
    }
}
