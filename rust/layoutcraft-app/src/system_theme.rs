//! Whether a Linux or BSD desktop asks for dark windows. Windows and macOS tell the window toolkit themselves; here it does not
//! ask, so the app does: first the desktop portal's colour scheme, then the GTK theme settings.

/// The portal's `color-scheme`: 1 asks for dark, 2 for light, anything else says nothing. Then the GTK settings decide: the
/// `GTK_THEME` variable when set (it overrides the file), else `settings.ini`.
fn asks_for_dark(portal: Option<u32>, gtk_theme: Option<&str>, settings_ini: Option<&str>) -> bool {
    match portal {
        Some(1) => return true,
        Some(2) => return false,
        _ => {}
    }
    if let Some(name) = gtk_theme.filter(|name| !name.is_empty()) {
        return dark_name(name);
    }
    settings_ini.unwrap_or_default().lines().filter_map(|line| line.split_once('=')).any(|(key, value)| match key.trim() {
        "gtk-application-prefer-dark-theme" => matches!(value.trim(), "1" | "true"),
        "gtk-theme-name" => dark_name(value.trim()),
        _ => false,
    })
}

/// Theme names say it as a word of their own (`Adwaita:dark`, `Yaru-dark`, `Mint-Y-Dark-Aqua`).
fn dark_name(name: &str) -> bool {
    name.split(['-', ':', '_']).any(|word| word.eq_ignore_ascii_case("dark"))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn portal_color_scheme() -> Option<u32> {
    use zbus::zvariant::{OwnedValue, Value};
    let connection = zbus::blocking::Connection::session().ok()?;
    let call = |method: &str| {
        connection.call_method(
            Some("org.freedesktop.portal.Desktop"),
            "/org/freedesktop/portal/desktop",
            Some("org.freedesktop.portal.Settings"),
            method,
            &("org.freedesktop.appearance", "color-scheme"),
        )
    };
    // `Read` is the older method, and wraps the value in a second variant
    let reply = call("ReadOne").or_else(|_| call("Read")).ok()?;
    let mut value = Value::from(reply.body().deserialize::<OwnedValue>().ok()?);
    while let Value::Value(inner) = value {
        value = *inner;
    }
    match value {
        Value::U32(scheme) => Some(scheme),
        _ => None,
    }
}

/// Ask the desktop. It can take a moment (the portal may have to start), so call it off the drawing thread.
#[cfg(all(unix, not(target_os = "macos")))]
pub(super) fn prefers_dark() -> bool {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".config")));
    let settings = config.and_then(|config| std::fs::read_to_string(config.join("gtk-3.0/settings.ini")).ok());
    asks_for_dark(portal_color_scheme(), std::env::var("GTK_THEME").ok().as_deref(), settings.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_portal_wins_and_gtk_settings_decide_when_it_says_nothing() {
        let dark_file = "[Settings]\ngtk-application-prefer-dark-theme = 1\n";
        assert!(!asks_for_dark(None, None, None), "a desktop that says nothing gets light");
        assert!(asks_for_dark(Some(1), Some("Adwaita"), None));
        assert!(!asks_for_dark(Some(2), Some("Adwaita:dark"), Some(dark_file)));
        assert!(asks_for_dark(Some(0), Some("Adwaita:dark"), None));
        assert!(asks_for_dark(None, None, Some(dark_file)));
        assert!(asks_for_dark(None, None, Some("gtk-theme-name=Mint-Y-Dark-Aqua")));
        assert!(!asks_for_dark(None, Some("Adwaita"), Some(dark_file)), "GTK_THEME overrides the file");
        assert!(!asks_for_dark(None, None, Some("gtk-theme-name=Arc-Darker\ngtk-application-prefer-dark-theme=0")));
    }
}
