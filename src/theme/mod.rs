//! The look of the editor, described by a small subset of CSS.
//!
//! A [`Theme`] holds only what a style sheet sets; everything else keeps the
//! look of `egui`. The built-in sheets are in [`library`] and the user's own
//! are plain `.css` files. `docs/THEMES.md` lists the selectors.

mod css;
pub mod editor;
pub mod library;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::{self, Color32, CornerRadius, Frame, Shadow, Stroke, Style, ThemePreference, Visuals};

pub use css::{Diagnostic, parse};

/// Light or dark base the sheet is applied to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scheme {
    /// Follows the setting of the operating system.
    #[default]
    System,
    Dark,
    Light,
}

/// Look of a button in one of its states.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Control {
    pub background: Option<Color32>,
    pub color: Option<Color32>,
    pub border: Border,
    pub radius: Option<f32>,
}

/// A border whose width and colour can be set separately.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Border {
    pub width: Option<f32>,
    pub color: Option<Color32>,
}

impl Border {
    fn over(self, mut stroke: Stroke) -> Stroke {
        if let Some(width) = self.width {
            stroke.width = width;
        }
        if let Some(color) = self.color {
            stroke.color = color;
            // A colour alone must still draw something.
            if self.width.is_none() && stroke.width == 0.0 {
                stroke.width = 1.0;
            }
        }
        stroke
    }
}

/// Fill and rim of one kind of pin. Wires take the fill colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pin {
    pub fill: Color32,
    pub rim: Color32,
}

/// Colours for one particular pin that replace those of its kind. A colour a
/// sheet does not set stays that of the kind.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PinOverride {
    pub fill: Option<Color32>,
    pub rim: Option<Color32>,
}

impl PinOverride {
    pub fn over(self, base: Pin) -> Pin {
        Pin {
            fill: self.fill.unwrap_or(base.fill),
            rim: self.rim.unwrap_or(base.rim),
        }
    }
}

/// What a style sheet says.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub scheme: Scheme,
    pub accent: Option<Color32>,
    pub background: Option<Color32>,
    pub text: Option<Color32>,
    pub font_size: Option<f32>,
    /// Font file of the interface text, as written in the sheet.
    pub font: Option<String>,
    /// Font file of monospace text, as written in the sheet.
    pub mono_font: Option<String>,
    pub window_border: Border,
    pub window_radius: Option<f32>,
    pub toolbar: Option<Color32>,
    pub button: Control,
    pub button_hover: Control,
    pub button_active: Control,
    pub input: Option<Color32>,
    pub canvas: Option<Color32>,
    pub grid: Option<Color32>,
    pub grid_major: Option<Color32>,
    pub node: Option<Color32>,
    pub node_title: Option<Color32>,
    pub node_border: Border,
    pub node_radius: Option<f32>,
    /// Outline of selected nodes and of the selection box.
    pub selection: Color32,
    pub wire_width: Option<f32>,
    pub pin_size: Option<f32>,
    pub audio: Pin,
    pub float: Pin,
    pub boolean: Pin,
    /// The `dB` pin of gain nodes and buses.
    pub db: PinOverride,
    /// The `mute` pin of gain nodes and buses.
    pub mute: PinOverride,
    pub meter: Color32,
    pub meter_clip: Color32,
    pub meter_background: Option<Color32>,
    pub error: Color32,
}

impl Default for Theme {
    fn default() -> Self {
        // The accents come from the Zig-darkS logo: orange marks what is
        // selected, blue marks audio pins and the wires between them.
        Self {
            scheme: Scheme::System,
            accent: None,
            background: None,
            text: None,
            font_size: None,
            font: None,
            mono_font: None,
            window_border: Border::default(),
            window_radius: None,
            toolbar: None,
            button: Control::default(),
            button_hover: Control::default(),
            button_active: Control::default(),
            input: None,
            canvas: None,
            grid: None,
            grid_major: None,
            node: None,
            node_title: None,
            node_border: Border::default(),
            node_radius: None,
            selection: Color32::from_rgb(254, 126, 26),
            wire_width: None,
            pin_size: None,
            audio: Pin {
                fill: Color32::from_rgb(25, 181, 254),
                rim: Color32::from_rgb(4, 60, 108),
            },
            float: Pin {
                fill: Color32::from_rgb(165, 165, 165),
                rim: Color32::from_rgb(105, 105, 105),
            },
            boolean: Pin {
                fill: Color32::from_rgb(204, 120, 190),
                rim: Color32::from_rgb(128, 58, 116),
            },
            db: PinOverride::default(),
            mute: PinOverride::default(),
            meter: Color32::from_rgb(80, 190, 110),
            meter_clip: Color32::from_rgb(230, 80, 70),
            meter_background: None,
            error: Color32::from_rgb(230, 80, 70),
        }
    }
}

/// Corner radius `egui` can store.
fn radius(value: f32) -> CornerRadius {
    CornerRadius::same(value.clamp(0.0, 64.0).round() as u8)
}

impl Theme {
    /// [`Self::selection`] with a low alpha, so nodes stay readable inside.
    pub fn selection_fill(&self) -> Color32 {
        let [r, g, b, _] = self.selection.to_srgba_unmultiplied();
        Color32::from_rgba_unmultiplied(r, g, b, 32)
    }

    /// Writes the sheet over an `egui` style.
    fn apply_to(&self, style: &mut Style) {
        if let Some(size) = self.font_size {
            let scale = size / egui::FontId::default().size;
            for font in style.text_styles.values_mut() {
                font.size *= scale;
            }
        }
        let visuals = &mut style.visuals;
        if let Some(fill) = self.background {
            visuals.panel_fill = fill;
            visuals.window_fill = fill;
        }
        visuals.window_stroke = self.window_border.over(visuals.window_stroke);
        if let Some(value) = self.window_radius {
            visuals.window_corner_radius = radius(value);
            visuals.menu_corner_radius = radius(value);
        }
        if let Some(text) = self.text {
            let widgets = &mut visuals.widgets;
            for widget in [
                &mut widgets.noninteractive,
                &mut widgets.inactive,
                &mut widgets.hovered,
                &mut widgets.active,
                &mut widgets.open,
            ] {
                widget.fg_stroke.color = text;
            }
        }
        if let Some(accent) = self.accent {
            let [r, g, b, _] = accent.to_srgba_unmultiplied();
            visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(r, g, b, 110);
            visuals.selection.stroke.color = self.text.unwrap_or_else(|| visuals.text_color());
            visuals.hyperlink_color = accent;
            visuals.slider_trailing_fill = true;
            visuals.text_cursor.stroke.color = accent;
        }
        let widgets = &mut visuals.widgets;
        for (control, widget) in [
            (self.button, &mut widgets.inactive),
            (self.button_hover, &mut widgets.hovered),
            (self.button_active, &mut widgets.active),
        ] {
            if let Some(fill) = control.background {
                widget.bg_fill = fill;
                widget.weak_bg_fill = fill;
            }
            if let Some(color) = control.color {
                widget.fg_stroke.color = color;
            }
            widget.bg_stroke = control.border.over(widget.bg_stroke);
            if let Some(value) = control.radius.or(self.button.radius) {
                widget.corner_radius = radius(value);
            }
        }
        if let Some(value) = self.button.radius {
            widgets.noninteractive.corner_radius = radius(value);
            widgets.open.corner_radius = radius(value);
        }
        // The title bars of windows are painted with the "open" widget fill.
        if let Some(fill) = self.node_title.or(self.toolbar) {
            widgets.open.weak_bg_fill = fill;
        }
        if let Some(fill) = self.input {
            visuals.extreme_bg_color = fill;
        }
        visuals.error_fg_color = self.error;
    }

    /// The frame of a node on the canvas.
    pub fn node_frame(&self, style: &Style) -> Frame {
        let mut frame = Frame::window(style);
        if let Some(fill) = self.node {
            frame = frame.fill(fill);
        }
        if let Some(value) = self.node_radius {
            frame = frame.corner_radius(radius(value));
        }
        let stroke = self.node_border.over(frame.stroke);
        frame.stroke(stroke)
    }

    /// The frame of a node's title bar.
    pub fn header_frame(&self, style: &Style) -> Frame {
        let frame = self.node_frame(style).shadow(Shadow::NONE);
        match self.node_title {
            Some(fill) => frame.fill(fill),
            None => frame,
        }
    }

    pub fn canvas_frame(&self, style: &Style) -> Frame {
        let frame = Frame::canvas(style);
        match self.canvas {
            Some(fill) => frame.fill(fill),
            None => frame,
        }
    }
}

fn id() -> egui::Id {
    egui::Id::unique("zs-theme")
}

/// Largest font file that is read.
const MAX_FONT_BYTES: u64 = 32 * 1024 * 1024;

/// The font files in effect, so that typing in the editor does not read them
/// again for every key.
#[derive(Clone, PartialEq)]
struct LoadedFonts(Option<PathBuf>, Option<PathBuf>);

/// Where a `font-file` value points: next to the themes unless it is absolute.
fn font_location(value: &str, base: &Path) -> PathBuf {
    let path = Path::new(value);
    if path.is_absolute() {
        path.to_owned()
    } else {
        base.join(path)
    }
}

fn read_font(path: &Path) -> Result<Vec<u8>, String> {
    let size = std::fs::metadata(path)
        .map_err(|err| format!("font {}: {err}", path.display()))?
        .len();
    if size > MAX_FONT_BYTES {
        return Err(format!("font {}: larger than 32 MB", path.display()));
    }
    std::fs::read(path).map_err(|err| format!("font {}: {err}", path.display()))
}

/// Puts the sheet's fonts in front of the built-in ones, which stay as the
/// fallback for characters the file lacks. Returns what could not be loaded.
fn install_fonts(ctx: &egui::Context, theme: &Theme, base: &Path) -> Vec<String> {
    let wanted = LoadedFonts(
        theme.font.as_deref().map(|f| font_location(f, base)),
        theme.mono_font.as_deref().map(|f| font_location(f, base)),
    );
    let previous: Option<LoadedFonts> = ctx.data(|data| data.get_temp(fonts_id()));
    let nothing = LoadedFonts(None, None);
    if previous.as_ref().unwrap_or(&nothing) == &wanted {
        return Vec::new();
    }
    let mut problems = Vec::new();
    let mut definitions = egui::FontDefinitions::default();
    let mut loaded = LoadedFonts(None, None);
    for (path, family, name, slot) in [
        (
            &wanted.0,
            egui::FontFamily::Proportional,
            "theme-font",
            &mut loaded.0,
        ),
        (
            &wanted.1,
            egui::FontFamily::Monospace,
            "theme-mono-font",
            &mut loaded.1,
        ),
    ] {
        let Some(path) = path else {
            continue;
        };
        match read_font(path) {
            Ok(bytes) => {
                definitions
                    .font_data
                    .insert(name.to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
                definitions
                    .families
                    .entry(family)
                    .or_default()
                    .insert(0, name.to_owned());
                *slot = Some(path.clone());
            }
            Err(problem) => problems.push(problem),
        }
    }
    ctx.set_fonts(definitions);
    // A file that failed is tried again the next time the theme is installed.
    ctx.data_mut(|data| data.insert_temp(fonts_id(), loaded));
    problems
}

fn fonts_id() -> egui::Id {
    egui::Id::unique("zs-theme-fonts")
}

/// Makes `theme` the look of the whole window. Relative font files are looked
/// for in `base`. Returns what went wrong with the fonts, if anything.
pub fn install(ctx: &egui::Context, theme: Theme, animations: bool, base: &Path) -> Vec<String> {
    let problems = install_fonts(ctx, &theme, base);
    ctx.set_theme(match theme.scheme {
        Scheme::System => ThemePreference::System,
        Scheme::Dark => ThemePreference::Dark,
        Scheme::Light => ThemePreference::Light,
    });
    for (base, visuals) in [
        (egui::Theme::Dark, Visuals::dark()),
        (egui::Theme::Light, Visuals::light()),
    ] {
        let mut style = Style {
            visuals,
            ..Style::default()
        };
        theme.apply_to(&mut style);
        if !animations {
            style.animation_time = 0.0;
            style.scroll_animation = egui::style::ScrollAnimation::none();
        }
        ctx.set_style_of(base, style);
    }
    ctx.data_mut(|data| data.insert_temp(id(), Arc::new(theme)));
    ctx.request_repaint();
    problems
}

/// The installed theme, for widgets that paint with their own colours.
pub fn current(ctx: &egui::Context) -> Arc<Theme> {
    ctx.data(|data| data.get_temp(id())).unwrap_or_default()
}

#[cfg(test)]
mod font_tests {
    use super::*;

    #[test]
    fn relative_font_files_are_looked_for_next_to_the_themes() {
        let base = Path::new("/themes");
        assert_eq!(font_location("A.ttf", base), Path::new("/themes/A.ttf"));
        assert_eq!(font_location("/x/A.ttf", base), Path::new("/x/A.ttf"));
    }

    #[test]
    fn a_missing_font_is_reported_and_the_defaults_stay() {
        let ctx = egui::Context::default();
        let (theme, _) = parse("window { font-file: \"nowhere.ttf\"; }");
        let problems = install(&ctx, theme, false, Path::new("/nonexistent-themes"));
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("nowhere.ttf"));
    }

    #[test]
    fn a_font_file_is_loaded_once_for_the_same_sheet() {
        let directory = std::env::temp_dir().join(format!("zs-common-font-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        // The built-in fonts of egui are real font files; use one as the user's.
        let defaults = egui::FontDefinitions::default();
        let (_, data) = defaults.font_data.iter().next().expect("a default font");
        std::fs::write(directory.join("Mine.ttf"), (*data.font).as_ref()).unwrap();
        let ctx = egui::Context::default();
        let (theme, _) = parse("window { font-file: Mine.ttf; } code { font-file: Mine.ttf; }");
        assert_eq!(
            install(&ctx, theme.clone(), false, &directory),
            Vec::<String>::new()
        );
        let loaded: Option<LoadedFonts> = ctx.data(|data| data.get_temp(fonts_id()));
        assert!(loaded.is_some_and(|l| l.0.is_some() && l.1.is_some()));
        let _ = std::fs::remove_dir_all(directory);
    }
}
