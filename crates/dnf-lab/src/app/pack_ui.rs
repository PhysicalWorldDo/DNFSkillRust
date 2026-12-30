//! The directory picker must work even when the first NPK cannot be opened.
use super::*;
use std::path::Path;

pub struct Desktop {
    root: PathBuf,
    file: PathBuf,
    gpu: bool,
    lab: Option<LabApp>,
    editor: Option<Editor>,
}

struct Editor {
    images: String,
    sounds: String,
    error: Option<String>,
}

enum Action {
    Apply,
    Cancel,
}

impl Editor {
    fn new(dirs: PackDirs, error: Option<String>) -> Self {
        Self {
            images: dirs.images.to_string_lossy().into_owned(),
            sounds: dirs.sounds.to_string_lossy().into_owned(),
            error,
        }
    }

    fn show(
        &mut self,
        ui: &mut egui::Ui,
        root: &Path,
        running: bool,
        mut browse: impl FnMut(&str, &str) -> Option<PathBuf>,
    ) -> Option<Action> {
        let mut action = None;
        egui::CentralPanel::default().show(ui, |ui| {
            let top = ((ui.available_height() - 410.) * 0.35).clamp(8., 120.);
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(top);
                ui.vertical_centered(|ui| {
                    ui.set_max_width(680.0);
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        action = self.fields(ui, root, running, &mut browse);
                    });
                });
            });
        });
        action
    }

    fn fields(
        &mut self,
        ui: &mut egui::Ui,
        root: &Path,
        running: bool,
        browse: &mut impl FnMut(&str, &str) -> Option<PathBuf>,
    ) -> Option<Action> {
        let mut action = None;
        ui.heading(egui::RichText::new("资源目录").color(hud::GOLD).size(24.));
        ui.label("选择直接存放 115us 版 NPK 文件的两个文件夹，名称不限。");
        for (label, field) in [
            ("图片 NPK", &mut self.images),
            ("音效 NPK", &mut self.sounds),
        ] {
            ui.add_space(12.);
            ui.strong(label);
            ui.horizontal(|ui| {
                if cfg!(windows)
                    && ui
                        .add_sized([80., 30.], egui::Button::new("浏览…"))
                        .clicked()
                    && let Some(path) = browse(label, field)
                {
                    *field = path.to_string_lossy().into_owned();
                    self.error = None;
                }
                ui.add(egui::Label::new(field.as_str()).wrap().selectable(false));
            });
        }
        ui.add_space(12.);
        ui.weak(format!("默认资源目录  {}", root.display()));
        if let Some(error) = &self.error {
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }
        ui.add_space(16.);
        ui.horizontal(|ui| {
            let label = if running {
                "保存并应用"
            } else {
                "保存并进入试炼"
            };
            if ui
                .add_sized(
                    [136., 34.],
                    egui::Button::new(egui::RichText::new(label).color(hud::INK).strong())
                        .fill(hud::GOLD),
                )
                .clicked()
            {
                action = Some(Action::Apply);
            }
            if ui.button("恢复默认目录").clicked() {
                *self = Self::new(PackDirs::defaults(root), None);
            }
            if running
                && (ui.button("取消").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)))
            {
                action = Some(Action::Cancel);
            }
        });
        action
    }
}

impl Desktop {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Result<Self> {
        let gpu = LabApp::setup(cc)?;
        let root = resource_root();
        let file = pack_settings::config_path()?;
        let mut desktop = Self {
            root,
            file,
            gpu,
            lab: None,
            editor: None,
        };
        match LabApp::load(false, gpu) {
            Ok(lab) => desktop.lab = Some(lab),
            Err(error) => desktop.edit(Some(format!("{error:#}"))),
        }
        Ok(desktop)
    }

    fn edit(&mut self, error: Option<String>) {
        let dirs = pack_settings::load(&self.file, &self.root)
            .unwrap_or_else(|_| PackDirs::defaults(&self.root));
        self.editor = Some(Editor::new(dirs, error));
    }

    fn apply(&mut self, editor: &Editor) -> Result<()> {
        let dirs = pack_settings::resolve(&self.file, &self.root, &editor.images, &editor.sounds)?;
        if let Some(app) = &mut self.lab {
            let resources = Arc::new(ResourceLibrary::open_embedded(&dirs)?);
            let background = camera::Backdrop::new(&resources, &app.room)
                .context("无法从新的图片目录合成训练房背景")?;
            // Neither the live session nor its caches change until the save succeeds.
            pack_settings::save(&self.file, &self.root, &dirs)?;
            dnf_render::cpu::clear_image_caches();
            app.practice.set_resources(resources.clone());
            app.resources = resources;
            app.background = background;
            app.icons = hud::Icons::default();
            app.gpu_scene = None;
            app.refresh_preview();
            app.practice.notify("已更新资源目录");
        } else {
            let app = LabApp::load_with_dirs(false, self.gpu, &dirs)?;
            pack_settings::save(&self.file, &self.root, &dirs)?;
            self.lab = Some(app);
        }
        Ok(())
    }
}

impl eframe::App for Desktop {
    fn raw_input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        // Normalize before egui tracks repeats: Shift+/ may be reported as '?'
        // on the press, then '/' on the release if Shift came up first.
        for event in &mut input.events {
            if let egui::Event::Key {
                key, physical_key, ..
            } = event
            {
                *key = keybind::event_key(*key, *physical_key);
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if let Some(mut editor) = self.editor.take() {
            let response = editor.show(ui, &self.root, self.lab.is_some(), |label, value| {
                #[cfg(windows)]
                {
                    let mut dialog = rfd::FileDialog::new()
                        .set_parent(frame)
                        .set_title(format!("选择{label}目录"));
                    let start = self.file.parent()?.join(value.trim());
                    if start.is_dir() {
                        dialog = dialog.set_directory(start);
                    }
                    dialog.pick_folder()
                }
                #[cfg(not(windows))]
                {
                    let _ = (label, value);
                    None
                }
            });
            match response {
                None => {
                    self.editor = Some(editor);
                    return;
                }
                Some(Action::Apply) => {
                    if let Err(error) = self.apply(&editor) {
                        editor.error = Some(format!("{error:#}"));
                        self.editor = Some(editor);
                    }
                }
                Some(Action::Cancel) => {}
            }
            if let Some(app) = &mut self.lab {
                app.practice.last_wall = Instant::now();
                app.trial_last_wall = Instant::now();
                app.last_advance = Instant::now();
            }
            ui.ctx().request_repaint();
        } else if let Some(app) = &mut self.lab {
            app.ui(ui, frame);
            if std::mem::take(&mut app.edit_packs) {
                app.practice.release();
                self.edit(None);
                ui.ctx().request_repaint();
            }
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.04, 0.04, 0.05, 1.0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, PointerButton, Pos2, RawInput, Rect, vec2};
    use std::fs;

    #[test]
    fn paths_are_read_only_and_change_only_with_default_or_folder_selection() {
        let ctx = Context::default();
        let root = Path::new("resources/115us");
        let mut form = Editor::new(PackDirs::defaults(root), Some("未找到音效目录".into()));
        form.images = "错误目录".into();
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(960., 540.));
        let mut draw = |events, target: &str| {
            let mut action = None;
            let mut out = ctx.run_ui(
                RawInput {
                    screen_rect: Some(rect),
                    events,
                    ..Default::default()
                },
                |ui| {
                    action = form.show(ui, root, false, |_, _| Some("选择的中文目录".into()));
                },
            );
            out.textures_delta.clear();
            let pos = out
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == target => {
                        Some(t.visual_bounding_rect().center())
                    }
                    _ => None,
                })
                .expect("visible label or button");
            (pos, action)
        };
        for label in ["错误目录", "恢复默认目录", "浏览…", "保存并进入试炼"] {
            if !cfg!(windows) && label == "浏览…" {
                continue;
            }
            let (pos, _) = draw(vec![], label);
            assert!(rect.contains(pos));
            for pressed in [true, false] {
                let (_, action) = draw(
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        },
                    ],
                    label,
                );
                if label == "保存并进入试炼" && !pressed {
                    assert!(matches!(action, Some(Action::Apply)));
                } else {
                    assert!(action.is_none());
                }
            }
            if label == "错误目录" {
                assert!(!ctx.egui_wants_keyboard_input());
                draw(
                    vec![Event::Text("输入".into()), Event::Paste("其他目录".into())],
                    label,
                );
                draw(vec![], "未找到音效目录");
            }
        }
        #[cfg(windows)]
        draw(vec![], "选择的中文目录");
        assert!(form.error.is_none());
        assert_eq!(Path::new(&form.sounds), root.join("SoundPacks"));
        #[cfg(windows)]
        assert_eq!(form.images, "选择的中文目录");
    }

    #[test]
    fn switching_packs_is_transactional_and_preserves_the_session() -> Result<()> {
        let root = resource_root();
        if !have_test_packs(&root) {
            return Ok(());
        }
        let temp = std::env::temp_dir().join(format!("dnf-pack-change-{}", std::process::id()));
        fs::create_dir(&temp)?;
        let file = temp.join("DNFSkillRust.paths.json");
        let dirs = PackDirs::defaults(&root);
        // Simulate an EXE in a new directory without a local resources tree.
        let root = temp.join("resources/115us");
        assert!(!root.exists());
        let mut app = LabApp::load_with_dirs(true, false, &dirs)?;
        let old = app.resources.clone();
        let media = app.practice.session.media().clone();
        app.open_book();
        assert!(app.show_catalog);
        app.show_catalog = false;
        let selected = app.practice.selected().key();
        let mut desktop = Desktop {
            root,
            file: file.clone(),
            gpu: false,
            lab: Some(app),
            editor: None,
        };
        let mut edit = Editor::new(dirs.clone(), None);
        edit.images = "不存在".to_owned();
        assert!(desktop.apply(&edit).is_err());
        assert!(!file.exists());
        let valid = Editor::new(dirs.clone(), None);
        let blocked = file.with_extension(format!("tmp-{}", std::process::id()));
        fs::write(&blocked, b"busy")?;
        assert!(desktop.apply(&valid).is_err());
        assert!(Arc::ptr_eq(&old, &desktop.lab.as_ref().unwrap().resources));
        assert_eq!(fs::read(&blocked)?, b"busy");
        fs::remove_file(blocked)?;
        desktop.apply(&valid)?;
        let app = desktop.lab.as_ref().unwrap();
        assert!(!Arc::ptr_eq(&old, &app.resources));
        assert_eq!(selected, app.practice.selected().key());
        assert!(Arc::ptr_eq(&media, app.practice.session.media()));
        assert!(app.scripts.motion(SANDBAG_STAY).is_some());
        assert!(media.scripts.skills.contains_key(&selected));
        let saved = pack_settings::load(&file, &desktop.root)?;
        assert_eq!(saved.images.canonicalize()?, dirs.images.canonicalize()?);
        assert_eq!(saved.sounds.canonicalize()?, dirs.sounds.canonicalize()?);
        fs::remove_file(file)?;
        fs::remove_dir(temp)?;
        Ok(())
    }
}
