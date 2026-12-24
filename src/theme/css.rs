//! Reads the subset of CSS that themes are written in.
//!
//! Rules, selector lists, comments and `var(--name)` work as in CSS. Anything
//! unknown is reported with its line and skipped, so one typing mistake does
//! not throw the whole sheet away.

use std::collections::HashMap;

use egui::Color32;

use super::{Border, Control, Scheme, Theme};

/// How deep a variable may refer to other variables.
const MAX_VARIABLE_DEPTH: usize = 16;

/// Something in the sheet that was skipped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// Line number, from 1.
    pub line: usize,
    pub message: String,
}

struct Declaration {
    line: usize,
    selector: String,
    property: String,
    value: String,
}

/// Replaces comments with spaces, keeping the line numbers.
fn strip_comments(text: &str, problems: &mut Vec<Diagnostic>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut line = 1;
    let mut open_since = None;
    while let Some(c) = chars.next() {
        if c == '\n' {
            line += 1;
            out.push(c);
        } else if open_since.is_some() {
            if c == '*' && chars.peek() == Some(&'/') {
                chars.next();
                open_since = None;
                out.push(' ');
            }
        } else if c == '/' && chars.peek() == Some(&'*') {
            chars.next();
            open_since = Some(line);
        } else {
            out.push(c);
        }
    }
    if let Some(line) = open_since {
        problems.push(Diagnostic {
            line,
            message: "comment is never closed".to_owned(),
        });
    }
    out
}

/// Splits the sheet into one entry per selector and property.
fn declarations(text: &str, problems: &mut Vec<Diagnostic>) -> Vec<Declaration> {
    let mut found = Vec::new();
    let mut selectors: Option<Vec<String>> = None;
    let mut buffer = String::new();
    let (mut line, mut start) = (1, 1);
    let mut report = |line: usize, message: &str| {
        problems.push(Diagnostic {
            line,
            message: message.to_owned(),
        });
    };
    // The last declaration of a block may leave out its semicolon.
    let finish = |buffer: &mut String,
                  selectors: &[String],
                  start: usize,
                  found: &mut Vec<Declaration>|
     -> bool {
        let text = std::mem::take(buffer);
        if text.trim().is_empty() {
            return true;
        }
        let Some((property, value)) = text.split_once(':') else {
            return false;
        };
        for selector in selectors {
            found.push(Declaration {
                line: start,
                selector: selector.clone(),
                property: property.trim().to_owned(),
                value: value.trim().to_owned(),
            });
        }
        true
    };
    for c in text.chars() {
        if c == '\n' {
            line += 1;
        }
        if buffer.trim().is_empty() && !c.is_whitespace() {
            start = line;
        }
        match c {
            '{' if selectors.is_none() => {
                selectors = Some(
                    std::mem::take(&mut buffer)
                        .split(',')
                        .map(|s| s.trim().to_ascii_lowercase())
                        .filter(|s| !s.is_empty())
                        .collect(),
                );
            }
            '{' => report(line, "'{' inside a rule; is a '}' missing?"),
            '}' => match selectors.take() {
                Some(names) => {
                    if !finish(&mut buffer, &names, start, &mut found) {
                        report(start, "expected 'property: value'");
                    }
                }
                None => {
                    report(line, "'}' without a rule");
                    buffer.clear();
                }
            },
            ';' => match &selectors {
                Some(names) => {
                    if !finish(&mut buffer, names, start, &mut found) {
                        report(start, "expected 'property: value'");
                    }
                }
                None => {
                    report(line, "declaration outside of a rule");
                    buffer.clear();
                }
            },
            _ => buffer.push(c),
        }
    }
    if selectors.is_some() || !buffer.trim().is_empty() {
        report(start, "rule is never closed with '}'");
    }
    found
}

/// Replaces every `var(--name)` or `var(--name, fallback)`.
fn resolve(value: &str, variables: &HashMap<String, String>, depth: usize) -> Option<String> {
    let Some(at) = value.find("var(") else {
        return Some(value.to_owned());
    };
    if depth >= MAX_VARIABLE_DEPTH {
        return None;
    }
    let inside = &value[at + 4..];
    let mut open = 1;
    let end = inside.char_indices().find_map(|(index, c)| {
        match c {
            '(' => open += 1,
            ')' => open -= 1,
            _ => {}
        }
        (open == 0).then_some(index)
    })?;
    let (name, fallback) = match inside[..end].split_once(',') {
        Some((name, fallback)) => (name.trim(), Some(fallback.trim())),
        None => (inside[..end].trim(), None),
    };
    let replacement = variables.get(name).map(String::as_str).or(fallback)?;
    let replacement = resolve(replacement, variables, depth + 1)?;
    let rest = resolve(&inside[end + 1..], variables, depth + 1)?;
    Some(format!("{}{replacement}{rest}", &value[..at]))
}

/// `#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb()`, `rgba()` and a few names.
pub fn color(text: &str) -> Option<Color32> {
    let text = text.trim().to_ascii_lowercase();
    if let Some(hex) = text.strip_prefix('#') {
        if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let digit = |at: usize| u8::from_str_radix(&hex[at..=at], 16).ok();
        let pair = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
        return match hex.len() {
            3 => Some(Color32::from_rgb(
                digit(0)? * 17,
                digit(1)? * 17,
                digit(2)? * 17,
            )),
            6 => Some(Color32::from_rgb(pair(0)?, pair(2)?, pair(4)?)),
            8 => Some(Color32::from_rgba_unmultiplied(
                pair(0)?,
                pair(2)?,
                pair(4)?,
                pair(6)?,
            )),
            _ => None,
        };
    }
    if let Some(inside) = text
        .strip_prefix("rgba(")
        .or_else(|| text.strip_prefix("rgb("))
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let parts: Vec<&str> = inside.split(',').map(str::trim).collect();
        let channel = |part: &str| part.parse::<u8>().ok();
        let alpha = match parts.get(3) {
            Some(part) => {
                let value: f32 = part.parse().ok()?;
                (value.clamp(0.0, 1.0) * 255.0).round() as u8
            }
            None => 255,
        };
        if !(3..=4).contains(&parts.len()) {
            return None;
        }
        return Some(Color32::from_rgba_unmultiplied(
            channel(parts[0])?,
            channel(parts[1])?,
            channel(parts[2])?,
            alpha,
        ));
    }
    match text.as_str() {
        "transparent" => Some(Color32::TRANSPARENT),
        "black" => Some(Color32::BLACK),
        "white" => Some(Color32::WHITE),
        "gray" | "grey" => Some(Color32::from_gray(128)),
        "red" => Some(Color32::from_rgb(255, 0, 0)),
        "green" => Some(Color32::from_rgb(0, 128, 0)),
        "blue" => Some(Color32::from_rgb(0, 0, 255)),
        "yellow" => Some(Color32::from_rgb(255, 255, 0)),
        "orange" => Some(Color32::from_rgb(255, 165, 0)),
        _ => None,
    }
}

/// A non-negative number with an optional `px`.
fn length(text: &str) -> Option<f32> {
    let text = text.trim();
    let number: f32 = text
        .strip_suffix("px")
        .unwrap_or(text)
        .trim()
        .parse()
        .ok()?;
    (number.is_finite() && number >= 0.0).then_some(number)
}

/// Why a declaration was not used.
enum Skip {
    Selector,
    Property,
    Value,
}

fn set_color(slot: &mut Option<Color32>, value: &str) -> Result<(), Skip> {
    *slot = Some(color(value).ok_or(Skip::Value)?);
    Ok(())
}

fn set_plain(slot: &mut Color32, value: &str) -> Result<(), Skip> {
    *slot = color(value).ok_or(Skip::Value)?;
    Ok(())
}

/// A font file: `"Name.ttf"`, `'Name.ttf'`, `url("Name.ttf")` or a bare path.
fn set_font(slot: &mut Option<String>, value: &str) -> Result<(), Skip> {
    let value = value.trim();
    let inner = value
        .strip_prefix("url(")
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or(value)
        .trim();
    let path = inner
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .or_else(|| {
            inner
                .strip_prefix('\'')
                .and_then(|rest| rest.strip_suffix('\''))
        })
        .unwrap_or(inner)
        .trim();
    if path.is_empty() {
        return Err(Skip::Value);
    }
    *slot = Some(path.to_owned());
    Ok(())
}

fn set_length(slot: &mut Option<f32>, value: &str, range: (f32, f32)) -> Result<(), Skip> {
    let number = length(value).ok_or(Skip::Value)?;
    *slot = Some(number.clamp(range.0, range.1));
    Ok(())
}

/// `border`, `border-width` and `border-color`.
fn set_border(border: &mut Border, property: &str, value: &str) -> Result<(), Skip> {
    match property {
        "border-color" => set_color(&mut border.color, value),
        "border-width" => set_length(&mut border.width, value, (0.0, 16.0)),
        "border" if value == "none" => {
            border.width = Some(0.0);
            Ok(())
        }
        "border" => {
            let (width, rest) = value.split_once(char::is_whitespace).ok_or(Skip::Value)?;
            set_length(&mut border.width, width, (0.0, 16.0))?;
            let rest = rest.trim();
            let rest = rest.strip_prefix("solid").unwrap_or(rest);
            set_color(&mut border.color, rest)
        }
        _ => Err(Skip::Property),
    }
}

fn control(slot: &mut Control, property: &str, value: &str) -> Result<(), Skip> {
    match property {
        "background" | "background-color" => set_color(&mut slot.background, value),
        "color" => set_color(&mut slot.color, value),
        "border-radius" => set_length(&mut slot.radius, value, (0.0, 64.0)),
        _ => set_border(&mut slot.border, property, value),
    }
}

fn apply(theme: &mut Theme, selector: &str, property: &str, value: &str) -> Result<(), Skip> {
    let background = matches!(property, "background" | "background-color");
    match selector {
        ":root" | "window" => match property {
            "color-scheme" => {
                theme.scheme = match value {
                    "dark" => Scheme::Dark,
                    "light" => Scheme::Light,
                    "system" | "light dark" | "dark light" => Scheme::System,
                    _ => return Err(Skip::Value),
                };
                Ok(())
            }
            "accent-color" => set_color(&mut theme.accent, value),
            _ if background => set_color(&mut theme.background, value),
            "color" => set_color(&mut theme.text, value),
            "font-size" => set_length(&mut theme.font_size, value, (8.0, 32.0)),
            "font-file" => set_font(&mut theme.font, value),
            "border-radius" => set_length(&mut theme.window_radius, value, (0.0, 64.0)),
            _ => set_border(&mut theme.window_border, property, value),
        },
        "code" if property == "font-file" => set_font(&mut theme.mono_font, value),
        "toolbar" if background => set_color(&mut theme.toolbar, value),
        "button" => control(&mut theme.button, property, value),
        "button:hover" => control(&mut theme.button_hover, property, value),
        "button:active" => control(&mut theme.button_active, property, value),
        "input" if background => set_color(&mut theme.input, value),
        "canvas" if background => set_color(&mut theme.canvas, value),
        "grid" if property == "color" => set_color(&mut theme.grid, value),
        "grid.major" if property == "color" => set_color(&mut theme.grid_major, value),
        "node" => match property {
            _ if background => set_color(&mut theme.node, value),
            "border-radius" => set_length(&mut theme.node_radius, value, (0.0, 64.0)),
            _ => set_border(&mut theme.node_border, property, value),
        },
        "node-title" if background => set_color(&mut theme.node_title, value),
        "node:selected" if property == "border-color" => set_plain(&mut theme.selection, value),
        "wire" if property == "width" => set_length(&mut theme.wire_width, value, (0.5, 16.0)),
        "pin" if property == "width" => set_length(&mut theme.pin_size, value, (4.0, 32.0)),
        "pin.audio" | "pin.float" | "pin.bool" => {
            let pin = match selector {
                "pin.audio" => &mut theme.audio,
                "pin.float" => &mut theme.float,
                _ => &mut theme.boolean,
            };
            match property {
                _ if background => set_plain(&mut pin.fill, value),
                "border-color" => set_plain(&mut pin.rim, value),
                _ => Err(Skip::Property),
            }
        }
        "pin.db" | "pin.mute" => {
            let pin = if selector == "pin.db" {
                &mut theme.db
            } else {
                &mut theme.mute
            };
            let paint = |slot: &mut Option<Color32>| {
                let mut plain = Color32::TRANSPARENT;
                set_plain(&mut plain, value)?;
                *slot = Some(plain);
                Ok(())
            };
            match property {
                _ if background => paint(&mut pin.fill),
                "border-color" => paint(&mut pin.rim),
                _ => Err(Skip::Property),
            }
        }
        "meter" => match property {
            "color" => set_plain(&mut theme.meter, value),
            _ if background => set_color(&mut theme.meter_background, value),
            _ => Err(Skip::Property),
        },
        "meter.clip" if property == "color" => set_plain(&mut theme.meter_clip, value),
        "error" if property == "color" => set_plain(&mut theme.error, value),
        "toolbar" | "input" | "canvas" | "grid" | "grid.major" | "node-title" | "node:selected"
        | "wire" | "pin" | "meter.clip" | "error" | "code" => Err(Skip::Property),
        _ => Err(Skip::Selector),
    }
}

/// Reads a sheet. Whatever can be understood is applied.
pub fn parse(text: &str) -> (Theme, Vec<Diagnostic>) {
    let mut problems = Vec::new();
    let text = strip_comments(text, &mut problems);
    let declarations = declarations(&text, &mut problems);
    // As in CSS, a variable may be used above the line that defines it.
    let variables: HashMap<String, String> = declarations
        .iter()
        .filter(|d| d.property.starts_with("--"))
        .map(|d| (d.property.clone(), d.value.clone()))
        .collect();
    let mut theme = Theme::default();
    for d in declarations {
        if d.property.starts_with("--") {
            continue;
        }
        let Some(value) = resolve(&d.value, &variables, 0) else {
            problems.push(Diagnostic {
                line: d.line,
                message: format!("unknown or circular variable in '{}'", d.value),
            });
            continue;
        };
        let property = d.property.to_ascii_lowercase();
        if let Err(skip) = apply(&mut theme, &d.selector, &property, &value) {
            let message = match skip {
                Skip::Selector => format!("unknown selector '{}'", d.selector),
                Skip::Property => format!("'{}' has no property '{property}'", d.selector),
                Skip::Value => format!("'{value}' is not a value of '{property}'"),
            };
            problems.push(Diagnostic {
                line: d.line,
                message,
            });
        }
    }
    problems.sort_by_key(|p| p.line);
    problems.dedup();
    (theme, problems)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_db_and_mute_pins_override_only_what_they_set() {
        let (theme, problems) = parse(
            "pin.float { background: #111111; border-color: #222222; }\n\
             pin.db { background: #333333; }\n\
             pin.mute { border-color: #444444; }",
        );
        assert_eq!(problems, []);
        let base = theme.float;
        let db = theme.db.over(base);
        assert_eq!(db.fill, Color32::from_rgb(0x33, 0x33, 0x33));
        assert_eq!(db.rim, Color32::from_rgb(0x22, 0x22, 0x22));
        let mute = theme.mute.over(theme.boolean);
        assert_eq!(mute.fill, theme.boolean.fill);
        assert_eq!(mute.rim, Color32::from_rgb(0x44, 0x44, 0x44));
        let (_, bad) = parse("pin.db { width: 3px; }");
        assert_eq!(bad.len(), 1);
    }

    #[test]
    fn font_files_may_be_quoted_or_urls() {
        for value in [
            "\"Fonts/My Font.ttf\"",
            "'Fonts/My Font.ttf'",
            "url(\"Fonts/My Font.ttf\")",
            "url(Fonts/My Font.ttf)",
            "Fonts/My Font.ttf",
        ] {
            let (theme, problems) = parse(&format!("window {{ font-file: {value}; }}"));
            assert_eq!(problems, [], "{value}");
            assert_eq!(theme.font.as_deref(), Some("Fonts/My Font.ttf"), "{value}");
        }
        let (theme, problems) = parse("code { font-file: C:\\fonts\\Mono.otf; }");
        assert_eq!(problems, []);
        assert_eq!(theme.mono_font.as_deref(), Some("C:\\fonts\\Mono.otf"));
        assert_eq!(parse("window { font-file: \"\"; }").1.len(), 1);
        assert_eq!(parse("code { color: red; }").1.len(), 1);
    }

    #[test]
    fn rules_variables_and_comments_work() {
        let (theme, problems) = parse(
            "/* mine */\n\
             node, canvas { background: var(--dark); }\n\
             :root { color-scheme: dark; --dark: var(--base); --base: #102030 }\n\
             node { border: 2px solid rgb(1, 2, 3); border-radius: 9px; }\n\
             pin.audio { background: #f00; }\n\
             wire { width: 3px }",
        );
        assert_eq!(problems, []);
        let dark = Color32::from_rgb(0x10, 0x20, 0x30);
        assert_eq!(theme.scheme, Scheme::Dark);
        assert_eq!((theme.node, theme.canvas), (Some(dark), Some(dark)));
        assert_eq!(theme.node_border.width, Some(2.0));
        assert_eq!(theme.node_border.color, Some(Color32::from_rgb(1, 2, 3)));
        assert_eq!(theme.node_radius, Some(9.0));
        assert_eq!(theme.audio.fill, Color32::from_rgb(255, 0, 0));
        assert_eq!(theme.wire_width, Some(3.0));
    }

    #[test]
    fn mistakes_are_reported_by_line_and_the_rest_applies() {
        let (theme, problems) = parse(
            "window {\n  background: nope;\n  color: #fff;\n}\n\
             nodes { background: #000; }\n\
             grid { width: 1px; }\n\
             node { background: var(--missing); }",
        );
        assert_eq!(theme.text, Some(Color32::WHITE));
        assert_eq!(theme.background, None);
        let lines: Vec<usize> = problems.iter().map(|p| p.line).collect();
        assert_eq!(lines, [2, 5, 6, 7]);
    }

    #[test]
    fn broken_input_does_not_panic() {
        for text in [
            "{",
            "}",
            "a {",
            "/*",
            "node { x }",
            "color: red;",
            "#é",
            "node{background:#ééé}",
            ":root{--a:var(--a)} node{background:var(--a)}",
            "node{background:var(}",
        ] {
            let (_, problems) = parse(text);
            assert!(!problems.is_empty(), "{text}");
        }
    }

    #[test]
    fn colour_forms() {
        assert_eq!(color("#abc"), Some(Color32::from_rgb(0xaa, 0xbb, 0xcc)));
        assert_eq!(
            color("rgba(10, 20, 30, 0.5)"),
            Some(Color32::from_rgba_unmultiplied(10, 20, 30, 128))
        );
        assert_eq!(color("rgb(1,2)"), None);
        assert_eq!(color("#12345"), None);
    }
}
