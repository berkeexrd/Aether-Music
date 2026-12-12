//! Centralized design system tokens matching Aether Music's dark glass aesthetic.

use egui::{Color32, CornerRadius, Margin, Pos2, Rect, Stroke, Style, Visuals};

pub const XS: f32 = 4.0;
pub const SM: f32 = 8.0;
pub const MD: f32 = 12.0;
pub const LG: f32 = 16.0;
pub const XL: f32 = 24.0;
pub const XXL: f32 = 32.0;

pub const RADIUS_XS: u8 = 4;
pub const RADIUS_SM: u8 = 6;
pub const RADIUS_MD: u8 = 8;
pub const RADIUS_LG: u8 = 10;
pub const RADIUS_XL: u8 = 12;

pub const HEIGHT_COMPACT: f32 = 30.0;
pub const HEIGHT_STANDARD: f32 = 36.0;
pub const HEIGHT_LARGE: f32 = 42.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccentPreset {
    Violet,
    Emerald,
    Cyan,
    Rose,
    Amber,
}

impl AccentPreset {
    pub const ALL: [AccentPreset; 5] = [
        AccentPreset::Violet,
        AccentPreset::Emerald,
        AccentPreset::Cyan,
        AccentPreset::Rose,
        AccentPreset::Amber,
    ];

    pub fn name(self) -> &'static str {
        match self {
            AccentPreset::Violet => "Aether Violet",
            AccentPreset::Emerald => "Emerald",
            AccentPreset::Cyan => "Cyan",
            AccentPreset::Rose => "Rose",
            AccentPreset::Amber => "Amber",
        }
    }

    pub fn color(self) -> Color32 {
        match self {
            AccentPreset::Violet => Color32::from_rgb(124, 92, 255),
            AccentPreset::Emerald => Color32::from_rgb(30, 215, 96),
            AccentPreset::Cyan => Color32::from_rgb(56, 189, 248),
            AccentPreset::Rose => Color32::from_rgb(244, 63, 94),
            AccentPreset::Amber => Color32::from_rgb(245, 158, 11),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub bg_void: Color32,
    pub shell: Color32,
    pub surface: Color32,
    pub surface_elevated: Color32,
    pub surface_hover: Color32,
    pub surface_active: Color32,
    pub surface_overlay: Color32,

    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub text_disabled: Color32,

    pub border: Color32,
    pub border_subtle: Color32,
    pub border_hover: Color32,

    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_soft_bg: Color32,
    pub accent_soft_border: Color32,
    pub accent_muted: Color32,
    pub accent_glow: Color32,

    pub success: Color32,
    pub warning: Color32,
    pub error: Color32,
    pub info: Color32,
}

impl Theme {
    pub fn from_accent(preset: AccentPreset) -> Self {
        let accent = preset.color();
        let accent_hover = brighten(accent, 18);
        let accent_muted = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 34);
        let accent_soft_bg = lerp_color(Color32::from_rgb(18, 18, 25), accent, 0.14);
        let accent_soft_border = lerp_color(Color32::from_rgb(34, 34, 48), accent, 0.36);
        let accent_glow = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 26);

        Self {
            bg_void: Color32::from_rgb(11, 11, 15),           // --bg #0b0b0f
            shell: Color32::from_rgb(18, 18, 24),             // --bg-elevated #121218
            surface: Color32::from_rgb(22, 22, 29),           // --bg-panel #16161d
            surface_elevated: Color32::from_rgb(30, 30, 39),  // --bg-hover #1e1e27
            surface_hover: Color32::from_rgb(34, 34, 44),
            surface_active: Color32::from_rgb(38, 38, 47),    // --bg-active #26262f
            surface_overlay: Color32::from_rgb(20, 20, 27),

            text_primary: Color32::from_rgb(244, 244, 247),   // --text #f4f4f7
            text_secondary: Color32::from_rgb(168, 168, 184), // --text-secondary #a8a8b8
            text_muted: Color32::from_rgb(111, 111, 128),     // --text-tertiary #6f6f80
            text_disabled: Color32::from_rgb(72, 74, 88),

            border: Color32::from_rgb(41, 41, 52),            // --border-strong ~12%
            border_subtle: Color32::from_rgb(27, 27, 36),     // --border ~7%
            border_hover: Color32::from_rgb(56, 56, 72),

            accent,
            accent_hover,
            accent_soft_bg,
            accent_soft_border,
            accent_muted,
            accent_glow,

            success: Color32::from_rgb(63, 185, 132),
            warning: Color32::from_rgb(245, 165, 36),
            error: Color32::from_rgb(255, 92, 124),
            info: Color32::from_rgb(56, 189, 248),
        }
    }

    pub fn apply_to_ctx(&self, ctx: &egui::Context) {
        let mut style: Style = (*ctx.style()).clone();
        let mut visuals = Visuals::dark();

        visuals.override_text_color = Some(self.text_primary);
        visuals.panel_fill = self.bg_void;
        visuals.window_fill = self.surface_overlay;
        visuals.extreme_bg_color = Color32::from_rgb(15, 15, 22);
        visuals.faint_bg_color = self.surface;
        visuals.window_corner_radius = CornerRadius::same(RADIUS_XL);
        visuals.window_stroke = Stroke::new(1.0, self.border);
        visuals.menu_corner_radius = CornerRadius::same(RADIUS_LG);
        visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(self.accent.r(), self.accent.g(), self.accent.b(), 95);
        visuals.selection.stroke = Stroke::new(1.0, self.accent);
        visuals.text_cursor.stroke = Stroke::new(1.6, self.accent_hover);

        visuals.widgets.noninteractive.bg_fill = self.surface;
        visuals.widgets.noninteractive.weak_bg_fill = self.surface;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, self.border_subtle);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, self.text_secondary);
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(RADIUS_MD);

        visuals.widgets.inactive.bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 22);
        visuals.widgets.inactive.weak_bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 18);
        visuals.widgets.inactive.bg_stroke = Stroke::NONE;
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, self.text_primary);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(RADIUS_MD);

        visuals.widgets.hovered.bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 48);
        visuals.widgets.hovered.weak_bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 38);
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, self.border_hover);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, self.text_primary);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(RADIUS_MD);

        visuals.widgets.active.bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 68);
        visuals.widgets.active.weak_bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 52);
        visuals.widgets.active.bg_stroke = Stroke::new(1.0, self.accent);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0, self.text_primary);
        visuals.widgets.active.corner_radius = CornerRadius::same(RADIUS_MD);

        style.visuals = visuals;
        style.spacing.item_spacing = egui::vec2(SM, SM);
        style.spacing.window_margin = Margin::same(16);
        style.spacing.scroll = egui::style::ScrollStyle {
            bar_width: 4.5,
            bar_inner_margin: 3.0,
            bar_outer_margin: 2.0,
            floating: true,
            floating_width: 4.5,
            floating_allocated_width: 0.0,
            foreground_color: false,
            ..Default::default()
        };
        ctx.set_style(style);
    }
}

/// True GPU per-pixel interpolated horizontal gradient inside a rounded rectangle (zero seams!).
pub fn paint_rounded_h_gradient(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    left_col: Color32,
    right_col: Color32,
) {
    let r = radius.min(rect.width() * 0.5).min(rect.height() * 0.5).max(0.0);
    let w = rect.width().max(1.0);
    let color_at = |x: f32| {
        let t = ((x - rect.left()) / w).clamp(0.0, 1.0);
        lerp_color(left_col, right_col, t)
    };

    let mut ring: Vec<Pos2> = Vec::with_capacity(32);
    let corners = [
        (Pos2::new(rect.right() - r, rect.top() + r), -std::f32::consts::FRAC_PI_2, 0.0),
        (Pos2::new(rect.right() - r, rect.bottom() - r), 0.0, std::f32::consts::FRAC_PI_2),
        (Pos2::new(rect.left() + r, rect.bottom() - r), std::f32::consts::FRAC_PI_2, std::f32::consts::PI),
        (Pos2::new(rect.left() + r, rect.top() + r), std::f32::consts::PI, 1.5 * std::f32::consts::PI),
    ];
    for (c, a0, a1) in corners {
        let segs = 6;
        for i in 0..=segs {
            let a = a0 + (a1 - a0) * (i as f32 / segs as f32);
            ring.push(Pos2::new(c.x + a.cos() * r, c.y + a.sin() * r));
        }
    }

    let mut mesh = egui::Mesh::default();
    let center = rect.center();
    mesh.colored_vertex(center, color_at(center.x));
    for p in &ring {
        mesh.colored_vertex(*p, color_at(p.x));
    }
    let n = ring.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + ((i + 1) % n));
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// True GPU per-pixel vertical gradient trapezoid (for smooth EQ curve fill).
pub fn paint_v_gradient_quad(
    painter: &egui::Painter,
    top_left: Pos2,
    top_right: Pos2,
    bottom_y: f32,
    top_col: Color32,
    bot_col: Color32,
) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(top_left, top_col);
    mesh.colored_vertex(top_right, top_col);
    mesh.colored_vertex(Pos2::new(top_right.x, bottom_y), bot_col);
    mesh.colored_vertex(Pos2::new(top_left.x, bottom_y), bot_col);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}

/// True GPU per-pixel interpolated diagonal gradient inside a top-rounded banner rectangle (zero banding!).
pub fn paint_rounded_diag_gradient(
    painter: &egui::Painter,
    rect: Rect,
    top_radius: f32,
    top_left_col: Color32,
    bottom_right_col: Color32,
) {
    let r = top_radius.min(rect.width() * 0.5).min(rect.height() * 0.5).max(0.0);
    let w = rect.width().max(1.0);
    let h = rect.height().max(1.0);
    let color_at = |p: Pos2| {
        let tx = ((p.x - rect.left()) / w).clamp(0.0, 1.0);
        let ty = ((p.y - rect.top()) / h).clamp(0.0, 1.0);
        let t = (tx * 0.45 + ty * 0.72).clamp(0.0, 1.0);
        lerp_color(top_left_col, bottom_right_col, t)
    };

    let mut ring: Vec<Pos2> = Vec::with_capacity(24);
    let top_corners = [
        (Pos2::new(rect.right() - r, rect.top() + r), -std::f32::consts::FRAC_PI_2, 0.0),
    ];
    for (c, a0, a1) in top_corners {
        for i in 0..=6 {
            let a = a0 + (a1 - a0) * (i as f32 / 6.0);
            ring.push(Pos2::new(c.x + a.cos() * r, c.y + a.sin() * r));
        }
    }
    ring.push(Pos2::new(rect.right(), rect.bottom()));
    ring.push(Pos2::new(rect.left(), rect.bottom()));
    let tl = Pos2::new(rect.left() + r, rect.top() + r);
    for i in 0..=6 {
        let a = std::f32::consts::PI + std::f32::consts::FRAC_PI_2 * (i as f32 / 6.0);
        ring.push(Pos2::new(tl.x + a.cos() * r, tl.y + a.sin() * r));
    }

    let mut mesh = egui::Mesh::default();
    let center = rect.center();
    mesh.colored_vertex(center, color_at(center));
    for p in &ring {
        mesh.colored_vertex(*p, color_at(*p));
    }
    let n = ring.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + ((i + 1) % n));
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// True GPU per-pixel vertical ambient glow slice (zero banding, zero panel seams!).
/// Pass the shared `y_origin` (e.g. `0.0` for TopBar + CentralPanel) so adjacent panels
/// sample one continuous smooth curve with zero horizontal break.
pub fn paint_ambient_top_glow(
    painter: &egui::Painter,
    rect: Rect,
    accent: Color32,
    bg: Color32,
    height: f32,
    strength: f32,
) {
    paint_ambient_glow_slice(painter, rect, accent, bg, rect.top(), height, strength);
}

pub fn paint_ambient_glow_slice(
    painter: &egui::Painter,
    rect: Rect,
    accent: Color32,
    bg: Color32,
    y_origin: f32,
    total_height: f32,
    strength: f32,
) {
    let glow_end = y_origin + total_height.max(1.0);
    let y0 = rect.top();
    let y1 = rect.bottom().min(glow_end);
    if y1 <= y0 {
        return;
    }
    let top_color = lerp_color(bg, accent, strength.clamp(0.0, 0.30));
    let color_at_y = |y: f32| {
        let t = ((y - y_origin) / total_height.max(1.0)).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - t) * (1.0 - t);
        lerp_color(top_color, bg, eased)
    };
    let segs = 12usize;
    let mut mesh = egui::Mesh::default();
    for i in 0..=segs {
        let frac = i as f32 / segs as f32;
        let y = y0 + (y1 - y0) * frac;
        let c = color_at_y(y);
        mesh.colored_vertex(Pos2::new(rect.left(), y), c);
        mesh.colored_vertex(Pos2::new(rect.right(), y), c);
    }
    for i in 0..segs as u32 {
        let row = i * 2;
        mesh.add_triangle(row, row + 1, row + 3);
        mesh.add_triangle(row, row + 3, row + 2);
    }
    painter.add(egui::Shape::mesh(mesh));
}

pub fn brighten(c: Color32, delta: i16) -> Color32 {
    Color32::from_rgba_unmultiplied(
        (c.r() as i16 + delta).clamp(0, 255) as u8,
        (c.g() as i16 + delta).clamp(0, 255) as u8,
        (c.b() as i16 + delta).clamp(0, 255) as u8,
        c.a(),
    )
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { ((x as f32) + (y as f32 - x as f32) * t).round() as u8 };
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}
