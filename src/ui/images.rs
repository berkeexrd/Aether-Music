//! Centralized GPU texture cache with rounded artwork clipping & fallback.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use egui::{Color32, ColorImage, Context, CornerRadius, Pos2, Rect, TextureHandle, TextureOptions, Ui};

use crate::ui::icons::{paint_icon, Icon};
use crate::ui::theme::Theme;

const APP_LOGO_PNG: &[u8] = include_bytes!("../../assets/icon.png");

struct DecodedImage {
    url: String,
    image: ColorImage,
}

pub struct ImageCache {
    textures: HashMap<String, TextureHandle>,
    in_flight: HashSet<String>,
    failed: HashSet<String>,
    tx: Sender<DecodedImage>,
    rx: Receiver<DecodedImage>,
    http: reqwest::Client,
    logo: Option<TextureHandle>,
}

impl ImageCache {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let http = reqwest::Client::builder()
            .local_address(std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED))
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(15))
            .build()
            .expect("image http client");
        Self {
            textures: HashMap::new(),
            in_flight: HashSet::new(),
            failed: HashSet::new(),
            tx,
            rx,
            http,
            logo: None,
        }
    }

    pub fn poll_uploads(&mut self, ctx: &Context) {
        if self.logo.is_none() {
            if let Ok(dyn_img) = image::load_from_memory(APP_LOGO_PNG) {
                let rgba = dyn_img.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let ci = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                self.logo = Some(ctx.load_texture("aether_logo", ci, TextureOptions::LINEAR));
            }
        }

        let mut uploaded = 0;
        while let Ok(item) = self.rx.try_recv() {
            self.in_flight.remove(&item.url);
            if self.textures.len() > 420 {
                let drop_keys: Vec<String> = self.textures.keys().take(80).cloned().collect();
                for k in drop_keys {
                    self.textures.remove(&k);
                }
            }
            let handle = ctx.load_texture(&item.url, item.image, TextureOptions::LINEAR);
            self.textures.insert(item.url, handle);
            uploaded += 1;
            if uploaded >= 12 {
                break;
            }
        }
        if uploaded > 0 {
            ctx.request_repaint();
        }
    }

    pub fn logo_texture(&self) -> Option<&TextureHandle> {
        self.logo.as_ref()
    }

    pub fn get_or_fetch(
        &mut self,
        url: &str,
        rt: &tokio::runtime::Handle,
        ctx: &Context,
    ) -> Option<&TextureHandle> {
        if url.trim().is_empty() || self.failed.contains(url) {
            return None;
        }
        if self.textures.contains_key(url) {
            return self.textures.get(url);
        }
        if !self.in_flight.contains(url) {
            self.in_flight.insert(url.to_string());
            let target = upgrade_artwork_url(url);
            let key = url.to_string();
            let http = self.http.clone();
            let tx = self.tx.clone();
            let repaint_ctx = ctx.clone();

            rt.spawn(async move {
                let bytes = if target.starts_with("http://") || target.starts_with("https://") {
                    match http.get(&target).send().await {
                        Ok(resp) if resp.status().is_success() => resp.bytes().await.ok(),
                        _ => None,
                    }
                } else {
                    tokio::fs::read(&target).await.ok().map(Into::into)
                };

                if let Some(raw) = bytes {
                    if let Ok(dyn_img) = image::load_from_memory(&raw) {
                        let resized = if dyn_img.width() > 1100 || dyn_img.height() > 700 {
                            dyn_img.thumbnail(1100, 700)
                        } else {
                            dyn_img
                        };
                        let rgba = resized.to_rgba8();
                        let size = [rgba.width() as usize, rgba.height() as usize];
                        let ci = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                        let _ = tx.send(DecodedImage { url: key, image: ci });
                        repaint_ctx.request_repaint();
                    }
                }
            });
        }
        None
    }

    pub fn paint_artwork(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        url: Option<&str>,
        rounding: u8,
        theme: &Theme,
        rt: &tokio::runtime::Handle,
    ) {
        let cr = CornerRadius::same(rounding);
        ui.painter().rect_filled(rect, cr, theme.surface_elevated);

        if let Some(u) = url.filter(|s| !s.trim().is_empty()) {
            if let Some(tex) = self.get_or_fetch(u, rt, ui.ctx()) {
                let ts = tex.size_vec2();
                let target_aspect = rect.width() / rect.height().max(1.0);
                let img_aspect = ts.x / ts.y.max(1.0);
                let uv = if img_aspect > target_aspect {
                    let frac = target_aspect / img_aspect;
                    let pad = (1.0 - frac) * 0.5;
                    Rect::from_min_max(Pos2::new(pad, 0.0), Pos2::new(1.0 - pad, 1.0))
                } else {
                    let frac = img_aspect / target_aspect;
                    let pad = (1.0 - frac) * 0.5;
                    Rect::from_min_max(Pos2::new(0.0, pad), Pos2::new(1.0, 1.0 - pad))
                };
                ui.painter().add(
                    egui::epaint::RectShape::filled(rect, cr, Color32::WHITE)
                        .with_texture(tex.id(), uv),
                );
                return;
            }
        }

        paint_icon(
            ui.painter(),
            rect.center(),
            (rect.width() * 0.34).clamp(14.0, 36.0),
            Icon::MusicNote,
            theme.text_muted,
        );
    }

    pub fn paint_avatar(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        url: Option<&str>,
        name: &str,
        color_hex: &str,
        rt: &tokio::runtime::Handle,
    ) {
        let radius = (rect.width().min(rect.height()) * 0.5).min(120.0) as u8;
        let cr = CornerRadius::same(radius);
        let fallback_bg = parse_hex_color(color_hex);

        if let Some(u) = url.filter(|s| !s.trim().is_empty()) {
            if let Some(tex) = self.get_or_fetch(u, rt, ui.ctx()) {
                let ts = tex.size_vec2();
                let target_aspect = rect.width() / rect.height().max(1.0);
                let img_aspect = ts.x / ts.y.max(1.0);
                let uv = if img_aspect > target_aspect {
                    let frac = target_aspect / img_aspect;
                    let pad = (1.0 - frac) * 0.5;
                    Rect::from_min_max(Pos2::new(pad, 0.0), Pos2::new(1.0 - pad, 1.0))
                } else {
                    let frac = img_aspect / target_aspect;
                    let pad = (1.0 - frac) * 0.5;
                    Rect::from_min_max(Pos2::new(0.0, pad), Pos2::new(1.0, 1.0 - pad))
                };
                ui.painter().add(
                    egui::epaint::RectShape::filled(rect, cr, Color32::WHITE)
                        .with_texture(tex.id(), uv),
                );
                return;
            }
        }

        ui.painter().rect_filled(rect, cr, fallback_bg);
        let initial = name
            .trim()
            .chars()
            .next()
            .unwrap_or('A')
            .to_uppercase()
            .to_string();
        let font_sz = (rect.width() * 0.42).clamp(11.0, 38.0);
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            initial,
            crate::ui::typography::font_bold(font_sz),
            Color32::WHITE,
        );
    }

    pub fn paint_banner(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        url: Option<&str>,
        accent_hex: &str,
        rounding: u8,
        rt: &tokio::runtime::Handle,
    ) {
        let cr = CornerRadius::same(rounding);
        let accent = parse_hex_color(accent_hex);

        if let Some(u) = url.filter(|s| !s.trim().is_empty()) {
            if let Some(tex) = self.get_or_fetch(u, rt, ui.ctx()) {
                let ts = tex.size_vec2();
                let target_aspect = rect.width() / rect.height().max(1.0);
                let img_aspect = ts.x / ts.y.max(1.0);
                let uv = if img_aspect > target_aspect {
                    let frac = target_aspect / img_aspect;
                    let pad = (1.0 - frac) * 0.5;
                    Rect::from_min_max(Pos2::new(pad, 0.0), Pos2::new(1.0 - pad, 1.0))
                } else {
                    let frac = img_aspect / target_aspect;
                    let pad = (1.0 - frac) * 0.5;
                    Rect::from_min_max(Pos2::new(0.0, pad), Pos2::new(1.0, 1.0 - pad))
                };
                ui.painter().add(
                    egui::epaint::RectShape::filled(rect, cr, Color32::WHITE)
                        .with_texture(tex.id(), uv),
                );
                // Bottom readability gradient scrim
                let scrim = Rect::from_min_max(
                    Pos2::new(rect.left(), rect.bottom() - rect.height() * 0.55),
                    rect.max,
                );
                ui.painter().rect_filled(
                    scrim,
                    CornerRadius {
                        nw: 0,
                        ne: 0,
                        sw: rounding,
                        se: rounding,
                    },
                    Color32::from_rgba_unmultiplied(12, 12, 18, 150),
                );
                return;
            }
        }

        // Silky-smooth GPU per-pixel diagonal gradient (zero horizontal color banding!)
        let tl = crate::ui::theme::lerp_color(Color32::from_rgb(20, 20, 28), accent, 0.30);
        let br = Color32::from_rgb(18, 18, 25);
        crate::ui::theme::paint_rounded_diag_gradient(
            ui.painter(),
            rect,
            rounding as f32,
            tl,
            br,
        );
    }
}

pub fn parse_hex_color(hex: &str) -> Color32 {
    let h = hex.trim().trim_start_matches('#');
    if h.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&h[0..2], 16),
            u8::from_str_radix(&h[2..4], 16),
            u8::from_str_radix(&h[4..6], 16),
        ) {
            return Color32::from_rgb(r, g, b);
        }
    }
    Color32::from_rgb(124, 92, 255)
}

fn upgrade_artwork_url(url: &str) -> String {
    if url.contains("googleusercontent.com") || url.contains("ggpht.com") {
        if let Some(idx) = url.rfind("=w") {
            return format!("{}=w544-h544-l90-rj", &url[..idx]);
        }
        if let Some(idx) = url.rfind("=s") {
            return format!("{}=s544", &url[..idx]);
        }
    }
    url.to_string()
}
