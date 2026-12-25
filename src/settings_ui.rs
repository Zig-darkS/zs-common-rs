//! The **Startup**, **Window** and **Logs** sections of a settings window.

use std::path::Path;

use crate::{autostart, path::slashes, tray};

/// The words of the sections, in the language of the application.
pub struct Text<'a> {
    pub startup: &'a str,
    pub autostart: &'a str,
    pub start_minimized: &'a str,
    pub start_minimized_hint: &'a str,
    /// "Start audio on launch", "Start the bot on launch".
    pub start_work: &'a str,
    pub start_work_hint: &'a str,
    pub window: &'a str,
    pub close_to_tray: &'a str,
    pub close_to_tray_hint: &'a str,
    pub single_instance: &'a str,
    pub single_instance_hint: &'a str,
    pub logs: &'a str,
    pub console: &'a str,
    pub console_hint: &'a str,
    pub open_folder: &'a str,
    pub copy_folder: &'a str,
    pub windows_only: &'a str,
}

/// The settings behind the check boxes, wherever the application keeps them.
pub struct Switches<'a> {
    pub autostart: &'a mut bool,
    pub start_minimized: &'a mut bool,
    pub start_work: &'a mut bool,
    pub close_to_tray: &'a mut bool,
    pub single_instance: &'a mut bool,
    pub console: &'a mut bool,
}

fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(8.0);
    ui.strong(title);
    ui.separator();
}

/// A check box with an explanation under it.
fn option(ui: &mut egui::Ui, value: &mut bool, label: &str, hint: &str) {
    ui.checkbox(value, label);
    if !hint.is_empty() {
        ui.indent(label, |ui| ui.weak(hint));
    }
}

/// A check box that is greyed out, with the reason, where it cannot work.
fn windows_option(
    ui: &mut egui::Ui,
    supported: bool,
    value: &mut bool,
    label: &str,
    hint: &str,
    why_not: &str,
) {
    ui.add_enabled_ui(supported, |ui| {
        option(ui, value, label, if supported { hint } else { why_not });
    });
}

fn open_folder(directory: &Path) {
    #[cfg(windows)]
    if let Err(err) = std::process::Command::new("explorer")
        .arg(directory)
        .spawn()
    {
        tracing::warn!("cannot open the folder: {err}");
    }
    #[cfg(not(windows))]
    let _ = directory;
}

/// Draws the three sections. What changed is seen in the switches.
pub fn show(ui: &mut egui::Ui, to: Switches<'_>, text: &Text<'_>, logs: Option<&Path>) {
    section(ui, text.startup);
    windows_option(
        ui,
        autostart::SUPPORTED,
        to.autostart,
        text.autostart,
        "",
        text.windows_only,
    );
    option(
        ui,
        to.start_minimized,
        text.start_minimized,
        text.start_minimized_hint,
    );
    option(ui, to.start_work, text.start_work, text.start_work_hint);

    section(ui, text.window);
    windows_option(
        ui,
        tray::SUPPORTED,
        to.close_to_tray,
        text.close_to_tray,
        text.close_to_tray_hint,
        text.windows_only,
    );
    option(
        ui,
        to.single_instance,
        text.single_instance,
        text.single_instance_hint,
    );

    section(ui, text.logs);
    option(ui, to.console, text.console, text.console_hint);
    let Some(directory) = logs else {
        return;
    };
    ui.horizontal(|ui| {
        if cfg!(windows) && ui.button(text.open_folder).clicked() {
            open_folder(directory);
        }
        if ui.button(text.copy_folder).clicked() {
            ui.ctx().copy_text(directory.display().to_string());
        }
    });
    ui.weak(slashes(directory));
}
