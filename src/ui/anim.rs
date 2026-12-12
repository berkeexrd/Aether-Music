//! Persistent micro-animation helpers keyed by stable `egui::Id`.

use egui::{Color32, Context, Id};

use crate::ui::theme::lerp_color;

pub const SPEED_FAST: f32 = 0.10;
pub const SPEED_NORMAL: f32 = 0.16;
pub const SPEED_SLOW: f32 = 0.22;

pub fn animate_bool(ctx: &Context, id: Id, active: bool, duration: f32) -> f32 {
    ctx.animate_bool_with_time(id, active, duration)
}

pub fn animate_value(ctx: &Context, id: Id, target: f32, duration: f32) -> f32 {
    ctx.animate_value_with_time(id, target, duration)
}

pub fn animate_float(ctx: &Context, id: Id, target: f32, duration: f32) -> f32 {
    ctx.animate_value_with_time(id, target, duration)
}

pub fn animate_color(ctx: &Context, id: Id, active: bool, off: Color32, on: Color32, duration: f32) -> Color32 {
    let t = animate_bool(ctx, id, active, duration);
    lerp_color(off, on, t)
}
