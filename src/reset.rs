//! Putting one setting back to its default, without touching the others: a
//! right click on the setting or on its name offers it.

use egui::{Label, Sense, Ui, UiBuilder};

/// Draws the widget of `value` made by `add`, with a menu on a right click
/// anywhere on it. `words` is the menu entry. Returns what `add` returned and
/// whether the value was reset.
pub fn menu<T: PartialEq, R>(
    ui: &mut Ui,
    value: &mut T,
    default: T,
    words: &str,
    add: impl FnOnce(&mut Ui, &mut T) -> R,
) -> (R, bool) {
    // The area takes clicks itself: a slider only takes drags, and a right
    // click on it would otherwise reach whatever is underneath.
    let area = ui.scope_builder(UiBuilder::new().sense(Sense::click()), |ui| add(ui, value));
    let changed = *value != default;
    let mut reset = false;
    area.response
        .container_context_menu(|ui| entry(ui, words, changed, &mut reset));
    if reset {
        *value = default;
    }
    (area.inner, reset)
}

/// The name of the setting `value` belongs to, where it is apart from the
/// widget, with the same menu. Returns whether the value was reset.
pub fn label<T: PartialEq>(
    ui: &mut Ui,
    text: &str,
    value: &mut T,
    default: T,
    words: &str,
) -> bool {
    let changed = *value != default;
    let mut reset = false;
    ui.add(Label::new(text).sense(Sense::click()))
        .context_menu(|ui| entry(ui, words, changed, &mut reset));
    if reset {
        *value = default;
    }
    reset
}

fn entry(ui: &mut Ui, words: &str, changed: bool, reset: &mut bool) {
    if ui.add_enabled(changed, egui::Button::new(words)).clicked() {
        *reset = true;
        ui.close();
    }
}
