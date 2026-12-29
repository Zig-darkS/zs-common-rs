//! Debug mode: faults that are only pretended, to see how an application looks
//! when something is wrong without breaking the real setup.
//!
//! Nothing is saved, so every start is a normal one.

use std::collections::BTreeSet;

/// One thing that can be pretended to be wrong.
pub struct Fault<'a> {
    /// What the application asks for with [`Faults::is`].
    pub id: &'static str,
    /// Its check box, in the language of the application.
    pub label: &'a str,
}

/// The words of the section, in the language of the application.
pub struct Text<'a> {
    pub about: &'a str,
    pub turn_off: &'a str,
}

/// The faults that are switched on.
#[derive(Default)]
pub struct Faults {
    on: BTreeSet<&'static str>,
}

impl Faults {
    /// Whether the application should pretend that `id` is wrong.
    pub fn is(&self, id: &str) -> bool {
        self.on.contains(id)
    }

    /// Whether anything is pretended, for the application to say so.
    pub fn any(&self) -> bool {
        !self.on.is_empty()
    }

    /// The page with a check box for every fault.
    pub fn ui(&mut self, ui: &mut egui::Ui, text: &Text<'_>, faults: &[Fault<'_>]) {
        ui.weak(text.about);
        ui.add_space(6.0);
        for fault in faults {
            let mut on = self.is(fault.id);
            if ui.checkbox(&mut on, fault.label).changed() {
                if on {
                    self.on.insert(fault.id);
                } else {
                    self.on.remove(fault.id);
                }
            }
        }
        ui.add_space(6.0);
        if ui
            .add_enabled(self.any(), egui::Button::new(text.turn_off))
            .clicked()
        {
            self.on.clear();
        }
    }
}
