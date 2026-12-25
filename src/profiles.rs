//! Named sets of settings: the store, its file, export with the user's themes,
//! and the Profiles tab.

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::path::slashes;
use crate::theme::{editor::Dialogs, library, library::Library};

/// Name of the profile a new installation has.
pub const FIRST_PROFILE: &str = "Default";
const VERSION: u32 = 1;
const MAX_NAME: usize = 48;

/// What one profile holds.
pub trait Profile: Clone + Default + PartialEq + Serialize + DeserializeOwned {
    /// The name of the chosen theme, followed when a theme is renamed.
    fn theme_mut(&mut self) -> &mut String;

    /// Brings values from a hand-edited or foreign file into range.
    fn sanitize(&mut self) {}
}

/// A profile name that can be shown in a list, or `None`.
pub fn profile_name(text: &str) -> Option<&str> {
    let name = text.trim();
    (!name.is_empty() && name.chars().count() <= MAX_NAME && !name.chars().any(char::is_control))
        .then_some(name)
}

/// All profiles and which one is in use.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(bound(serialize = "T: Serialize", deserialize = "T: DeserializeOwned"))]
pub struct Store<T> {
    active: String,
    profiles: BTreeMap<String, T>,
}

impl<T: Profile> Default for Store<T> {
    fn default() -> Self {
        Self::with(T::default())
    }
}

/// What [`Store::export`] writes.
#[derive(Serialize, Deserialize)]
#[serde(bound(serialize = "T: Serialize", deserialize = "T: DeserializeOwned"))]
struct Bundle<T> {
    format: String,
    version: u32,
    #[serde(flatten)]
    store: Store<T>,
    /// The user's themes by name.
    #[serde(default)]
    themes: BTreeMap<String, String>,
}

impl<T: Profile> Store<T> {
    /// A store whose only profile is `first`.
    pub fn with(first: T) -> Self {
        Self {
            active: FIRST_PROFILE.to_owned(),
            profiles: BTreeMap::from([(FIRST_PROFILE.to_owned(), first)]),
        }
    }

    pub fn current(&self) -> &T {
        // `repair` keeps the active profile present.
        &self.profiles[&self.active]
    }

    pub fn current_mut(&mut self) -> &mut T {
        self.profiles.entry(self.active.clone()).or_default()
    }

    pub fn active(&self) -> &str {
        &self.active
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.profiles.keys().map(String::as_str)
    }

    pub fn switch(&mut self, name: &str) {
        if self.profiles.contains_key(name) {
            self.active = name.to_owned();
        }
    }

    /// Copies the active profile under a new name and switches to it.
    pub fn add(&mut self, name: &str) -> bool {
        let Some(name) = profile_name(name) else {
            return false;
        };
        if self.profiles.contains_key(name) {
            return false;
        }
        let copy = self.current().clone();
        self.profiles.insert(name.to_owned(), copy);
        self.active = name.to_owned();
        true
    }

    pub fn rename(&mut self, name: &str) -> bool {
        let Some(name) = profile_name(name) else {
            return false;
        };
        if self.profiles.contains_key(name) {
            return false;
        }
        if let Some(settings) = self.profiles.remove(&self.active) {
            self.profiles.insert(name.to_owned(), settings);
            self.active = name.to_owned();
        }
        true
    }

    /// Removes the active profile. The last one stays.
    pub fn remove(&mut self) {
        if self.profiles.len() > 1 {
            self.profiles.remove(&self.active);
            self.repair();
        }
    }

    /// Points every profile that used a theme at its new name.
    pub fn retheme(&mut self, old: &str, new: &str) {
        for settings in self.profiles.values_mut() {
            let theme = settings.theme_mut();
            if theme == old {
                new.clone_into(theme);
            }
        }
    }

    /// Makes a store read from a file fit for use.
    pub fn repair(&mut self) {
        if self.profiles.is_empty() {
            *self = Self::default();
        }
        if !self.profiles.contains_key(&self.active)
            && let Some(name) = self.profiles.keys().next()
        {
            self.active = name.clone();
        }
        self.retheme(library::OLD_ZIG_DARK, library::ZIG_DARKS);
        for settings in self.profiles.values_mut() {
            settings.sanitize();
        }
    }

    /// Reads `file` in `directory`, or returns `None` if there is none yet. A
    /// damaged file is renamed rather than overwritten, and the message says
    /// where it went.
    pub fn load(directory: &Path, file: &str) -> (Option<Self>, Option<String>) {
        let path = directory.join(file);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return (None, None),
            Err(err) => {
                return (None, Some(format!("cannot read {}: {err}", path.display())));
            }
        };
        match serde_json::from_str::<Self>(&text) {
            Ok(mut store) => {
                store.repair();
                (Some(store), None)
            }
            Err(err) => {
                let aside = path.with_extension("json.bad");
                let kept = match fs::rename(&path, &aside) {
                    Ok(()) => format!("it was kept as {}", aside.display()),
                    Err(err) => format!("it could not be moved aside: {err}"),
                };
                (None, Some(format!("settings are damaged ({err}); {kept}")))
            }
        }
    }

    pub fn save(&self, directory: &Path, file: &str) -> io::Result<()> {
        fs::create_dir_all(directory)?;
        let text = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        // Written aside first: a crash must not leave half a file.
        let temporary = directory.join(format!("{file}.tmp"));
        fs::write(&temporary, text)?;
        fs::rename(temporary, directory.join(file))
    }

    /// Every profile and every user theme as one document. `format` marks
    /// which application it belongs to.
    pub fn export(&self, format: &str, themes: &Library) -> io::Result<String> {
        let mut sheets = BTreeMap::new();
        for name in themes.custom() {
            sheets.insert(name.clone(), themes.read(&name)?);
        }
        let bundle = Bundle {
            format: format.to_owned(),
            version: VERSION,
            store: self.clone(),
            themes: sheets,
        };
        serde_json::to_string_pretty(&bundle).map_err(io::Error::other)
    }

    /// Takes in an exported document. Profiles and themes of the same name are
    /// replaced, others are kept. Nothing changes unless all of it is valid.
    pub fn import(&mut self, text: &str, format: &str, themes: &Library) -> Result<(), String> {
        let bundle: Bundle<T> = serde_json::from_str(text).map_err(|err| err.to_string())?;
        if bundle.format != format {
            return Err("this is not a settings file of this application".to_owned());
        }
        if bundle.version > VERSION {
            return Err("the file was made by a newer version".to_owned());
        }
        if let Some(name) = bundle
            .store
            .profiles
            .keys()
            .find(|name| profile_name(name) != Some(name.as_str()))
        {
            return Err(format!("'{name}' cannot be used as a profile name"));
        }
        if let Some(name) = bundle.themes.keys().find(|name| {
            library::valid_name(name) != Some(name.as_str()) || library::built_in(name).is_some()
        }) {
            return Err(format!("'{name}' cannot be used as a theme name"));
        }
        for (name, css) in &bundle.themes {
            themes.write(name, css).map_err(|err| err.to_string())?;
        }
        let active = bundle.store.active;
        self.profiles.extend(bundle.store.profiles);
        self.switch(&active);
        self.repair();
        Ok(())
    }
}

/// The words on the tab, in the language of the application.
pub struct Text<'a> {
    pub about: &'a str,
    pub name: &'a str,
    pub new_from_current: &'a str,
    pub rename: &'a str,
    pub delete: &'a str,
    pub delete_again: &'a str,
    pub all_settings: &'a str,
    pub all_settings_about: &'a str,
    /// Label of the path field, shown where there are no file dialogs.
    pub path: &'a str,
    pub export: &'a str,
    pub import: &'a str,
    /// `{path}` is replaced.
    pub saved: &'a str,
    pub imported: &'a str,
    /// `{path}` is replaced.
    pub stored_in: &'a str,
}

/// Where the settings are and how an export is marked.
pub struct Files<'a> {
    pub format: &'a str,
    /// Proposed name of an exported file.
    pub export_name: &'a str,
    pub themes: &'a Library,
    pub directory: Option<&'a Path>,
}

/// State of the Profiles tab.
#[derive(Default)]
pub struct ProfilesTab {
    name: String,
    path: String,
    confirm_delete: bool,
    message: Option<Result<String, String>>,
}

impl ProfilesTab {
    /// Clears messages and an armed Delete, for when the tab is left.
    pub fn reset(&mut self) {
        self.message = None;
        self.confirm_delete = false;
    }

    /// Draws the tab and returns whether settings were imported, so that the
    /// look has to be applied again.
    pub fn show<T: Profile>(
        &mut self,
        ui: &mut egui::Ui,
        store: &mut Store<T>,
        text: &Text<'_>,
        files: &Files<'_>,
        dialogs: Option<&Dialogs<'_>>,
    ) -> bool {
        ui.weak(text.about);
        let names: Vec<String> = store.names().map(str::to_owned).collect();
        for name in &names {
            if ui.radio(name == store.active(), name).clicked() {
                store.switch(name);
                self.confirm_delete = false;
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.name)
                    .hint_text(text.name)
                    .desired_width(160.0),
            );
            let free = profile_name(&self.name)
                .is_some_and(|name| !names.iter().any(|other| other == name));
            if ui
                .add_enabled(free, egui::Button::new(text.new_from_current))
                .clicked()
                && store.add(&self.name)
            {
                self.name.clear();
            }
            if ui
                .add_enabled(free, egui::Button::new(text.rename))
                .clicked()
                && store.rename(&self.name)
            {
                self.name.clear();
            }
            // The first click arms the button, the second one confirms.
            let label = if self.confirm_delete {
                text.delete_again
            } else {
                text.delete
            };
            if ui
                .add_enabled(names.len() > 1, egui::Button::new(label))
                .clicked()
            {
                if self.confirm_delete {
                    store.remove();
                }
                self.confirm_delete = !self.confirm_delete;
            }
        });

        ui.add_space(8.0);
        ui.strong(text.all_settings);
        ui.separator();
        ui.weak(text.all_settings_about);
        if dialogs.is_none() {
            ui.horizontal(|ui| {
                ui.label(text.path);
                ui.add(egui::TextEdit::singleline(&mut self.path).desired_width(280.0));
            });
        }
        let mut imported = false;
        ui.horizontal(|ui| {
            if ui.button(text.export).clicked()
                && let Some(path) = self.chosen(dialogs.map(|d| (d.save)(files.export_name)))
            {
                let result = store
                    .export(files.format, files.themes)
                    .and_then(|document| fs::write(&path, document));
                self.message = Some(match result {
                    Ok(()) => Ok(text.saved.replace("{path}", &slashes(&path))),
                    Err(err) => Err(format!("{}: {err}", slashes(&path))),
                });
            }
            if ui.button(text.import).clicked()
                && let Some(path) = self.chosen(dialogs.map(|d| (d.open)()))
            {
                let result = fs::read_to_string(&path)
                    .map_err(|err| err.to_string())
                    .and_then(|document| store.import(&document, files.format, files.themes));
                self.message = Some(match result {
                    Ok(()) => {
                        imported = true;
                        Ok(text.imported.to_owned())
                    }
                    Err(err) => Err(format!("{}: {err}", slashes(&path))),
                });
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
        if let Some(directory) = files.directory {
            ui.add_space(6.0);
            ui.weak(text.stored_in.replace("{path}", &slashes(directory)));
        }
        imported
    }

    /// A file from the dialog, or from the path field where there is none.
    fn chosen(&self, dialog: Option<Option<PathBuf>>) -> Option<PathBuf> {
        dialog.unwrap_or_else(|| {
            let path = self.path.trim();
            (!path.is_empty()).then(|| PathBuf::from(path))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(default)]
    struct Demo {
        theme: String,
        count: u8,
    }

    impl Profile for Demo {
        fn theme_mut(&mut self) -> &mut String {
            &mut self.theme
        }

        fn sanitize(&mut self) {
            self.count = self.count.min(9);
        }
    }

    fn directory(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("zs-common-{name}-{}", std::process::id()))
    }

    #[test]
    fn profiles_are_copies_and_the_last_one_stays() {
        let mut store = Store::<Demo>::default();
        store.current_mut().count = 1;
        assert!(store.add("Stream"));
        assert!(!store.add("Stream") && !store.add("  "));
        assert_eq!(store.current().count, 1);
        store.current_mut().count = 2;
        store.switch(FIRST_PROFILE);
        assert_eq!(store.current().count, 1);
        store.remove();
        assert_eq!(store.active(), "Stream");
        store.remove();
        assert_eq!(store.names().count(), 1);
    }

    #[test]
    fn saved_settings_come_back_and_a_damaged_file_is_kept() {
        let directory = directory("profiles");
        let mut store = Store::<Demo>::default();
        store.current_mut().count = 3;
        store.save(&directory, "p.json").expect("save");
        assert_eq!(Store::load(&directory, "p.json"), (Some(store), None));
        fs::write(directory.join("p.json"), "{ broken").expect("write");
        let (loaded, message) = Store::<Demo>::load(&directory, "p.json");
        assert!(loaded.is_none() && message.is_some());
        assert!(directory.join("p.json.bad").is_file());
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn an_export_restores_profiles_and_themes_and_refuses_foreign_files() {
        let (from, to) = (directory("export"), directory("import"));
        let source = Library::new(from.clone());
        source.write("Mine", "window {}").expect("theme");
        let mut store = Store::<Demo>::default();
        store.add("Stream");
        store.current_mut().theme = "Mine".to_owned();
        let text = store.export("demo", &source).expect("export");

        let target = Library::new(to.clone());
        let mut other = Store::<Demo>::default();
        other.add("Own");
        assert!(other.import(&text, "else", &target).is_err());
        assert!(other.import("{}", "demo", &target).is_err());
        other.import(&text, "demo", &target).expect("import");
        assert_eq!(other.active(), "Stream");
        assert_eq!(other.current().theme, "Mine");
        assert!(other.names().any(|name| name == "Own"), "others are kept");
        assert_eq!(target.read("Mine").expect("theme"), "window {}");
        let _ = fs::remove_dir_all(from);
        let _ = fs::remove_dir_all(to);
    }
}
