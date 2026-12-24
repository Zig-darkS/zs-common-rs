//! The Themes tab of a settings window: pick, copy, rename, delete, import, export
//! and edit the CSS, with the result shown at once.
//!
//! The application owns the chosen theme name, the translations and the file
//! dialogs, and applies the look when [`Changes::reload`] says so.

use std::{fs, path::PathBuf, time::SystemTime};

use egui::RichText;

use super::{Diagnostic, library, library::Library, parse};
use crate::path::slashes;

/// The words on the tab, in the language of the application.
pub struct Text<'a> {
    pub name: &'a str,
    pub duplicate: &'a str,
    pub rename: &'a str,
    pub delete: &'a str,
    pub delete_again: &'a str,
    pub import: &'a str,
    pub export: &'a str,
    /// Label of the path field, shown where there are no file dialogs.
    pub path: &'a str,
    pub copy_folder: &'a str,
    pub copy_folder_hint: &'a str,
    pub read_only: &'a str,
    pub reference: &'a str,
    /// `{name}` is replaced.
    pub imported: &'a str,
    /// `{path}` is replaced.
    pub saved: &'a str,
    /// `{line}` and `{message}` are replaced.
    pub problem: &'a str,
}

/// Native file dialogs for CSS files.
pub struct Dialogs<'a> {
    pub open: &'a dyn Fn() -> Option<PathBuf>,
    /// Gets the proposed file name.
    pub save: &'a dyn Fn(&str) -> Option<PathBuf>,
}

/// What the tab did in this frame.
#[derive(Debug, Default)]
pub struct Changes {
    /// Another theme is current now, so the settings must be saved.
    pub chosen: bool,
    /// The look has to be applied again.
    pub reload: bool,
    /// A theme was renamed or deleted: `(old, replacement)`, for applications that
    /// remember the name in more than one place.
    pub retheme: Option<(String, String)>,
}

/// The theme text being shown, so that typing is not lost between frames.
struct Editing {
    name: String,
    text: String,
    problems: Vec<Diagnostic>,
}

#[derive(Default)]
pub struct ThemeEditor {
    editing: Option<Editing>,
    name: String,
    path: String,
    /// Result of the last file operation.
    message: Option<Result<String, String>>,
    /// Theme waiting for the second click on Delete.
    confirm_delete: Option<String>,
    /// File time of the theme on screen, to notice edits made outside.
    seen: Option<SystemTime>,
}

impl ThemeEditor {
    /// Clears messages and an armed Delete, for when the tab is left.
    pub fn reset(&mut self) {
        self.message = None;
        self.confirm_delete = None;
    }

    /// Drops the shown theme text, so that it is read again.
    pub fn forget(&mut self) {
        self.editing = None;
    }

    /// Whether the file of the current theme was changed by another program.
    pub fn changed_outside(&mut self, themes: &Library, current: &str) -> bool {
        let modified = themes.modified(current);
        if modified == self.seen {
            return false;
        }
        self.seen = modified;
        self.forget();
        true
    }

    /// Draws the tab. `reference` lists the selectors the application styles.
    /// Without `dialogs` the path of a file to import or export is typed in.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        themes: &Library,
        current: &mut String,
        text: &Text<'_>,
        reference: &str,
        dialogs: Option<&Dialogs<'_>>,
    ) -> Changes {
        let before = current.clone();
        let mut changes = Changes::default();

        self.list(ui, themes, current);
        ui.separator();
        self.actions(ui, themes, current, text, &mut changes);
        if dialogs.is_none() {
            ui.horizontal(|ui| {
                ui.label(text.path);
                ui.add(egui::TextEdit::singleline(&mut self.path).desired_width(320.0));
            });
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button(text.import).clicked() {
                self.import(themes, current, text, dialogs);
            }
            if ui.button(text.export).clicked() {
                self.export(themes, current, text, dialogs);
            }
            if ui
                .button(text.copy_folder)
                .on_hover_text(text.copy_folder_hint)
                .clicked()
            {
                ui.ctx().copy_text(slashes(themes.directory()));
            }
        });
        match &self.message {
            Some(Ok(message)) => {
                ui.label(message);
            }
            Some(Err(message)) => {
                ui.colored_label(ui.visuals().error_fg_color, message);
            }
            None => {}
        }

        changes.chosen = *current != before;
        changes.reload = changes.chosen;
        changes.reload |= self.sheet(ui, themes, current, text, reference);
        if changes.reload {
            // Our own writes are not edits made outside.
            self.seen = themes.modified(current);
        }
        changes
    }

    fn list(&mut self, ui: &mut egui::Ui, themes: &Library, current: &mut String) {
        let built_in = library::BUILT_IN.iter().map(|(name, _)| (*name).to_owned());
        ui.horizontal_wrapped(|ui| {
            for name in built_in.chain(themes.custom()) {
                if ui.selectable_label(name == *current, &name).clicked() && name != *current {
                    current.clone_from(&name);
                    self.name.clear();
                    self.message = None;
                }
            }
        });
    }

    fn done(&mut self, result: std::io::Result<()>) -> bool {
        match result {
            Ok(()) => {
                self.name.clear();
                self.message = None;
                true
            }
            Err(err) => {
                self.message = Some(Err(err.to_string()));
                false
            }
        }
    }

    fn actions(
        &mut self,
        ui: &mut egui::Ui,
        themes: &Library,
        current: &mut String,
        text: &Text<'_>,
        changes: &mut Changes,
    ) {
        let built_in = library::built_in(current).is_some();
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.name)
                    .hint_text(text.name)
                    .desired_width(130.0),
            );
            if ui.button(text.duplicate).clicked() {
                let wanted = match self.name.trim() {
                    "" => current.as_str(),
                    name => name,
                };
                let name = themes.free_name(wanted);
                let result = themes
                    .read(current)
                    .and_then(|css| themes.write(&name, &css));
                if self.done(result) {
                    *current = name;
                }
            }
            let new_name = library::valid_name(&self.name)
                .filter(|name| !themes.exists(name))
                .map(str::to_owned);
            let can_rename = !built_in && new_name.is_some();
            if ui
                .add_enabled(can_rename, egui::Button::new(text.rename))
                .clicked()
                && let Some(name) = new_name
            {
                let result = themes
                    .read(current)
                    .and_then(|css| themes.write(&name, &css))
                    .and_then(|()| themes.remove(current));
                if self.done(result) {
                    changes.retheme = Some((current.clone(), name.clone()));
                    *current = name;
                }
            }
            // The first click arms the button, the second one confirms.
            let armed = self.confirm_delete.as_deref() == Some(current.as_str());
            let label = if armed {
                text.delete_again
            } else {
                text.delete
            };
            if ui
                .add_enabled(!built_in, egui::Button::new(label))
                .clicked()
            {
                self.confirm_delete = (!armed).then(|| current.clone());
                if armed && self.done(themes.remove(current)) {
                    let fallback = library::DEFAULT.to_owned();
                    changes.retheme = Some((current.clone(), fallback.clone()));
                    *current = fallback;
                }
            }
        });
    }

    /// A file from the dialog, or from the path field where there is none.
    fn chosen_file(&self, dialog: Option<Option<PathBuf>>) -> Option<PathBuf> {
        dialog.unwrap_or_else(|| {
            let path = self.path.trim();
            (!path.is_empty()).then(|| PathBuf::from(path))
        })
    }

    fn import(
        &mut self,
        themes: &Library,
        current: &mut String,
        text: &Text<'_>,
        dialogs: Option<&Dialogs<'_>>,
    ) {
        let Some(path) = self.chosen_file(dialogs.map(|d| (d.open)())) else {
            return;
        };
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let name = themes.free_name(stem);
        let result = fs::read_to_string(&path).and_then(|css| themes.write(&name, &css));
        self.message = Some(match result {
            Ok(()) => {
                current.clone_from(&name);
                Ok(text.imported.replace("{name}", &name))
            }
            Err(err) => Err(format!("{}: {err}", slashes(&path))),
        });
    }

    fn export(
        &mut self,
        themes: &Library,
        current: &str,
        text: &Text<'_>,
        dialogs: Option<&Dialogs<'_>>,
    ) {
        let file = format!("{current}.css");
        let Some(path) = self.chosen_file(dialogs.map(|d| (d.save)(&file))) else {
            return;
        };
        let result = themes.read(current).and_then(|css| fs::write(&path, css));
        self.message = Some(match result {
            Ok(()) => Ok(text.saved.replace("{path}", &slashes(&path))),
            Err(err) => Err(format!("{}: {err}", slashes(&path))),
        });
    }

    /// The style sheet itself; edits apply as they are typed.
    fn sheet(
        &mut self,
        ui: &mut egui::Ui,
        themes: &Library,
        name: &str,
        text: &Text<'_>,
        reference: &str,
    ) -> bool {
        if self.editing.as_ref().is_none_or(|e| e.name != name) {
            let css = themes.read(name).unwrap_or_default();
            let problems = parse(&css).1;
            self.editing = Some(Editing {
                name: name.to_owned(),
                text: css,
                problems,
            });
        }
        let Some(editing) = &mut self.editing else {
            return false;
        };
        ui.add_space(4.0);
        let mut changed = false;
        if library::built_in(name).is_some() {
            ui.weak(text.read_only);
            // A `&str` buffer cannot be typed into but can still be copied.
            let mut shown = editing.text.as_str();
            ui.add(code_editor(&mut shown));
        } else if ui.add(code_editor(&mut editing.text)).changed() {
            editing.problems = parse(&editing.text).1;
            match themes.write(name, &editing.text) {
                Ok(()) => changed = true,
                Err(err) => self.message = Some(Err(err.to_string())),
            }
        }
        for problem in &editing.problems {
            let line = text
                .problem
                .replace("{line}", &problem.line.to_string())
                .replace("{message}", &problem.message.to_string());
            ui.colored_label(ui.visuals().error_fg_color, line);
        }
        egui::CollapsingHeader::new(text.reference)
            .id_salt("theme-reference")
            .show(ui, |ui| ui.label(RichText::new(reference).monospace()));
        changed
    }
}

fn code_editor(text: &mut dyn egui::TextBuffer) -> egui::TextEdit<'_> {
    egui::TextEdit::multiline(text)
        .code_editor()
        .desired_width(f32::INFINITY)
        .desired_rows(14)
}
