//! Commercial-grade custom UI component library matching Aether Music's visual language.

use egui::{
    Align, Color32, CornerRadius, CursorIcon, Id, Layout, Margin, Pos2, Rect, Response, Sense,
    Stroke, StrokeKind, Ui, Vec2,
};

use crate::core::innertube::{YtAlbumItem, YtArtistItem};
use crate::core::models::Track;
use crate::ui::anim::{animate_bool, SPEED_FAST, SPEED_NORMAL};
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::images::ImageCache;
use crate::ui::theme::{
    lerp_color, paint_rounded_h_gradient, Theme, HEIGHT_COMPACT, MD, RADIUS_LG, RADIUS_MD,
    RADIUS_SM, RADIUS_XL, SM, XS,
};
use crate::ui::typography;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

/// Cleanly truncate a single-line string to fit within `max_width` with `…`.
pub fn ellipsize(painter: &egui::Painter, text: &str, font: egui::FontId, max_width: f32) -> String {
    if max_width <= 8.0 || text.is_empty() {
        return String::new();
    }
    let full = painter.layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE);
    if full.size().x <= max_width {
        return text.to_string();
    }
    let ell = "…";
    let ell_w = painter
        .layout_no_wrap(ell.to_string(), font.clone(), Color32::WHITE)
        .size()
        .x;
    let budget = (max_width - ell_w).max(0.0);
    let chars: Vec<char> = text.chars().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let candidate: String = chars[..mid].iter().collect();
        let w = painter
            .layout_no_wrap(candidate, font.clone(), Color32::WHITE)
            .size()
            .x;
        if w <= budget {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let trimmed: String = chars[..lo].iter().collect();
    format!("{}{}", trimmed.trim_end(), ell)
}

pub fn button(
    ui: &mut Ui,
    theme: &Theme,
    label: &str,
    icon: Option<Icon>,
    variant: ButtonVariant,
    height: f32,
) -> Response {
    let font = typography::font_semibold(typography::SIZE_BODY - 0.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE);
    let icon_w = if icon.is_some() { 18.0 } else { 0.0 };
    let pad_x = 15.0;
    let desired = Vec2::new(galley.size().x + icon_w + pad_x * 2.0, height);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);

    let hover_t = animate_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), SPEED_FAST);
    let (bg, border, fg) = match variant {
        ButtonVariant::Primary => (
            lerp_color(theme.accent, theme.accent_hover, hover_t),
            Color32::TRANSPARENT,
            Color32::WHITE,
        ),
        ButtonVariant::Secondary => (
            lerp_color(theme.surface_elevated, theme.surface_hover, hover_t),
            lerp_color(theme.border, theme.border_hover, hover_t),
            theme.text_primary,
        ),
        ButtonVariant::Ghost => (
            lerp_color(Color32::TRANSPARENT, theme.surface_hover, hover_t),
            Color32::TRANSPARENT,
            lerp_color(theme.text_secondary, theme.text_primary, hover_t),
        ),
        ButtonVariant::Danger => (
            lerp_color(
                Color32::from_rgba_unmultiplied(theme.error.r(), theme.error.g(), theme.error.b(), 24),
                Color32::from_rgba_unmultiplied(theme.error.r(), theme.error.g(), theme.error.b(), 48),
                hover_t,
            ),
            Color32::from_rgba_unmultiplied(theme.error.r(), theme.error.g(), theme.error.b(), 90),
            theme.error,
        ),
    };

    let cr = CornerRadius::same((height * 0.5).min(18.0) as u8);
    let painter = ui.painter();
    if variant == ButtonVariant::Primary && hover_t > 0.02 {
        painter.rect_filled(
            rect.expand(2.5),
            CornerRadius::same(((height * 0.5).min(18.0) + 2.0) as u8),
            Color32::from_rgba_unmultiplied(
                theme.accent.r(),
                theme.accent.g(),
                theme.accent.b(),
                (26.0 * hover_t) as u8,
            ),
        );
    }
    painter.rect(rect, cr, bg, Stroke::new(1.0, border), StrokeKind::Inside);

    let mut x = rect.left() + pad_x;
    if let Some(ic) = icon {
        paint_icon(painter, Pos2::new(x + 7.0, rect.center().y), 14.0, ic, fg);
        x += icon_w;
    }
    let text_galley = ui.painter().layout_no_wrap(label.to_string(), font, fg);
    painter.galley(
        Pos2::new(x, rect.center().y - text_galley.size().y * 0.5),
        text_galley,
        fg,
    );
    resp
}

pub fn text_input(
    ui: &mut Ui,
    theme: &Theme,
    id_salt: impl std::hash::Hash,
    value: &mut String,
    hint: &str,
    width: f32,
    password: bool,
) -> Response {
    let mut inner_resp: Option<Response> = None;
    let id = ui.make_persistent_id(id_salt);
    let is_focused = ui.memory(|m| m.has_focus(id));

    let border = if is_focused { theme.accent } else { theme.border };
    let bg = if is_focused {
        Color32::from_rgb(17, 17, 25)
    } else {
        Color32::from_rgb(14, 14, 21)
    };

    egui::Frame::NONE
        .fill(bg)
        .stroke(Stroke::new(if is_focused { 1.4 } else { 1.0 }, border))
        .corner_radius(CornerRadius::same(RADIUS_MD))
        .inner_margin(Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.set_width((width - 24.0).max(80.0));
            let resp = ui.add(
                egui::TextEdit::singleline(value)
                    .id(id)
                    .frame(false)
                    .desired_width(ui.available_width())
                    .password(password)
                    .hint_text(egui::RichText::new(hint).color(theme.text_muted)),
            );
            inner_resp = Some(resp);
        });

    inner_resp.unwrap()
}

pub fn icon_button(
    ui: &mut Ui,
    theme: &Theme,
    icon: Icon,
    size: f32,
    active: bool,
    filled_circle: bool,
    tooltip: &str,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let hover_t = animate_bool(ui.ctx(), resp.id.with("ih"), resp.hovered(), SPEED_FAST);

    let painter = ui.painter();
    let cr = CornerRadius::same(if filled_circle { (size * 0.5) as u8 } else { RADIUS_MD });

    if filled_circle {
        let base_bg = if active { theme.accent } else { Color32::WHITE };
        let bg = lerp_color(base_bg, Color32::WHITE, hover_t * 0.14);
        if hover_t > 0.02 {
            painter.circle_filled(
                rect.center(),
                size * 0.5 + 3.0,
                Color32::from_rgba_unmultiplied(
                    theme.accent.r(),
                    theme.accent.g(),
                    theme.accent.b(),
                    (28.0 * hover_t) as u8,
                ),
            );
        }
        painter.rect_filled(rect, cr, bg);
        let fg = if active { Color32::WHITE } else { Color32::from_rgb(11, 11, 16) };
        paint_icon(painter, rect.center(), size * 0.43, icon, fg);
    } else {
        let bg = if active {
            lerp_color(theme.accent_muted, theme.surface_hover, hover_t * 0.4)
        } else {
            lerp_color(Color32::TRANSPARENT, theme.surface_hover, hover_t)
        };
        if bg.a() > 0 {
            painter.rect_filled(rect, cr, bg);
        }
        let fg = if active {
            theme.accent_hover
        } else {
            lerp_color(theme.text_secondary, theme.text_primary, hover_t)
        };
        paint_icon(painter, rect.center(), size * 0.48, icon, fg);
        if active {
            painter.circle_filled(Pos2::new(rect.center().x, rect.bottom() - 2.5), 1.8, theme.accent);
        }
    }

    if !tooltip.is_empty() {
        resp.on_hover_text(tooltip)
    } else {
        resp
    }
}

pub fn window_control_button(
    ui: &mut Ui,
    theme: &Theme,
    icon: Icon,
    is_close: bool,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(34.0, 28.0), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let h = animate_bool(ui.ctx(), resp.id.with("wc"), resp.hovered(), SPEED_FAST);
    let hover_bg = if is_close {
        Color32::from_rgb(225, 45, 72)
    } else {
        theme.surface_hover
    };
    let bg = lerp_color(Color32::TRANSPARENT, hover_bg, h);
    let fg = if is_close && h > 0.3 {
        Color32::WHITE
    } else {
        lerp_color(theme.text_secondary, theme.text_primary, h)
    };
    if bg.a() > 0 {
        ui.painter().rect_filled(rect, CornerRadius::same(RADIUS_SM), bg);
    }
    paint_icon(ui.painter(), rect.center(), 11.5, icon, fg);
    resp
}

pub fn sidebar_item(
    ui: &mut Ui,
    theme: &Theme,
    icon: Icon,
    label: &str,
    selected: bool,
    collapsed: bool,
) -> Response {
    let width = ui.available_width();
    let row_h = if collapsed { 40.0 } else { 36.0 };
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(width, row_h), Sense::click());
    resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if collapsed {
        resp = resp.on_hover_text(label);
    }

    let hover_t = animate_bool(ui.ctx(), resp.id.with("sh"), resp.hovered(), SPEED_FAST);
    let sel_t = animate_bool(ui.ctx(), resp.id.with("ss"), selected, SPEED_NORMAL);

    let bg = if sel_t > 0.01 {
        lerp_color(theme.surface_elevated, theme.surface_active, sel_t)
    } else {
        lerp_color(Color32::TRANSPARENT, theme.surface_elevated, hover_t)
    };
    let fg = lerp_color(
        lerp_color(theme.text_secondary, theme.text_primary, hover_t),
        theme.text_primary,
        sel_t,
    );
    let ic_color = lerp_color(fg, theme.accent_hover, sel_t);

    let painter = ui.painter();
    let pill_rect = if collapsed {
        Rect::from_center_size(rect.center(), Vec2::new(44.0_f32.min(width), 38.0))
    } else {
        rect
    };
    if bg.a() > 0 {
        painter.rect_filled(
            pill_rect,
            CornerRadius::same(if collapsed { 10 } else { RADIUS_MD }),
            bg,
        );
    }
    if sel_t > 0.05 {
        let ind_h = if collapsed { 16.0 } else { 18.0 } * sel_t;
        let ind = Rect::from_center_size(
            Pos2::new(pill_rect.left() + 2.0, pill_rect.center().y),
            Vec2::new(3.0, ind_h),
        );
        painter.rect_filled(ind, CornerRadius::same(2), theme.accent_hover.gamma_multiply(sel_t));
    }

    if collapsed {
        paint_icon(painter, pill_rect.center(), 17.5, icon, ic_color);
    } else {
        paint_icon(painter, Pos2::new(rect.left() + 19.0, rect.center().y), 15.5, icon, ic_color);
        if rect.width() > 74.0 {
            let text_rect = Rect::from_min_max(
                Pos2::new(rect.left() + 38.0, rect.top()),
                Pos2::new((rect.right() - 10.0).max(rect.left() + 42.0), rect.bottom()),
            );
            let font = typography::font_semibold(typography::SIZE_BODY - 0.3);
            let fitted = ellipsize(painter, label, font.clone(), text_rect.width());
            painter.with_clip_rect(text_rect).text(
                Pos2::new(text_rect.left(), rect.center().y),
                egui::Align2::LEFT_CENTER,
                fitted,
                font,
                fg,
            );
        }
    }
    resp
}

#[allow(clippy::too_many_arguments)]
pub fn sidebar_playlist_item(
    ui: &mut Ui,
    theme: &Theme,
    images: &mut ImageCache,
    rt: &tokio::runtime::Handle,
    label: &str,
    track_count: usize,
    artwork_url: Option<&str>,
    selected: bool,
    collapsed: bool,
) -> Response {
    let width = ui.available_width();
    let row_h = if collapsed { 50.0 } else { 48.0 };
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(width, row_h), Sense::click());
    resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if collapsed {
        resp = resp.on_hover_text(format!("{label}  •  {track_count} şarkı"));
    }

    let hover_t = animate_bool(ui.ctx(), resp.id.with("sph"), resp.hovered(), SPEED_FAST);
    let sel_t = animate_bool(ui.ctx(), resp.id.with("sps"), selected, SPEED_NORMAL);

    if collapsed {
        let art_sz = 42.0_f32.min(width - 4.0).max(32.0);
        let art_rect = Rect::from_center_size(rect.center(), Vec2::splat(art_sz));
        if sel_t > 0.05 {
            let ind = Rect::from_center_size(
                Pos2::new(rect.left() + 1.5, rect.center().y),
                Vec2::new(3.0, 20.0 * sel_t),
            );
            ui.painter()
                .rect_filled(ind, CornerRadius::same(2), theme.accent_hover.gamma_multiply(sel_t));
        }
        images.paint_artwork(ui, art_rect, artwork_url, 8, theme, rt);
        let ring_col = if sel_t > 0.05 {
            theme.accent_hover.gamma_multiply(sel_t)
        } else if hover_t > 0.05 {
            Color32::from_rgba_unmultiplied(255, 255, 255, (70.0 * hover_t) as u8)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 14)
        };
        let ring_w = if sel_t > 0.05 { 1.8 } else { 1.0 };
        ui.painter().rect_stroke(
            art_rect,
            CornerRadius::same(8),
            Stroke::new(ring_w, ring_col),
            StrokeKind::Inside,
        );
        return resp;
    }

    let bg = if sel_t > 0.01 {
        lerp_color(theme.surface_elevated, theme.surface_active, sel_t)
    } else {
        lerp_color(Color32::TRANSPARENT, theme.surface_elevated, hover_t)
    };
    let fg = lerp_color(
        lerp_color(theme.text_secondary, theme.text_primary, hover_t),
        theme.text_primary,
        sel_t,
    );

    if bg.a() > 0 {
        ui.painter().rect_filled(rect, CornerRadius::same(RADIUS_MD), bg);
    }
    if sel_t > 0.05 {
        let ind = Rect::from_center_size(
            Pos2::new(rect.left() + 2.0, rect.center().y),
            Vec2::new(3.0, 22.0 * sel_t),
        );
        ui.painter()
            .rect_filled(ind, CornerRadius::same(2), theme.accent_hover.gamma_multiply(sel_t));
    }

    let art_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 8.0, rect.center().y - 18.0),
        Vec2::splat(36.0),
    );
    images.paint_artwork(ui, art_rect, artwork_url, 6, theme, rt);
    ui.painter().rect_stroke(
        art_rect,
        CornerRadius::same(6),
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 16)),
        StrokeKind::Inside,
    );

    if rect.width() > 92.0 {
        let text_left = art_rect.right() + 10.0;
        let text_right = (rect.right() - 8.0).max(text_left + 16.0);
        let text_clip = Rect::from_min_max(
            Pos2::new(text_left, rect.top()),
            Pos2::new(text_right, rect.bottom()),
        );
        let title_font = typography::font_semibold(13.0);
        let fitted = ellipsize(ui.painter(), label, title_font.clone(), text_clip.width());
        let tp = ui.painter().with_clip_rect(text_clip);
        tp.text(
            Pos2::new(text_left, rect.center().y - 7.5),
            egui::Align2::LEFT_CENTER,
            fitted,
            title_font,
            if selected { theme.accent_hover } else { fg },
        );
        tp.text(
            Pos2::new(text_left, rect.center().y + 8.5),
            egui::Align2::LEFT_CENTER,
            format!("Çalma listesi  •  {track_count} şarkı"),
            typography::font_regular(11.0),
            theme.text_muted,
        );
    }
    resp
}

pub fn toggle(ui: &mut Ui, theme: &Theme, value: &mut bool) -> Response {
    let desired = Vec2::new(42.0, 23.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired, Sense::click());
    resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if resp.clicked() {
        *value = !*value;
        resp.mark_changed();
    }
    let t = animate_bool(ui.ctx(), resp.id.with("tg"), *value, SPEED_NORMAL);
    let bg = lerp_color(theme.surface_active, theme.accent, t);
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(12), bg);
    let knob_x = egui::lerp((rect.left() + 11.5)..=(rect.right() - 11.5), t);
    painter.circle_filled(Pos2::new(knob_x, rect.center().y), 8.2, Color32::WHITE);
    resp
}

pub fn custom_slider(
    ui: &mut Ui,
    theme: &Theme,
    id_salt: impl std::hash::Hash,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    width: f32,
) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(width.max(40.0), 18.0), Sense::click_and_drag());
    resp = resp.on_hover_cursor(CursorIcon::PointingHand);

    let min = *range.start();
    let max = *range.end();
    let span = (max - min).max(f32::EPSILON);

    let pad_x = 6.0;
    let usable_left = rect.left() + pad_x;
    let usable_right = (rect.right() - pad_x).max(usable_left + 1.0);
    let usable_w = usable_right - usable_left;

    if resp.clicked() || resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let frac = ((pos.x - usable_left) / usable_w).clamp(0.0, 1.0);
            *value = min + frac * span;
            resp.mark_changed();
        }
    }

    let frac = ((*value - min) / span).clamp(0.0, 1.0);
    let active = resp.hovered() || resp.dragged();
    let hover_t = animate_bool(ui.ctx(), Id::new(id_salt).with("slh"), active, SPEED_FAST);

    let track_h = 4.0;
    let cy = rect.center().y;
    let track_rect = Rect::from_min_max(
        Pos2::new(usable_left, cy - track_h * 0.5),
        Pos2::new(usable_right, cy + track_h * 0.5),
    );
    let fill_x = usable_left + usable_w * frac;
    let fill_rect = Rect::from_min_max(track_rect.min, Pos2::new(fill_x, track_rect.max.y));

    let painter = ui.painter();
    painter.rect_filled(track_rect, CornerRadius::same(2), Color32::from_rgb(46, 46, 58));
    // Spotify-style progress bar: crisp off-white at rest, glides to accent color on hover/drag!
    let fill_color = lerp_color(Color32::from_rgb(232, 232, 240), theme.accent_hover, hover_t);
    if fill_rect.width() > 0.5 {
        painter.rect_filled(fill_rect, CornerRadius::same(2), fill_color);
    }

    if hover_t > 0.04 {
        let knob_center = Pos2::new(fill_x, cy);
        painter.circle_filled(
            Pos2::new(knob_center.x, knob_center.y + 1.0),
            6.5 * hover_t,
            Color32::from_rgba_unmultiplied(0, 0, 0, (110.0 * hover_t) as u8),
        );
        painter.circle_filled(knob_center, 5.8 * hover_t, Color32::WHITE);
    }
    resp
}

pub fn chip(ui: &mut Ui, theme: &Theme, label: &str, selected: bool) -> Response {
    let font = if selected {
        typography::font_semibold(typography::SIZE_SECONDARY)
    } else {
        typography::font_regular(typography::SIZE_SECONDARY)
    };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE);
    let desired = Vec2::new(galley.size().x + 26.0, HEIGHT_COMPACT);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let hover_t = animate_bool(ui.ctx(), resp.id.with("ch"), resp.hovered(), SPEED_FAST);

    let (bg, border, fg) = if selected {
        (theme.accent_soft_bg, theme.accent_soft_border, theme.text_primary)
    } else {
        (
            lerp_color(theme.surface, theme.surface_elevated, hover_t),
            lerp_color(theme.border_subtle, theme.border_hover, hover_t),
            lerp_color(theme.text_secondary, theme.text_primary, hover_t),
        )
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::same((HEIGHT_COMPACT * 0.5) as u8),
        bg,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    let g = painter.layout_no_wrap(label.to_string(), font, fg);
    painter.galley(
        Pos2::new(rect.center().x - g.size().x * 0.5, rect.center().y - g.size().y * 0.5),
        g,
        fg,
    );
    resp
}

pub fn section_card(ui: &mut Ui, theme: &Theme, title: &str, add_contents: impl FnOnce(&mut Ui)) {
    egui::Frame::NONE
        .fill(theme.surface)
        .stroke(Stroke::new(1.0, theme.border_subtle))
        .corner_radius(CornerRadius::same(RADIUS_XL))
        .inner_margin(Margin::same(18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !title.is_empty() {
                ui.label(typography::section(title, theme.text_primary));
                ui.add_space(SM);
            }
            add_contents(ui);
        });
}

pub fn setting_row(
    ui: &mut Ui,
    theme: &Theme,
    label: &str,
    subtitle: Option<&str>,
    control: impl FnOnce(&mut Ui),
) {
    ui.horizontal(|ui| {
        ui.set_min_height(40.0);
        let total_w = ui.available_width();
        let left_w = (total_w - 240.0).max(160.0);
        ui.allocate_ui_with_layout(Vec2::new(left_w, 40.0), Layout::top_down(Align::Min), |ui| {
            ui.label(typography::body_strong(label, theme.text_primary));
            if let Some(sub) = subtitle {
                ui.label(typography::caption(sub, theme.text_muted));
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), control);
    });
}

pub fn track_table_header(ui: &mut Ui, theme: &Theme, show_album: bool) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::hover());
    let p = ui.painter();
    let font = typography::font_semibold(10.5);
    p.text(Pos2::new(rect.left() + 24.0, rect.center().y), egui::Align2::CENTER_CENTER, "#", font.clone(), theme.text_muted);
    p.text(Pos2::new(rect.left() + 94.0, rect.center().y), egui::Align2::LEFT_CENTER, "BAŞLIK", font.clone(), theme.text_muted);

    let right_start = (rect.right() - 164.0).max(rect.left() + 240.0);
    let mid_span = (right_start - (rect.left() + 94.0)).max(0.0);
    if show_album && mid_span > 340.0 {
        let alb_x = rect.left() + 94.0 + mid_span * 0.56;
        p.text(Pos2::new(alb_x, rect.center().y), egui::Align2::LEFT_CENTER, "ALBÜM", font.clone(), theme.text_muted);
    }
    p.text(Pos2::new(rect.right() - 16.0, rect.center().y), egui::Align2::RIGHT_CENTER, "SÜRE", font, theme.text_muted);
    p.line_segment(
        [Pos2::new(rect.left(), rect.bottom()), Pos2::new(rect.right(), rect.bottom())],
        Stroke::new(1.0, theme.border_subtle),
    );
    ui.add_space(6.0);
}

pub enum TrackRowAction {
    None,
    Play,
    ToggleLike,
    StartRadio,
    AddToPlaylist,
    OpenArtist,
    OpenAlbum,
    ContextMenu(Pos2),
}

#[allow(clippy::too_many_arguments)]
pub fn track_row(
    ui: &mut Ui,
    theme: &Theme,
    images: &mut ImageCache,
    rt: &tokio::runtime::Handle,
    index: usize,
    track: &Track,
    is_active: bool,
    is_playing: bool,
    is_liked: bool,
    show_album: bool,
) -> TrackRowAction {
    let mut action = TrackRowAction::None;
    let width = ui.available_width();
    let row_h = 56.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, row_h), Sense::click());
    let hovered = ui.rect_contains_pointer(rect);
    let hover_t = animate_bool(ui.ctx(), resp.id.with("trh"), hovered, SPEED_FAST);

    let bg = if is_active {
        lerp_color(theme.surface, theme.accent, 0.14)
    } else {
        lerp_color(Color32::TRANSPARENT, theme.surface, hover_t)
    };
    if bg.a() > 0 {
        ui.painter().rect_filled(rect, CornerRadius::same(RADIUS_MD), bg);
    }
    if is_active {
        let bar = Rect::from_min_size(
            Pos2::new(rect.left() + 2.0, rect.top() + 10.0),
            Vec2::new(3.0, rect.height() - 20.0),
        );
        ui.painter().rect_filled(bar, CornerRadius::same(2), theme.accent_hover);
    }

    // Index or animated playing equalizer bars
    let idx_center = Pos2::new(rect.left() + 24.0, rect.center().y);
    if is_active && is_playing && !hovered {
        let t = ui.input(|i| i.time) as f32;
        for b in 0..3 {
            let phase = (t * 6.5 + b as f32 * 1.9).sin() * 0.5 + 0.5;
            let bh = 4.0 + phase * 10.0;
            let bx = idx_center.x - 5.0 + b as f32 * 4.5;
            let bar = Rect::from_min_max(
                Pos2::new(bx, idx_center.y + 7.0 - bh),
                Pos2::new(bx + 2.6, idx_center.y + 7.0),
            );
            ui.painter().rect_filled(bar, CornerRadius::same(1), theme.accent_hover);
        }
    } else if is_active || hovered {
        paint_icon(
            ui.painter(),
            idx_center,
            13.0,
            Icon::Play,
            if is_active { theme.accent_hover } else { theme.text_primary },
        );
    } else {
        ui.painter().text(
            idx_center,
            egui::Align2::CENTER_CENTER,
            format!("{}", index + 1),
            typography::font_regular(typography::SIZE_SECONDARY),
            theme.text_muted,
        );
    }

    let art_rect = Rect::from_min_size(Pos2::new(rect.left() + 42.0, rect.center().y - 21.0), Vec2::splat(42.0));
    images.paint_artwork(ui, art_rect, track.artwork_url.as_deref(), RADIUS_SM, theme, rt);

    let right_controls_w = 164.0;
    let right_start = (rect.right() - right_controls_w).max(art_rect.right() + 120.0);
    let title_left = rect.left() + 94.0;
    let mid_span = (right_start - title_left).max(0.0);
    let show_alb_col = show_album && mid_span > 340.0;
    let alb_x = title_left + mid_span * 0.56;
    let title_right = if show_alb_col { alb_x - 16.0 } else { right_start - 12.0 };
    let title_clip = Rect::from_min_max(
        Pos2::new(title_left, rect.top() + 6.0),
        Pos2::new(title_right.max(title_left + 40.0), rect.bottom() - 6.0),
    );
    let title_color = if is_active { theme.accent_hover } else { theme.text_primary };
    let title_font = typography::font_semibold(typography::SIZE_BODY);
    let sub_font = typography::font_regular(typography::SIZE_SECONDARY);
    let title_txt = ellipsize(ui.painter(), &track.title, title_font.clone(), title_clip.width());
    let artist_txt = ellipsize(ui.painter(), &track.artist, sub_font.clone(), title_clip.width());
    let artist_w = ui
        .painter()
        .layout_no_wrap(artist_txt.clone(), sub_font.clone(), theme.text_secondary)
        .size()
        .x
        .min(title_clip.width());
    let artist_hit = Rect::from_min_max(
        Pos2::new(title_clip.left(), rect.center().y + 1.0),
        Pos2::new(title_clip.left() + artist_w + 2.0, rect.bottom() - 4.0),
    );
    let artist_resp = ui
        .interact(artist_hit, resp.id.with("art_lnk"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let artist_col = if artist_resp.hovered() {
        theme.text_primary
    } else {
        theme.text_secondary
    };

    let tp = ui.painter().with_clip_rect(title_clip);
    tp.text(
        Pos2::new(title_clip.left(), rect.center().y - 9.0),
        egui::Align2::LEFT_CENTER,
        title_txt,
        title_font,
        title_color,
    );
    tp.text(
        Pos2::new(title_clip.left(), rect.center().y + 9.0),
        egui::Align2::LEFT_CENTER,
        artist_txt,
        sub_font.clone(),
        artist_col,
    );
    if artist_resp.hovered() {
        tp.line_segment(
            [
                Pos2::new(title_clip.left(), rect.center().y + 16.0),
                Pos2::new(title_clip.left() + artist_w, rect.center().y + 16.0),
            ],
            Stroke::new(1.0, theme.text_primary),
        );
    }

    let mut link_clicked = false;
    if artist_resp.clicked() {
        action = TrackRowAction::OpenArtist;
        link_clicked = true;
    }

    if show_alb_col {
        let alb_clip = Rect::from_min_max(
            Pos2::new(alb_x, rect.top()),
            Pos2::new((right_start - 12.0).max(alb_x + 40.0), rect.bottom()),
        );
        let raw_alb = track.album.trim();
        let clean_alb = if raw_alb.is_empty()
            || raw_alb.eq_ignore_ascii_case("YouTube Music")
            || raw_alb.eq_ignore_ascii_case("Unknown")
        {
            ""
        } else {
            raw_alb
        };
        if !clean_alb.is_empty() {
            let alb_txt = ellipsize(ui.painter(), clean_alb, sub_font.clone(), alb_clip.width());
            let alb_w = ui
                .painter()
                .layout_no_wrap(alb_txt.clone(), sub_font.clone(), theme.text_secondary)
                .size()
                .x
                .min(alb_clip.width());
            let alb_hit = Rect::from_min_max(
                Pos2::new(alb_clip.left(), rect.center().y - 10.0),
                Pos2::new(alb_clip.left() + alb_w + 2.0, rect.center().y + 10.0),
            );
            let alb_clickable = track.album_id.is_some();
            let alb_resp = if alb_clickable {
                Some(
                    ui.interact(alb_hit, resp.id.with("alb_lnk"), Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand),
                )
            } else {
                None
            };
            let alb_hov = alb_resp.as_ref().map(|r| r.hovered()).unwrap_or(false);
            let alb_col = if alb_hov { theme.text_primary } else { theme.text_secondary };
            let ap = ui.painter().with_clip_rect(alb_clip);
            ap.text(
                Pos2::new(alb_clip.left(), rect.center().y),
                egui::Align2::LEFT_CENTER,
                alb_txt,
                sub_font,
                alb_col,
            );
            if alb_hov {
                ap.line_segment(
                    [
                        Pos2::new(alb_clip.left(), rect.center().y + 7.5),
                        Pos2::new(alb_clip.left() + alb_w, rect.center().y + 7.5),
                    ],
                    Stroke::new(1.0, theme.text_primary),
                );
            }
            if alb_resp.map(|r| r.clicked()).unwrap_or(false) {
                action = TrackRowAction::OpenAlbum;
                link_clicked = true;
            }
        }
    }

    let mut btn_clicked = link_clicked;
    let like_rect = Rect::from_center_size(Pos2::new(right_start + 16.0, rect.center().y), Vec2::splat(28.0));
    let like_resp = ui.interact(like_rect, resp.id.with("lk"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    if is_liked || hovered {
        paint_icon(
            ui.painter(),
            like_rect.center(),
            14.0,
            if is_liked { Icon::HeartFilled } else { Icon::Heart },
            if is_liked { theme.accent_hover } else { theme.text_secondary },
        );
    }
    if like_resp.clicked() {
        action = TrackRowAction::ToggleLike;
        btn_clicked = true;
    }

    let radio_rect = Rect::from_center_size(Pos2::new(right_start + 48.0, rect.center().y), Vec2::splat(28.0));
    let radio_resp = ui.interact(radio_rect, resp.id.with("rd"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    if hovered {
        paint_icon(ui.painter(), radio_rect.center(), 14.0, Icon::Radio, theme.text_secondary);
    }
    if radio_resp.clicked() {
        action = TrackRowAction::StartRadio;
        btn_clicked = true;
    }

    let add_rect = Rect::from_center_size(Pos2::new(right_start + 80.0, rect.center().y), Vec2::splat(28.0));
    let add_resp = ui.interact(add_rect, resp.id.with("pl"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    if hovered {
        paint_icon(ui.painter(), add_rect.center(), 14.0, Icon::Plus, theme.text_secondary);
    }
    if add_resp.clicked() {
        action = TrackRowAction::AddToPlaylist;
        btn_clicked = true;
    }

    ui.painter().text(
        Pos2::new(rect.right() - 12.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        format_time(track.duration),
        egui::FontId::proportional(typography::SIZE_SECONDARY),
        theme.text_muted,
    );

    if resp.secondary_clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            action = TrackRowAction::ContextMenu(pos);
        }
    } else if resp.clicked() && !btn_clicked {
        action = TrackRowAction::Play;
    }
    action
}

pub fn album_card(
    ui: &mut Ui,
    theme: &Theme,
    images: &mut ImageCache,
    rt: &tokio::runtime::Handle,
    album: &YtAlbumItem,
    card_w: f32,
) -> Response {
    let card_h = card_w + 54.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let hover_t = animate_bool(ui.ctx(), resp.id.with("ach"), resp.hovered(), SPEED_FAST);

    // Clean modern borderless-feel card that subtly lifts on hover
    let bg = lerp_color(Color32::from_rgb(18, 18, 25), theme.surface_elevated, hover_t);
    let border = lerp_color(Color32::TRANSPARENT, theme.border, hover_t);
    ui.painter().rect(rect, CornerRadius::same(RADIUS_XL), bg, Stroke::new(1.0, border), StrokeKind::Inside);

    let pad = 10.0;
    let art_size = card_w - pad * 2.0;
    let art_rect = Rect::from_min_size(Pos2::new(rect.left() + pad, rect.top() + pad), Vec2::splat(art_size));
    images.paint_artwork(ui, art_rect, album.artwork_url.as_deref(), RADIUS_LG, theme, rt);

    let painter = ui.painter();
    if hover_t > 0.05 {
        let play_c = Pos2::new(art_rect.right() - 22.0, art_rect.bottom() - 22.0 + (1.0 - hover_t) * 7.0);
        let alpha = (hover_t * 255.0) as u8;
        painter.circle_filled(
            Pos2::new(play_c.x, play_c.y + 2.0),
            19.0,
            Color32::from_rgba_unmultiplied(0, 0, 0, (110.0 * hover_t) as u8),
        );
        painter.circle_filled(
            play_c,
            18.0,
            Color32::from_rgba_unmultiplied(theme.accent.r(), theme.accent.g(), theme.accent.b(), alpha),
        );
        paint_icon(painter, play_c, 13.0, Icon::Play, Color32::from_rgba_unmultiplied(255, 255, 255, alpha));
    }

    let text_clip = Rect::from_min_max(
        Pos2::new(rect.left() + pad, art_rect.bottom() + 9.0),
        Pos2::new(rect.right() - pad, rect.bottom() - 8.0),
    );
    let title_font = typography::font_semibold(typography::SIZE_BODY - 0.3);
    let sub_font = typography::font_regular(typography::SIZE_CAPTION + 0.5);
    let title_txt = ellipsize(painter, &album.title, title_font.clone(), text_clip.width());
    let artist_txt = ellipsize(painter, &album.artist, sub_font.clone(), text_clip.width());
    let tp = painter.with_clip_rect(text_clip);
    tp.text(
        Pos2::new(text_clip.left(), text_clip.top() + 8.0),
        egui::Align2::LEFT_CENTER,
        title_txt,
        title_font,
        theme.text_primary,
    );
    tp.text(
        Pos2::new(text_clip.left(), text_clip.top() + 26.0),
        egui::Align2::LEFT_CENTER,
        artist_txt,
        sub_font,
        theme.text_secondary,
    );
    resp
}

pub fn artist_card(
    ui: &mut Ui,
    theme: &Theme,
    images: &mut ImageCache,
    rt: &tokio::runtime::Handle,
    artist: &YtArtistItem,
    card_w: f32,
) -> Response {
    let card_h = card_w + 42.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let hover_t = animate_bool(ui.ctx(), resp.id.with("arch"), resp.hovered(), SPEED_FAST);

    let bg = lerp_color(Color32::from_rgb(18, 18, 25), theme.surface_elevated, hover_t);
    ui.painter().rect_filled(rect, CornerRadius::same(RADIUS_XL), bg);

    let pad = 14.0;
    let sz = card_w - pad * 2.0;
    let art_rect = Rect::from_min_size(Pos2::new(rect.left() + pad, rect.top() + pad), Vec2::splat(sz));
    images.paint_artwork(ui, art_rect, artist.artwork_url.as_deref(), (sz * 0.5).min(120.0) as u8, theme, rt);

    let text_clip = Rect::from_min_max(
        Pos2::new(rect.left() + 8.0, art_rect.bottom() + 8.0),
        Pos2::new(rect.right() - 8.0, rect.bottom() - 6.0),
    );
    let name_font = typography::font_semibold(typography::SIZE_BODY - 0.3);
    let name_txt = ellipsize(ui.painter(), &artist.name, name_font.clone(), text_clip.width());
    ui.painter().with_clip_rect(text_clip).text(
        Pos2::new(text_clip.center().x, text_clip.center().y),
        egui::Align2::CENTER_CENTER,
        name_txt,
        name_font,
        theme.text_primary,
    );
    resp
}

pub fn track_card(
    ui: &mut Ui,
    theme: &Theme,
    images: &mut ImageCache,
    rt: &tokio::runtime::Handle,
    track: &Track,
    card_w: f32,
) -> Response {
    let card_h = card_w + 54.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let hover_t = animate_bool(ui.ctx(), resp.id.with("tch"), resp.hovered(), SPEED_FAST);

    let bg = lerp_color(theme.surface, theme.surface_elevated, hover_t);
    ui.painter().rect_filled(rect, CornerRadius::same(RADIUS_XL), bg);

    let pad = 11.0;
    let art_size = card_w - pad * 2.0;
    let art_rect = Rect::from_min_size(Pos2::new(rect.left() + pad, rect.top() + pad), Vec2::splat(art_size));
    images.paint_artwork(ui, art_rect, track.artwork_url.as_deref(), RADIUS_MD, theme, rt);

    let painter = ui.painter();
    if hover_t > 0.05 {
        let play_c = Pos2::new(art_rect.right() - 22.0, art_rect.bottom() - 22.0 + (1.0 - hover_t) * 7.0);
        let alpha = (hover_t * 255.0) as u8;
        painter.circle_filled(
            Pos2::new(play_c.x, play_c.y + 3.0),
            19.0,
            Color32::from_rgba_unmultiplied(0, 0, 0, (110.0 * hover_t) as u8),
        );
        painter.circle_filled(
            play_c,
            18.0,
            Color32::from_rgba_unmultiplied(theme.accent.r(), theme.accent.g(), theme.accent.b(), alpha),
        );
        paint_icon(painter, play_c, 13.0, Icon::Play, Color32::from_rgba_unmultiplied(255, 255, 255, alpha));
    }

    let text_clip = Rect::from_min_max(
        Pos2::new(rect.left() + pad, art_rect.bottom() + 9.0),
        Pos2::new(rect.right() - pad, rect.bottom() - 8.0),
    );
    let title_font = typography::font_semibold(typography::SIZE_BODY - 0.3);
    let sub_font = typography::font_regular(typography::SIZE_CAPTION + 0.5);
    let title_txt = ellipsize(painter, &track.title, title_font.clone(), text_clip.width());
    let artist_txt = ellipsize(painter, &track.artist, sub_font.clone(), text_clip.width());
    let tp = painter.with_clip_rect(text_clip);
    tp.text(
        Pos2::new(text_clip.left(), text_clip.top() + 8.0),
        egui::Align2::LEFT_CENTER,
        title_txt,
        title_font,
        theme.text_primary,
    );
    tp.text(
        Pos2::new(text_clip.left(), text_clip.top() + 26.0),
        egui::Align2::LEFT_CENTER,
        artist_txt,
        sub_font,
        theme.text_secondary,
    );
    resp
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShortcutTileAction {
    None,
    Open,
    PlayToggle,
    ContextMenu(Pos2),
}

#[allow(clippy::too_many_arguments)]
pub fn shortcut_tile(
    ui: &mut Ui,
    theme: &Theme,
    images: &mut ImageCache,
    rt: &tokio::runtime::Handle,
    id_salt: &str,
    title: &str,
    artwork_url: Option<&str>,
    is_liked_tile: bool,
    is_active: bool,
    is_playing: bool,
    width: f32,
) -> ShortcutTileAction {
    let h = 56.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, h), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);

    let play_c = Pos2::new(rect.right() - 24.0, rect.center().y);
    let fab_rect = Rect::from_center_size(play_c, Vec2::splat(34.0));
    let fab_resp = ui
        .interact(fab_rect, ui.id().with(("sc_fab", id_salt)), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);

    let any_hover = resp.hovered() || fab_resp.hovered();
    let hover_t = animate_bool(ui.ctx(), ui.id().with(("sch", id_salt)), any_hover, SPEED_FAST);
    let active_t = animate_bool(ui.ctx(), ui.id().with(("sca", id_salt)), is_active, SPEED_NORMAL);

    let painter = ui.painter();
    if active_t > 0.01 {
        let base = lerp_color(theme.surface, theme.surface_elevated, hover_t);
        let left_col = lerp_color(base, lerp_color(theme.surface, theme.accent, 0.16), active_t);
        let right_col = lerp_color(base, lerp_color(theme.surface, theme.accent, 0.30), active_t);
        paint_rounded_h_gradient(painter, rect, RADIUS_MD as f32, left_col, right_col);
        painter.rect_stroke(
            rect,
            CornerRadius::same(RADIUS_MD),
            Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(
                    theme.accent.r(),
                    theme.accent.g(),
                    theme.accent.b(),
                    (125.0 * active_t) as u8,
                ),
            ),
            StrokeKind::Inside,
        );
    } else {
        let bg = lerp_color(theme.surface, theme.surface_elevated, hover_t);
        painter.rect_filled(rect, CornerRadius::same(RADIUS_MD), bg);
    }

    let art_rect = Rect::from_min_size(rect.min, Vec2::splat(h));
    if is_liked_tile {
        crate::ui::theme::paint_rounded_diag_gradient(
            ui.painter(),
            art_rect,
            RADIUS_MD as f32,
            theme.accent,
            Color32::from_rgb(56, 40, 128),
        );
        paint_icon(ui.painter(), art_rect.center(), 22.0, Icon::HeartFilled, Color32::WHITE);
    } else {
        images.paint_artwork(ui, art_rect, artwork_url, RADIUS_MD, theme, rt);
    }

    let painter = ui.painter();
    let fab_space = if is_active || hover_t > 0.08 { 46.0 } else { 14.0 };
    let text_clip = Rect::from_min_max(
        Pos2::new(art_rect.right() + 12.0, rect.top() + 4.0),
        Pos2::new((rect.right() - fab_space).max(art_rect.right() + 30.0), rect.bottom() - 4.0),
    );
    let title_font = typography::font_semibold(13.2);
    let title_txt = ellipsize(painter, title, title_font.clone(), text_clip.width());
    painter.with_clip_rect(text_clip).text(
        Pos2::new(text_clip.left(), rect.center().y),
        egui::Align2::LEFT_CENTER,
        title_txt,
        title_font,
        if is_active {
            Color32::from_rgb(192, 174, 255)
        } else {
            theme.text_primary
        },
    );

    if hover_t > 0.06 || is_active {
        let alpha_f = if is_active { 1.0 } else { hover_t };
        let alpha = (alpha_f * 255.0) as u8;
        let fab_col = if fab_resp.hovered() {
            theme.accent_hover
        } else {
            theme.accent
        };
        painter.circle_filled(
            Pos2::new(play_c.x, play_c.y + 2.0),
            16.5,
            Color32::from_rgba_unmultiplied(0, 0, 0, (110.0 * alpha_f) as u8),
        );
        painter.circle_filled(
            play_c,
            16.0,
            Color32::from_rgba_unmultiplied(fab_col.r(), fab_col.g(), fab_col.b(), alpha),
        );
        paint_icon(
            painter,
            play_c,
            12.0,
            if is_active && is_playing {
                Icon::Pause
            } else {
                Icon::Play
            },
            Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
        );
    }

    if resp.secondary_clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            return ShortcutTileAction::ContextMenu(pos);
        }
    }
    if fab_resp.clicked() {
        return ShortcutTileAction::PlayToggle;
    }
    if resp.clicked() {
        return ShortcutTileAction::Open;
    }
    ShortcutTileAction::None
}

pub fn quick_pick_tile(
    ui: &mut Ui,
    theme: &Theme,
    images: &mut ImageCache,
    rt: &tokio::runtime::Handle,
    track: &Track,
    is_active: bool,
    is_playing: bool,
    width: f32,
) -> Response {
    // Matches .quick-tile in Image 1: full-bleed 56x56 left artwork, single centered bold title,
    // rich violet active surface + glowing circular Pause/Play FAB!
    let h = 56.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, h), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let hover_t = animate_bool(ui.ctx(), resp.id.with("qph"), resp.hovered(), SPEED_FAST);
    let active_t = animate_bool(ui.ctx(), resp.id.with("qpa"), is_active, SPEED_NORMAL);

    let painter = ui.painter();
    if active_t > 0.01 {
        // Silky-smooth GPU per-pixel interpolated horizontal gradient — ZERO vertical seams!
        let base = lerp_color(theme.surface, theme.surface_elevated, hover_t);
        let left_col = lerp_color(base, lerp_color(theme.surface, theme.accent, 0.18), active_t);
        let right_col = lerp_color(base, lerp_color(theme.surface, theme.accent, 0.34), active_t);
        paint_rounded_h_gradient(painter, rect, RADIUS_MD as f32, left_col, right_col);
        painter.rect_stroke(
            rect,
            CornerRadius::same(RADIUS_MD),
            Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(
                    theme.accent.r(),
                    theme.accent.g(),
                    theme.accent.b(),
                    (135.0 * active_t) as u8,
                ),
            ),
            StrokeKind::Inside,
        );
    } else {
        let bg = lerp_color(theme.surface, theme.surface_elevated, hover_t);
        painter.rect_filled(rect, CornerRadius::same(RADIUS_MD), bg);
    }

    // Full-bleed flush square artwork on left edge
    let art_rect = Rect::from_min_size(rect.min, Vec2::splat(h));
    images.paint_artwork(ui, art_rect, track.artwork_url.as_deref(), RADIUS_MD, theme, rt);

    let painter = ui.painter();
    let fab_space = if is_active || hover_t > 0.08 { 46.0 } else { 14.0 };
    let text_clip = Rect::from_min_max(
        Pos2::new(art_rect.right() + 12.0, rect.top() + 4.0),
        Pos2::new((rect.right() - fab_space).max(art_rect.right() + 30.0), rect.bottom() - 4.0),
    );
    let title_font = typography::font_semibold(13.2);
    let title_txt = ellipsize(painter, &track.title, title_font.clone(), text_clip.width());
    painter.with_clip_rect(text_clip).text(
        Pos2::new(text_clip.left(), rect.center().y),
        egui::Align2::LEFT_CENTER,
        title_txt,
        title_font,
        if is_active {
            Color32::from_rgb(192, 174, 255)
        } else {
            theme.text_primary
        },
    );

    if hover_t > 0.06 || is_active {
        let play_c = Pos2::new(rect.right() - 24.0, rect.center().y);
        let alpha_f = if is_active { 1.0 } else { hover_t };
        let alpha = (alpha_f * 255.0) as u8;
        if is_active {
            painter.circle_filled(
                play_c,
                20.0,
                Color32::from_rgba_unmultiplied(theme.accent.r(), theme.accent.g(), theme.accent.b(), 64),
            );
        }
        painter.circle_filled(
            play_c,
            16.5,
            Color32::from_rgba_unmultiplied(theme.accent.r(), theme.accent.g(), theme.accent.b(), alpha),
        );
        paint_icon(
            painter,
            play_c,
            12.0,
            if is_active && is_playing { Icon::Pause } else { Icon::Play },
            Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
        );
    }
    resp
}

/// Sleek restrained neutral dark-glass status pill (zero muddy neon colors!).
pub fn status_badge(ui: &mut Ui, label: &str, dot_color: Color32) {
    let font = typography::font_semibold(10.5);
    let g = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE);
    let w = g.size().x + 26.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::hover());
    let p = ui.painter();
    p.rect(
        rect,
        CornerRadius::same(11),
        Color32::from_rgba_unmultiplied(255, 255, 255, 14),
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 26)),
        StrokeKind::Inside,
    );
    p.circle_filled(Pos2::new(rect.left() + 10.0, rect.center().y), 3.0, dot_color);
    p.galley(
        Pos2::new(rect.left() + 17.5, rect.center().y - g.size().y * 0.5),
        g,
        Color32::from_rgb(220, 220, 232),
    );
}

pub fn empty_state(ui: &mut Ui, theme: &Theme, icon: Icon, title: &str, subtitle: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(48.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(52.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 26.0, theme.surface_elevated);
        paint_icon(ui.painter(), rect.center(), 22.0, icon, theme.text_muted);
        ui.add_space(MD);
        ui.label(typography::section(title, theme.text_primary));
        if !subtitle.is_empty() {
            ui.add_space(XS);
            ui.label(typography::secondary(subtitle, theme.text_secondary));
        }
        ui.add_space(32.0);
    });
}

pub fn format_time(secs: f64) -> String {
    if !secs.is_finite() || secs <= 0.0 {
        return "0:00".to_string();
    }
    let total = secs.floor() as u64;
    let m = total / 60;
    let s = total % 60;
    format!("{m}:{s:02}")
}

pub fn format_bytes(bytes: u64) -> String {
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    if bytes as f64 >= GB {
        format!("{:.2} GB", bytes as f64 / GB)
    } else {
        format!("{:.1} MB", bytes as f64 / MB)
    }
}
