//! Speculative work never drives the live world or mixer. One worker shares
//! the normal image cache and a small bank of prepared sounds with practice.
use super::*;
use dnf_assets::npk::normalize_entry_name;
use dnf_audio::PreparedCue;
use dnf_sim::world::Gait;
use std::{
    collections::{HashMap, HashSet},
    sync::{
        Mutex, Weak,
        mpsc::{self, SyncSender},
    },
    thread,
};

const IMAGE_COUNT: usize = 384;
const IMAGE_BYTES: usize = 192 * 1024 * 1024;
const AUDIO_BYTES: usize = 24 * 1024 * 1024;
const AUDIO_COUNT: usize = 96;

type Sounds = Mutex<SoundBank>;

#[derive(Default)]
struct SoundBank {
    entries: HashMap<String, (Option<PreparedCue>, u64)>,
    clock: u64,
    bytes: usize,
}

impl SoundBank {
    // Only a live request refreshes recency. A cached None keeps invalid or
    // long cues on the streaming path without resubmitting each contact.
    fn get(&mut self, file: &str) -> Option<Option<PreparedCue>> {
        let (pcm, used) = self.entries.get_mut(file)?;
        self.clock += 1;
        *used = self.clock;
        Some(pcm.clone())
    }

    fn insert(&mut self, file: String, pcm: Option<PreparedCue>, budget: usize) {
        if self.entries.contains_key(&file) {
            return;
        }
        let pcm = pcm.filter(|cue| cue.storage_bytes() <= budget);
        let size = pcm.as_ref().map_or(0, PreparedCue::storage_bytes);
        // Reclaim old slots on the worker. Existing players hold independent
        // handles, so eviction cannot stop a cue in the middle of a cast.
        while self.entries.len() >= AUDIO_COUNT || self.bytes > budget - size {
            let oldest = self
                .entries
                .iter()
                .min_by_key(|(_, (_, used))| *used)
                .unwrap()
                .0
                .clone();
            let (old, _) = self.entries.remove(&oldest).unwrap();
            self.bytes -= old.as_ref().map_or(0, PreparedCue::storage_bytes);
        }
        self.clock += 1;
        self.bytes += size;
        self.entries.insert(file, (pcm, self.clock));
    }
}

pub(super) struct Worker {
    tx: SyncSender<Job>,
    generation: Arc<()>,
    sounds: Option<Arc<Sounds>>,
    previous: Option<(Bar, String)>,
}

struct Layout {
    media: Arc<Media>,
    current: Binding,
    weapon: String,
    bar: Bar,
}

enum Task {
    Layout(Box<Layout>),
    Sound(String),
}

struct Job {
    generation: Weak<()>,
    resources: Weak<ResourceLibrary>,
    sounds: Option<Weak<Sounds>>,
    task: Task,
}

impl Worker {
    pub(super) fn start(audio: bool) -> Option<Self> {
        let (tx, rx) = mpsc::sync_channel::<Job>(8);
        thread::Builder::new()
            .name("practice-prewarm".into())
            .spawn(move || {
                for job in rx {
                    if let Some(resources) = job.resources.upgrade()
                        && job.live()
                    {
                        match &job.task {
                            Task::Layout(layout) => job.layout(&resources, layout),
                            Task::Sound(file) => job.decode(&resources, file),
                        }
                    }
                }
            })
            .ok()?;
        Some(Self {
            tx,
            generation: Arc::new(()),
            sounds: audio.then(Arc::default),
            previous: None,
        })
    }

    pub(super) fn reset(&mut self) {
        // Drop the only strong token, cancelling both queued and running
        // tasks. An old decode can only write to its old sound bank.
        self.generation = Arc::new(());
        self.previous = None;
        if self.sounds.is_some() {
            self.sounds = Some(Arc::default());
        }
    }

    fn submit(&self, resources: &Arc<ResourceLibrary>, task: Task) -> bool {
        self.tx
            .try_send(Job {
                generation: Arc::downgrade(&self.generation),
                resources: Arc::downgrade(resources),
                sounds: self.sounds.as_ref().map(Arc::downgrade),
                task,
            })
            .is_ok()
    }

    pub(super) fn update(
        &mut self,
        session: &Session,
        resources: &Arc<ResourceLibrary>,
        bar: &Bar,
    ) {
        let world = session.world();
        let weapon = &world.actor().weapon;
        if let Some((last, equipped)) = &self.previous {
            if last == bar && equipped == weapon {
                return;
            }
            if last.profession != bar.profession {
                self.reset();
            } else {
                self.generation = Arc::new(());
                self.previous = None;
            }
        }
        // The live selection changes on every keypress. Use it to prioritize
        // a changed loadout without restarting the worker during a combo.
        let request = world.selection();
        let layout = Layout {
            media: session.media().clone(),
            current: Binding {
                key: request.key,
                variant: request.variant,
            },
            weapon: weapon.clone(),
            bar: bar.clone(),
        };
        if self.submit(resources, Task::Layout(Box::new(layout))) {
            self.previous = Some((bar.clone(), weapon.clone()));
        }
    }

    pub(super) fn cue(&self, file: &str, resources: &Arc<ResourceLibrary>) -> Option<PreparedCue> {
        if let Some(pcm) = self.sounds.as_ref()?.try_lock().ok()?.get(file) {
            return pcm;
        }
        self.submit(resources, Task::Sound(file.to_owned()));
        None
    }
}

struct Budget {
    seen: HashSet<(String, u32, u32)>,
    bytes: usize,
    count_limit: usize,
    byte_limit: usize,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            seen: HashSet::new(),
            bytes: 0,
            count_limit: IMAGE_COUNT,
            byte_limit: IMAGE_BYTES,
        }
    }
}

impl Budget {
    // Unused room rolls forward to the remaining bindings. Apply the limits
    // inside the layer loop, since one costume can contain over twenty IMG files.
    fn share(&mut self, remaining: usize) {
        let count = self.seen.len();
        self.count_limit = count + (IMAGE_COUNT - count) / remaining;
        self.byte_limit = self.bytes + (IMAGE_BYTES - self.bytes) / remaining;
    }

    fn full(&self) -> bool {
        self.bytes >= self.byte_limit || self.seen.len() >= self.count_limit
    }

    fn claim(&mut self, image: &str, index: u32, palette: u32) -> bool {
        !self.full()
            && self
                .seen
                .insert((image.to_ascii_lowercase(), index, palette))
    }
}

impl Job {
    fn live(&self) -> bool {
        self.generation.strong_count() != 0
    }

    fn decode(&self, resources: &ResourceLibrary, file: &str) {
        let Some(bank) = self.sounds.as_ref().and_then(Weak::upgrade) else {
            return;
        };
        if bank.lock().unwrap().entries.contains_key(file) {
            return;
        }
        let pcm = resources
            .find_audio(file)
            .and_then(|(bytes, _)| PreparedCue::decode(bytes));
        if self.live() {
            bank.lock()
                .unwrap()
                .insert(file.to_owned(), pcm, AUDIO_BYTES);
        }
    }

    fn layout(&self, resources: &ResourceLibrary, layout: &Layout) {
        let media = &layout.media;
        let key = layout.current.key;
        let costume = scene::actor::costume(&media.scripts, key, &layout.weapon);
        let mut images = Images {
            job: self,
            resources,
            costume,
            pattern: costume.map(|c| normalize_entry_name(&c.body_pattern)),
            budget: Budget::default(),
            outfits: Vec::new(),
        };
        // Interleave the movement loops to cover the first step in both
        // directions even on large costumes. Reserve space for hotkeys.
        let ground = [Gait::Walk, Gait::Run, Gait::Idle]
            .map(|gait| scene::actor::ground(media, key, gait, false, false));
        images.budget.share(2);
        for i in 0..8 {
            for motion in ground.iter().flatten() {
                if !self.live() {
                    return;
                }
                if !images.budget.full() {
                    images.frame(motion, i);
                    images.flush_outfits();
                }
            }
        }
        images.budget.share(4);
        for action in ["attack1", "jump", "dashAttack"] {
            if !self.live() {
                return;
            }
            if let Some(motion) = media.resolve(key, action) {
                images.frame(motion, 0);
                images.flush_outfits();
            }
        }
        let mut sampled = BTreeSet::new();
        let bindings: Vec<_> = std::iter::once(layout.current)
            .chain(layout.bar.slots.iter().flatten().copied())
            .filter(|b| sampled.insert((b.key, b.variant)))
            .collect();
        for (i, binding) in bindings.iter().enumerate() {
            if !self.live() {
                return;
            }
            let Ok(scenario) = Scenario::new(binding.key, binding.variant) else {
                continue;
            };
            let Ok(mut demo) = Session::new(media.clone(), scenario) else {
                continue;
            };
            // Reuse the real cast rules to resolve variant-specific tracks
            // and sound groups. The demo's RNG, inputs and event log are private.
            images.budget.share(bindings.len() - i);
            for ms in [0.0_f64, 80., 200., 400., 640., 960.] {
                if !self.live() {
                    return;
                }
                demo.play_to(ms.min(demo.scene().until));
                if !images.budget.full() {
                    scene::visit_track_frames(&demo, |motion, index| images.frame(motion, index));
                }
                if ms >= demo.scene().until || (images.budget.full() && self.sounds.is_none()) {
                    break;
                }
            }
            images.flush_outfits();
            if self.sounds.is_some() {
                for event in demo.events() {
                    if !self.live() {
                        return;
                    }
                    if let EventKind::Voice { file, .. } = &event.kind {
                        self.decode(resources, file);
                    }
                }
            }
        }
    }
}

struct Images<'a> {
    job: &'a Job,
    resources: &'a ResourceLibrary,
    costume: Option<&'a CharacterScript>,
    pattern: Option<String>,
    budget: Budget,
    outfits: Vec<u32>,
}

impl Images<'_> {
    fn frame(&mut self, motion: &MotionScript, index: usize) {
        let Some(frame) = motion.frames.get(index) else {
            return;
        };
        for image in &frame.images {
            if self.pattern.as_deref() == Some(&normalize_entry_name(&image.path)) {
                self.outfits.push(image.index);
            } else if !image.path.contains('%') {
                self.read(&image.path, image.index, frame.palette);
            }
        }
    }

    // Prioritize the visible effect layers over additional costume poses.
    fn flush_outfits(&mut self) {
        if let Some(costume) = self.costume {
            for i in 0..self.outfits.len() {
                if self.budget.full() || !self.job.live() {
                    break;
                }
                for layer in costume.layers.iter().filter(|layer| layer.alpha != 0) {
                    self.read(&layer.image, self.outfits[i], layer.palette);
                }
            }
        }
        self.outfits.clear();
    }

    fn read(&mut self, path: &str, index: u32, palette: u32) {
        if self.job.live() && self.budget.claim(path, index, palette) {
            self.budget.bytes += self.resources.prefetch_image_frame(
                path,
                index as usize,
                palette as usize,
                self.budget.byte_limit - self.budget.bytes,
            );
            if self.budget.seen.len().is_multiple_of(12) {
                thread::sleep(Duration::from_millis(1));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prewarm_reclaims_old_slot_entries_even_when_the_bank_is_full() {
        let mut bank = SoundBank::default();
        for i in 0..AUDIO_COUNT {
            bank.insert(format!("slot-{i}"), None, AUDIO_BYTES);
        }
        assert!(matches!(bank.get("slot-0"), Some(None)));
        bank.insert("new-slot".into(), None, AUDIO_BYTES);
        assert_eq!(bank.entries.len(), AUDIO_COUNT);
        assert!(bank.get("slot-0").is_some());
        assert!(bank.get("slot-1").is_none());
        assert!(bank.get("new-slot").is_some());
        assert_eq!(bank.bytes, 0);
    }

    #[test]
    fn prewarm_replaces_cold_pcm_without_interrupting_active_clones() {
        let root = resource_root();
        if !have_test_packs(&root) {
            return;
        }
        let lib = test_library(&root);
        let (bytes, _) = lib
            .find_audio("sounds/char/swordman/effect/sacri_loop.ogg")
            .unwrap();
        let pcm = PreparedCue::decode(bytes).unwrap();
        let budget = 2 * pcm.storage_bytes();
        let mut bank = SoundBank::default();
        for name in ["keep", "old"] {
            bank.insert(name.into(), Some(pcm.clone()), budget);
        }
        let playing = bank.get("old").unwrap().unwrap();
        assert!(bank.get("keep").is_some());
        bank.insert("new".into(), Some(pcm.clone()), budget);
        assert!(bank.get("old").is_none());
        assert!(bank.get("keep").unwrap().is_some());
        assert!(bank.get("new").unwrap().is_some());
        assert_eq!(bank.bytes, budget);
        assert!(playing.eq(pcm));
    }

    #[test]
    fn prewarm_divides_layers_and_bytes_across_bindings_and_carries_spare_room() {
        let mut b = Budget::default();
        b.share(2);
        for i in 0..IMAGE_COUNT / 2 {
            assert!(b.claim("coat.img", i as u32, 0));
        }
        assert!(!b.claim("hat.img", 0, 0));
        b.share(4);
        assert_eq!(b.count_limit, IMAGE_COUNT / 2 + IMAGE_COUNT / 8);
        b.bytes = IMAGE_BYTES / 4;
        assert!(!b.claim("hat.img", 0, 0));
        b.share(1);
        assert!(b.claim("hat.img", 0, 0));
        assert_eq!(b.byte_limit, IMAGE_BYTES);
        assert_eq!(b.count_limit, IMAGE_COUNT);
    }

    #[test]
    fn prewarm_limits_distinct_images_and_counts_actual_bytes() {
        let mut b = Budget::default();
        assert!(b.claim("a.img", 1, 0));
        assert!(!b.claim("a.img", 1, 0));
        assert!(b.claim("a.img", 1, 8));
        b.bytes = IMAGE_BYTES;
        assert!(!b.claim("b.img", 1, 0));
        let mut b = Budget::default();
        for i in 0..IMAGE_COUNT {
            assert!(b.claim("a.img", i as u32, 0));
        }
        assert!(!b.claim("b.img", 0, 0));
    }

    #[test]
    fn prewarm_does_not_play_or_consume_events_and_replaces_old_pack_work() {
        let root = resource_root();
        if !have_test_packs(&root) {
            return;
        }
        let mut game = Practice::load(&root, BLOOD_SWORD_KEY, 0).unwrap();
        let bar = Bar::preset(BLOOD_SWORD_KEY.profession());
        let time = game.session.world().now();
        let events = game.session.events().len();
        game.enable_prewarm(true);
        let warm = game.prewarm.as_mut().unwrap();
        warm.update(&game.session, &game.resources, &bar);
        let first = Arc::downgrade(&warm.generation);
        warm.update(&game.session, &game.resources, &bar);
        assert!(first.upgrade().is_some());
        let previous = warm.sounds.clone().unwrap();
        let until = Instant::now() + Duration::from_secs(20);
        while !previous
            .lock()
            .unwrap()
            .entries
            .values()
            .any(|(pcm, _)| pcm.is_some())
        {
            assert!(Instant::now() < until);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(game.session.world().now(), time);
        assert_eq!(game.session.events().len(), events);
        game.set_resources(game.resources.clone());
        assert!(first.upgrade().is_none());
        let replacement = game.prewarm.as_ref().unwrap().sounds.as_ref().unwrap();
        assert!(!Arc::ptr_eq(&previous, replacement));
        assert!(replacement.lock().unwrap().entries.is_empty());
    }
}
