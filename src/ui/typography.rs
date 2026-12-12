//! Typography system: authentic bundled static Manrope weights (400 / 600 / 700 / 800,
//! both `latin` and `latin-ext` for crisp Turkish glyphs) with Windows Segoe UI symbol fallback.

use std::sync::Arc;

use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId, RichText};

const MANROPE_LATIN_400: &[u8] = include_bytes!("../../assets/fonts/manrope-latin-400.ttf");
const MANROPE_LATIN_EXT_400: &[u8] = include_bytes!("../../assets/fonts/manrope-latin-ext-400.ttf");
const MANROPE_LATIN_600: &[u8] = include_bytes!("../../assets/fonts/manrope-latin-600.ttf");
const MANROPE_LATIN_EXT_600: &[u8] = include_bytes!("../../assets/fonts/manrope-latin-ext-600.ttf");
const MANROPE_LATIN_700: &[u8] = include_bytes!("../../assets/fonts/manrope-latin-700.ttf");
const MANROPE_LATIN_EXT_700: &[u8] = include_bytes!("../../assets/fonts/manrope-latin-ext-700.ttf");
const MANROPE_LATIN_800: &[u8] = include_bytes!("../../assets/fonts/manrope-latin-800.ttf");
const MANROPE_LATIN_EXT_800: &[u8] = include_bytes!("../../assets/fonts/manrope-latin-ext-800.ttf");

pub const SIZE_HERO: f32 = 28.0;
pub const SIZE_TITLE: f32 = 22.0;
pub const SIZE_SECTION: f32 = 17.5;
pub const SIZE_BODY: f32 = 13.6;
pub const SIZE_SECONDARY: f32 = 12.4;
pub const SIZE_CAPTION: f32 = 11.2;

pub fn family_semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

pub fn family_bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

pub fn family_extrabold() -> FontFamily {
    FontFamily::Name("extrabold".into())
}

pub fn font_regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn font_semibold(size: f32) -> FontId {
    FontId::new(size, family_semibold())
}

pub fn font_bold(size: f32) -> FontId {
    FontId::new(size, family_bold())
}

pub fn font_extrabold(size: f32) -> FontId {
    FontId::new(size, family_extrabold())
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    fonts.font_data.insert(
        "Manrope400".to_owned(),
        Arc::new(FontData::from_static(MANROPE_LATIN_400)),
    );
    fonts.font_data.insert(
        "Manrope400Ext".to_owned(),
        Arc::new(FontData::from_static(MANROPE_LATIN_EXT_400)),
    );
    fonts.font_data.insert(
        "Manrope600".to_owned(),
        Arc::new(FontData::from_static(MANROPE_LATIN_600)),
    );
    fonts.font_data.insert(
        "Manrope600Ext".to_owned(),
        Arc::new(FontData::from_static(MANROPE_LATIN_EXT_600)),
    );
    fonts.font_data.insert(
        "Manrope700".to_owned(),
        Arc::new(FontData::from_static(MANROPE_LATIN_700)),
    );
    fonts.font_data.insert(
        "Manrope700Ext".to_owned(),
        Arc::new(FontData::from_static(MANROPE_LATIN_EXT_700)),
    );
    fonts.font_data.insert(
        "Manrope800".to_owned(),
        Arc::new(FontData::from_static(MANROPE_LATIN_800)),
    );
    fonts.font_data.insert(
        "Manrope800Ext".to_owned(),
        Arc::new(FontData::from_static(MANROPE_LATIN_EXT_800)),
    );

    #[cfg(target_os = "windows")]
    let has_segoe = {
        if let Ok(b) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
            fonts
                .font_data
                .insert("SegoeUI".to_owned(), Arc::new(FontData::from_owned(b)));
            true
        } else {
            false
        }
    };
    #[cfg(not(target_os = "windows"))]
    let has_segoe = false;

    // Regular (400): Authentic Manrope Latin + Latin-Ext (Turkish) + Segoe UI glyph fallback
    if let Some(fam) = fonts.families.get_mut(&FontFamily::Proportional) {
        fam.insert(0, "Manrope400".to_owned());
        fam.insert(1, "Manrope400Ext".to_owned());
        if has_segoe {
            fam.insert(2, "SegoeUI".to_owned());
        }
    }

    // SemiBold (600)
    let mut sb_list = vec!["Manrope600".to_owned(), "Manrope600Ext".to_owned()];
    if has_segoe {
        sb_list.push("SegoeUI".to_owned());
    }
    fonts.families.insert(family_semibold(), sb_list);

    // Bold (700)
    let mut bold_list = vec!["Manrope700".to_owned(), "Manrope700Ext".to_owned()];
    if has_segoe {
        bold_list.push("SegoeUI".to_owned());
    }
    fonts.families.insert(family_bold(), bold_list);

    // ExtraBold (800) for brand wordmark & hero headlines
    let mut eb_list = vec!["Manrope800".to_owned(), "Manrope800Ext".to_owned()];
    if has_segoe {
        eb_list.push("SegoeUI".to_owned());
    }
    fonts.families.insert(family_extrabold(), eb_list);

    ctx.set_fonts(fonts);
}

pub fn hero(text: impl Into<String>, color: Color32) -> RichText {
    RichText::new(text).font(font_extrabold(SIZE_HERO)).color(color)
}

pub fn title(text: impl Into<String>, color: Color32) -> RichText {
    RichText::new(text).font(font_bold(SIZE_TITLE)).color(color)
}

pub fn section(text: impl Into<String>, color: Color32) -> RichText {
    RichText::new(text)
        .font(font_bold(SIZE_SECTION))
        .color(color)
}

pub fn body(text: impl Into<String>, color: Color32) -> RichText {
    RichText::new(text)
        .font(font_regular(SIZE_BODY))
        .color(color)
}

pub fn body_strong(text: impl Into<String>, color: Color32) -> RichText {
    RichText::new(text)
        .font(font_semibold(SIZE_BODY))
        .color(color)
}

pub fn secondary(text: impl Into<String>, color: Color32) -> RichText {
    RichText::new(text)
        .font(font_regular(SIZE_SECONDARY))
        .color(color)
}

pub fn caption(text: impl Into<String>, color: Color32) -> RichText {
    RichText::new(text)
        .font(font_regular(SIZE_CAPTION))
        .color(color)
}

pub fn caption_strong(text: impl Into<String>, color: Color32) -> RichText {
    RichText::new(text)
        .font(font_semibold(SIZE_CAPTION))
        .color(color)
}
