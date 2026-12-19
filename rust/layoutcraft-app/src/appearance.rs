//! The colours of the application window (View > UI color mode, and File > Options): dark, light or what the system asks for. The drawing keeps its own
//! colours; its themes are Design > Themes. The choice is remembered next to the list of opened stencils.
//! Every colour of the interface is named here: neutral greys and one accent (`Chrome`), and the marks drawn over the page (`mark`).
use super::LayoutCraftApp;
use eframe::egui::{self, Color32, ThemePreference};
#[cfg(test)]
use std::path::Path;

/// The choices, as (stored name, shown name, preference).
pub(super) const PALETTES: [(&str, &str, ThemePreference); 3] =
    [("system", "System", ThemePreference::System), ("light", "Light", ThemePreference::Light), ("dark", "Dark", ThemePreference::Dark)];

/// The colours of one palette.
#[derive(Debug, Clone, Copy)]
pub(super) struct Chrome {
    /// The line colour of the ribbon icons, as an SVG colour.
    pub icon: &'static str,
    /// Panels, the ribbon and the title bar; menus and windows over them.
    pub panel: Color32,
    pub window: Color32,
    /// A button at rest, under the pointer and pressed (also the one with the keyboard focus).
    pub control: Color32,
    pub control_hover: Color32,
    pub control_pressed: Color32,
    /// Text boxes.
    pub input: Color32,
    pub separator: Color32,
    pub text: Color32,
    pub strong_text: Color32,
    /// The one accent: the chosen tab, focus and links; and the fill behind what is selected, with the accent as its text.
    pub accent: Color32,
    pub accent_fill: Color32,
    /// The area around the page, and the text on it.
    pub canvas: Color32,
    pub canvas_text: Color32,
    /// The ruler bands and their marks and numbers.
    pub ruler: Color32,
    pub ruler_ink: Color32,
    /// Notices (unsaved changes, the picked shape) and problems (a missing font), as text on a panel.
    pub warning: Color32,
    pub error: Color32,
}

const DARK: Chrome = Chrome {
    icon: "#e6e6e6",
    panel: Color32::from_gray(33),
    window: Color32::from_gray(41),
    control: Color32::from_gray(50),
    control_hover: Color32::from_gray(64),
    control_pressed: Color32::from_gray(74),
    input: Color32::from_gray(22),
    separator: Color32::from_gray(66),
    text: Color32::from_gray(214),
    strong_text: Color32::WHITE,
    accent: Color32::from_rgb(150, 190, 255),
    accent_fill: Color32::from_rgb(38, 66, 112),
    canvas: Color32::from_gray(25),
    canvas_text: Color32::from_gray(180),
    ruler: Color32::from_gray(46),
    ruler_ink: Color32::from_gray(220),
    warning: Color32::from_rgb(255, 196, 0),
    error: Color32::from_rgb(255, 110, 110),
};

const LIGHT: Chrome = Chrome {
    icon: "#222222",
    panel: Color32::from_gray(246),
    window: Color32::WHITE,
    control: Color32::from_gray(234),
    control_hover: Color32::from_gray(223),
    control_pressed: Color32::from_gray(210),
    input: Color32::WHITE,
    separator: Color32::from_gray(212),
    text: Color32::from_gray(40),
    strong_text: Color32::BLACK,
    accent: Color32::from_rgb(24, 80, 166),
    accent_fill: Color32::from_rgb(214, 229, 250),
    canvas: Color32::from_gray(207),
    canvas_text: Color32::from_gray(40),
    ruler: Color32::from_gray(234),
    ruler_ink: Color32::from_gray(40),
    warning: Color32::from_rgb(125, 80, 0),
    error: Color32::from_rgb(165, 20, 20),
};

/// Colours drawn over the page or over a picture. They lie on the drawing's own colours (mostly white), so both palettes share them.
pub(super) mod mark {
    use eframe::egui::Color32;

    /// The outline of the selected shape, and of its handle stems.
    pub const SELECTED: Color32 = Color32::from_rgb(255, 196, 0);
    /// The inside and the rim of a round handle.
    pub const HANDLE: Color32 = Color32::from_rgb(255, 246, 210);
    pub const HANDLE_RIM: Color32 = Color32::from_rgb(90, 70, 0);
    /// Further selected shapes, and a connector being drawn.
    pub const ALSO_SELECTED: Color32 = Color32::from_rgb(255, 140, 0);
    /// Snap guides, and the connection point under the pointer.
    pub const SNAP: Color32 = Color32::from_rgb(255, 120, 0);
    /// The lasso and the rubber band, with the band's see-through inside.
    pub const BAND: Color32 = Color32::from_rgb(0, 160, 255);
    pub fn band_fill() -> Color32 {
        Color32::from_rgba_unmultiplied(0, 160, 255, 28)
    }
    /// Connection points of shapes while a connector is drawn, and while they are edited.
    pub const SITE: Color32 = Color32::from_rgb(0, 120, 215);
    pub const POINT: Color32 = Color32::from_rgb(0, 100, 190);
    pub const HOT_ARROW: Color32 = Color32::from_rgb(200, 80, 0);
    /// Guides of the page.
    pub const GUIDE: Color32 = Color32::from_rgb(20, 110, 220);
    /// Page breaks: where the printer cuts the page into sheets.
    pub const BREAK: Color32 = Color32::from_rgb(190, 40, 50);
    pub fn grid() -> Color32 {
        Color32::from_rgba_unmultiplied(120, 150, 190, 90)
    }
    /// The frame drawn round a container that a dragged shape would join: dark enough against the white page.
    pub const CONTAINER: Color32 = Color32::from_rgb(0, 110, 60);
    /// The marks across equal gaps: a darker orange than the snap guides, readable on white.
    pub const SPACING: Color32 = Color32::from_rgb(184, 80, 0);
    /// The paper under a shape's picture in the Shapes panel, so that dark line art shows in the dark palette too.
    pub const THUMB_PAPER: Color32 = Color32::WHITE;
    /// The close button of the window under the pointer.
    pub const CLOSE: Color32 = Color32::from_rgb(0xc4, 0x2b, 0x1c);
}

pub(super) fn chrome(dark: bool) -> Chrome {
    if dark {
        DARK
    } else {
        LIGHT
    }
}

/// The toolkit's styling of one palette.
pub(super) fn visuals(dark: bool) -> egui::Visuals {
    let c = chrome(dark);
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    let line = egui::Stroke::new(1.0, c.separator);
    v.panel_fill = c.panel;
    v.window_fill = c.window;
    v.window_stroke = line;
    v.extreme_bg_color = c.input;
    v.text_edit_bg_color = Some(c.input);
    v.hyperlink_color = c.accent;
    v.warn_fg_color = c.warning;
    v.error_fg_color = c.error;
    v.selection.bg_fill = c.accent_fill;
    v.selection.stroke = egui::Stroke::new(1.0, c.accent);
    v.widgets.noninteractive.bg_fill = c.panel;
    v.widgets.noninteractive.weak_bg_fill = c.panel;
    v.widgets.noninteractive.bg_stroke = line;
    v.widgets.noninteractive.fg_stroke.color = c.text;
    for (widget, fill, text, edge) in [
        (&mut v.widgets.inactive, c.control, c.text, egui::Stroke::NONE),
        (&mut v.widgets.hovered, c.control_hover, c.strong_text, line),
        // the accent edge marks the control with the keyboard focus by its outline, not only by its shade
        (&mut v.widgets.active, c.control_pressed, c.strong_text, egui::Stroke::new(1.0, c.accent)),
        (&mut v.widgets.open, c.control_hover, c.strong_text, line),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.fg_stroke.color = text;
        widget.bg_stroke = edge;
    }
    v
}

pub(super) fn shown_name(preference: ThemePreference) -> &'static str {
    PALETTES.iter().find(|(_, _, p)| *p == preference).map_or("System", |(_, name, _)| name)
}

/// The name stored in `appearance.txt` for a colour mode.
pub(super) fn stored_name(preference: ThemePreference) -> &'static str {
    PALETTES.iter().find(|(_, _, p)| *p == preference).map_or("system", |(stored, _, _)| *stored)
}

/// The preference stored in `file`; the system's when there is none or it says something else.
#[cfg(test)]
fn read_preference(file: &Path) -> ThemePreference {
    parse_preference(&std::fs::read_to_string(file).unwrap_or_default())
}

fn parse_preference(text: &str) -> ThemePreference {
    PALETTES.iter().find(|(stored, _, _)| *stored == text.trim()).map_or(ThemePreference::System, |(_, _, p)| *p)
}

#[cfg(test)]
fn write_preference(file: &Path, preference: ThemePreference) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let stored = PALETTES.iter().find(|(_, _, p)| *p == preference).map_or("system", |(stored, _, _)| stored);
    craft_atomic::atomic_write(file, stored.as_bytes())
}

/// "System" on a system that does not say what it wants is light (the toolkit's own choice would be dark).
fn light_unless_told(ctx: &egui::Context) {
    ctx.options_mut(|options| options.fallback_theme = egui::Theme::Light);
}

/// Use the palette chosen last time.
pub(super) fn restore(ctx: &egui::Context) {
    light_unless_told(ctx);
    ctx.set_visuals_of(egui::Theme::Dark, visuals(true));
    ctx.set_visuals_of(egui::Theme::Light, visuals(false));
    // here the window system does not report the desktop's choice, so it is asked for, without holding up the start
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            if super::system_theme::prefers_dark() {
                ctx.options_mut(|options| options.fallback_theme = egui::Theme::Dark);
                ctx.request_repaint();
            }
        });
    }
    if let Some(text) = super::settings::read_text("appearance.txt") {
        ctx.set_theme(parse_preference(&text));
    }
}

impl LayoutCraftApp {
    /// The UI color mode choice in the View tab.
    pub(super) fn ribbon_palette(&mut self, ui: &mut egui::Ui) {
        let current = ui.ctx().options(|options| options.theme_preference);
        let mut chosen = current;
        let response = egui::ComboBox::from_id_salt("palette").selected_text(format!("UI color mode: {}", shown_name(current))).show_ui(ui, |ui| {
            for (_, name, preference) in PALETTES {
                ui.selectable_value(&mut chosen, preference, name);
            }
        });
        response.response.on_hover_text("UI color mode: colours of the application window (the drawing keeps its own); System follows the operating system, and is light when it does not say");
        if chosen != current {
            ui.ctx().set_theme(chosen);
            let stored = stored_name(chosen);
            self.status = match super::settings::write_text("appearance.txt", stored) {
                Ok(()) => format!("UI color mode: {}", shown_name(chosen)),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    format!("UI color mode: {} (it will not be remembered: no settings folder)", shown_name(chosen))
                }
                Err(error) => format!("UI color mode: {} (it could not be saved: {error})", shown_name(chosen)),
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_system_that_says_nothing_gets_the_light_palette() {
        let ctx = egui::Context::default();
        light_unless_told(&ctx);
        assert_eq!(ctx.theme(), egui::Theme::Light);
    }

    /// The contrast ratio of two opaque colours (WCAG relative luminance).
    fn contrast(a: Color32, b: Color32) -> f64 {
        let luminance = |c: Color32| {
            let channel = |v: u8| {
                let v = f64::from(v) / 255.0;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
        };
        let (high, low) = (luminance(a).max(luminance(b)), luminance(a).min(luminance(b)));
        (high + 0.05) / (low + 0.05)
    }

    /// Both palettes: text at least 4.5:1 and icons at least 3:1 against what they lie on.
    #[test]
    fn text_and_icons_are_readable_in_both_palettes() {
        for dark in [true, false] {
            let (colours, look) = (chrome(dark), visuals(dark));
            let panel = look.panel_fill;
            for text in [colours.warning, colours.error, colours.accent] {
                assert!(contrast(text, panel) >= 4.5, "dark {dark}: {text:?} on {panel:?}");
            }
            assert!(contrast(colours.canvas_text, colours.canvas) >= 4.5, "dark {dark}: canvas");
            assert!(contrast(colours.ruler_ink, colours.ruler) >= 4.5, "dark {dark}: ruler");
            for fill in [colours.panel, colours.window, colours.input] {
                assert!(contrast(colours.text, fill) >= 4.5, "dark {dark}: text on {fill:?}");
            }
            let icon = Color32::from_hex(colours.icon).unwrap();
            let w = &look.widgets;
            for state in [&w.inactive, &w.hovered, &w.active, &w.open] {
                assert!(contrast(state.fg_stroke.color, state.weak_bg_fill) >= 4.5, "dark {dark}: text on {:?}", state.weak_bg_fill);
                assert!(contrast(icon, state.weak_bg_fill) >= 3.0, "dark {dark}: icon on {:?}", state.weak_bg_fill);
            }
            assert!(contrast(icon, panel) >= 3.0, "dark {dark}: icon on the panel");
            let selected = look.selection;
            assert!(contrast(selected.stroke.color, selected.bg_fill) >= 4.5, "dark {dark}: selected text");
            assert!(contrast(icon, selected.bg_fill) >= 3.0, "dark {dark}: icon on a selected button");
        }
    }

    #[test]
    fn the_choice_is_remembered_and_anything_else_means_the_system() {
        let folder = std::env::temp_dir().join(format!("layoutcraft-palette-{}", std::process::id()));
        let file = folder.join("appearance.txt");
        assert_eq!(read_preference(&file), ThemePreference::System);
        for (_, _, preference) in PALETTES {
            write_preference(&file, preference).unwrap();
            assert_eq!(read_preference(&file), preference);
        }
        std::fs::write(&file, "ocean").unwrap();
        assert_eq!(read_preference(&file), ThemePreference::System);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
