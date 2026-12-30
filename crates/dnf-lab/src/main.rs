#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use anyhow::Result;
use dnf_lab::{Desktop, LabApp};
use eframe::egui;

fn main() -> Result<()> {
    if let Some(config) = std::env::var_os("DNF_LAB_CAPTURE") {
        return LabApp::capture(std::path::Path::new(&config));
    }
    let options = eframe::NativeOptions {
        // Preserve raw Ctrl+X/C/V and Shift+Insert/Delete gameplay transitions.
        clipboard_shortcuts: false,
        viewport: egui::ViewportBuilder::default()
            .with_title("DNFSkillRust · 技能试验场")
            .with_inner_size([1360.0, 764.8])
            .with_min_inner_size([960.0, 540.0]),
        ..Default::default()
    };
    eframe::run_native(
        "DNFSkillRust · 技能试验场",
        options,
        Box::new(|cc| {
            let app =
                Desktop::new(cc).map_err(|e| -> Box<dyn std::error::Error + Send + Sync> {
                    Box::new(std::io::Error::other(format!("{e:#}")))
                })?;
            Ok(Box::new(app) as Box<dyn eframe::App>)
        }),
    )
    .map_err(|e| anyhow::anyhow!("启动窗口失败：{e}"))?;
    Ok(())
}
