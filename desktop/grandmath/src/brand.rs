//! GrandMath's own look: colours, interface font and window icon (`GM-SHELL-8`). The files
//! come from `brand/`.

use std::borrow::Cow;
use std::sync::Arc;

use anyhow::{Context as _, Result};
use gpui::{App, BgraImage};
use settings::{
    FontFamilyName, ThemeAppearanceMode, ThemeName, ThemeSelection, ThemeSettingsContent,
};
use theme::ThemeRegistry;

const THEME: &[u8] = include_bytes!("../../../brand/theme/grandmath.json");
const LIGHT: &str = "GrandMath Light";
const DARK: &str = "GrandMath Dark";
const FONTS: [&[u8]; 4] = [
    include_bytes!("../../../brand/fonts/Lexend-Regular.ttf"),
    include_bytes!("../../../brand/fonts/Lexend-Medium.ttf"),
    include_bytes!("../../../brand/fonts/Lexend-SemiBold.ttf"),
    include_bytes!("../../../brand/fonts/Lexend-Bold.ttf"),
];

/// Adds the themes and fonts. Call it after Zed's own are loaded.
pub fn load(cx: &mut App) -> Result<()> {
    theme_settings::load_user_theme(&ThemeRegistry::global(cx), THEME)
        .context("the GrandMath theme has a mistake")?;
    cx.text_system()
        .add_fonts(FONTS.map(Cow::Borrowed).to_vec())?;
    theme_settings::reload_theme(cx);
    Ok(())
}

/// Makes the GrandMath look the default. A learner's own settings still win.
pub fn choose(defaults: &mut ThemeSettingsContent) {
    defaults.theme = Some(ThemeSelection::Dynamic {
        mode: ThemeAppearanceMode::System,
        light: ThemeName(LIGHT.into()),
        dark: ThemeName(DARK.into()),
    });
    defaults.ui_font_family = Some(FontFamilyName("Lexend".into()));
}

/// The icon for X11. macOS and Windows take it from the packaged app.
pub fn window_icon() -> Option<Arc<BgraImage>> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    const ICON: &[u8] =
        include_bytes!("../../../brand/zed-overlay/crates/zed/resources/app-icon.png");
    let icon = image::load_from_memory(ICON).ok()?;
    BgraImage::from_rgba(icon.into_rgba8()).ok().map(Arc::new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_theme_file_has_both_themes() {
        let family = theme_settings::deserialize_user_theme(THEME).unwrap();
        let names: Vec<_> = family.themes.iter().map(|theme| &theme.name).collect();
        assert_eq!(names, [LIGHT, DARK]);
    }

    #[test]
    fn the_icon_can_be_read() {
        assert_eq!(window_icon().is_some(), cfg!(target_os = "linux"));
    }
}
