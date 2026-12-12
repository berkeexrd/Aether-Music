//! Profile, dedicated Auth Modal, Settings, Right Contextual Drawer, Modals & Toasts.

use egui::{
    Align, Color32, CornerRadius, CursorIcon, Layout, Margin, Pos2, Rect, Sense, Stroke, StrokeKind,
    Ui, Vec2,
};

use crate::app::{AetherApp, ModalState, Route, SideDrawer, SidebarMenuTarget};
use crate::core::audio_devices::list_audio_outputs;
use crate::core::audio_engine::{eq_presets, EQ_BAND_LABELS};
use crate::core::i18n::{self, Language};
use crate::pages::home_search::render_track_list;
use crate::ui::anim::{animate_bool, animate_float, SPEED_FAST, SPEED_NORMAL};
use crate::ui::components::{
    button, chip, custom_slider, ellipsize, empty_state, format_bytes, format_time, icon_button,
    section_card, setting_row, status_badge, text_input, toggle, ButtonVariant,
};
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::images::parse_hex_color;
use crate::ui::theme::{
    lerp_color, paint_v_gradient_quad, AccentPreset, Theme, HEIGHT_COMPACT, HEIGHT_LARGE,
    HEIGHT_STANDARD, LG, MD, RADIUS_LG, RADIUS_MD, RADIUS_XL, SM, XL,
};
use crate::ui::typography;

const AVATAR_COLOR_PALETTE: [&str; 8] = [
    "#7c5cff", "#ff5c7c", "#3fb984", "#f5a524", "#38bdf8", "#c084fc", "#fb7185", "#34d399",
];

pub fn render_profile(app: &mut AetherApp, ui: &mut Ui, ctx: &egui::Context, theme: &Theme) {
    let s = i18n::strings(app.lang);

    if let Some(sess) = app.cloud_session.clone() {
        let mut trigger_upload: Option<&'static str> = None;
        let mut trigger_remove: Option<&'static str> = None;
        let mut do_save = false;
        let mut do_sync = false;
        let mut do_sign_out = false;

        // 1. Spotify/Aether Banner + Overlapping Circular Avatar Hero Card
        egui::Frame::NONE
            .fill(theme.surface)
            .stroke(Stroke::new(1.0, theme.border_subtle))
            .corner_radius(CornerRadius::same(16))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let card_w = ui.available_width();

                // Full-width top cover banner (172px)
                let (banner_rect, _) =
                    ui.allocate_exact_size(Vec2::new(card_w, 172.0), Sense::hover());
                app.images.paint_banner(
                    ui,
                    banner_rect,
                    sess.banner_url.as_deref(),
                    &sess.avatar_color,
                    16,
                    app.rt.handle(),
                );

                // Top-right banner tools overlaid inside banner_rect
                let tools_rect = Rect::from_min_max(
                    Pos2::new(banner_rect.right() - 220.0, banner_rect.top() + 12.0),
                    Pos2::new(banner_rect.right() - 12.0, banner_rect.top() + 44.0),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(tools_rect), |ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if sess.banner_url.is_some()
                            && icon_button(ui, theme, Icon::Trash, 28.0, false, false, "Kapağı Kaldır")
                                .clicked()
                        {
                            trigger_remove = Some("banner");
                        }
                        if button(
                            ui,
                            theme,
                            "Kapak Yükle",
                            Some(Icon::Image),
                            ButtonVariant::Secondary,
                            HEIGHT_COMPACT,
                        )
                        .clicked()
                        {
                            trigger_upload = Some("banner");
                        }
                    });
                });

                // Hero body below banner with overlapping 96px circular avatar
                egui::Frame::NONE
                    .inner_margin(Margin {
                        left: 24,
                        right: 24,
                        top: 14,
                        bottom: 20,
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            // Avatar placeholder width (actual avatar overlaps 38px up into banner!)
                            let (av_slot, _) =
                                ui.allocate_exact_size(Vec2::new(98.0, 66.0), Sense::hover());
                            let av_rect = Rect::from_min_size(
                                Pos2::new(av_slot.left(), av_slot.top() - 48.0),
                                Vec2::splat(96.0),
                            );
                            // Dark frame ring around circular avatar
                            ui.painter().circle_filled(av_rect.center(), 51.0, theme.surface);
                            app.images.paint_avatar(
                                ui,
                                av_rect,
                                sess.avatar_url.as_deref(),
                                &sess.display_name,
                                &sess.avatar_color,
                                app.rt.handle(),
                            );
                            ui.painter().circle_stroke(
                                av_rect.center(),
                                48.0,
                                Stroke::new(1.5, theme.border),
                            );

                            // Small camera button on bottom-right of avatar
                            let cam_rect = Rect::from_center_size(
                                Pos2::new(av_rect.right() - 12.0, av_rect.bottom() - 12.0),
                                Vec2::splat(28.0),
                            );
                            let cam_resp = ui
                                .interact(cam_rect, ui.id().with("upload_av_btn"), Sense::click())
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text("Profil Fotoğrafı Yükle");
                            ui.painter().circle_filled(
                                cam_rect.center(),
                                14.0,
                                if cam_resp.hovered() {
                                    theme.accent
                                } else {
                                    theme.surface_overlay
                                },
                            );
                            ui.painter().circle_stroke(
                                cam_rect.center(),
                                14.0,
                                Stroke::new(1.2, theme.border_hover),
                            );
                            paint_icon(
                                ui.painter(),
                                cam_rect.center(),
                                13.0,
                                Icon::Camera,
                                Color32::WHITE,
                            );
                            if cam_resp.clicked() && !app.profile_busy {
                                trigger_upload = Some("avatar");
                            }

                            ui.add_space(16.0);

                            // Identity column
                            ui.vertical(|ui| {
                                ui.label(typography::caption_strong("PROFİL", theme.text_muted));
                                ui.add_space(2.0);
                                ui.label(
                                    egui::RichText::new(&sess.display_name)
                                        .font(typography::font_bold(28.0))
                                        .color(theme.text_primary),
                                );
                                ui.label(typography::secondary(
                                    format!("@{}", sess.username),
                                    theme.text_secondary,
                                ));
                                if !sess.bio.trim().is_empty() {
                                    ui.add_space(4.0);
                                    ui.add(
                                        egui::Label::new(typography::body(
                                            &sess.bio,
                                            theme.text_secondary,
                                        ))
                                        .wrap(),
                                    );
                                }
                                ui.add_space(6.0);
                                let meta = format!(
                                    "{} takipçi  ·  {} takip  ·  {} çalma listesi",
                                    app.cloud_stats.followers,
                                    app.cloud_stats.following,
                                    app.playlists.len()
                                );
                                ui.label(typography::caption_strong(meta, theme.text_muted));
                            });

                            // Right-aligned profile action buttons
                            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                                if button(
                                    ui,
                                    theme,
                                    s.sign_out,
                                    Some(Icon::LogOut),
                                    ButtonVariant::Danger,
                                    HEIGHT_COMPACT,
                                )
                                .clicked()
                                {
                                    do_sign_out = true;
                                }
                                if button(
                                    ui,
                                    theme,
                                    "Senkronize Et",
                                    Some(Icon::Refresh),
                                    ButtonVariant::Ghost,
                                    HEIGHT_COMPACT,
                                )
                                .clicked()
                                {
                                    do_sync = true;
                                }
                                if button(
                                    ui,
                                    theme,
                                    if app.profile_editing { "Kapat" } else { "Profili Düzenle" },
                                    Some(Icon::Edit),
                                    ButtonVariant::Secondary,
                                    HEIGHT_COMPACT,
                                )
                                .clicked()
                                {
                                    app.profile_editing = !app.profile_editing;
                                    if app.profile_editing {
                                        app.edit_display_name = sess.display_name.clone();
                                        app.edit_bio = sess.bio.clone();
                                        app.edit_avatar_color = sess.avatar_color.clone();
                                    }
                                }
                            });
                        });
                    });
            });

        // 2. Collapsible Inline Profile Editor
        if app.profile_editing {
            ui.add_space(MD);
            section_card(ui, theme, "Profili Düzenle", |ui| {
                ui.horizontal_wrapped(|ui| {
                    if button(
                        ui,
                        theme,
                        "Profil Fotoğrafı Yükle",
                        Some(Icon::Camera),
                        ButtonVariant::Secondary,
                        HEIGHT_COMPACT,
                    )
                    .clicked()
                    {
                        trigger_upload = Some("avatar");
                    }
                    if sess.avatar_url.is_some()
                        && button(
                            ui,
                            theme,
                            "Avatarı Kaldır",
                            Some(Icon::Trash),
                            ButtonVariant::Ghost,
                            HEIGHT_COMPACT,
                        )
                        .clicked()
                    {
                        trigger_remove = Some("avatar");
                    }
                    if button(
                        ui,
                        theme,
                        "Kapak Görseli Yükle",
                        Some(Icon::Image),
                        ButtonVariant::Secondary,
                        HEIGHT_COMPACT,
                    )
                    .clicked()
                    {
                        trigger_upload = Some("banner");
                    }
                    if sess.banner_url.is_some()
                        && button(
                            ui,
                            theme,
                            "Kapağı Kaldır",
                            Some(Icon::Trash),
                            ButtonVariant::Ghost,
                            HEIGHT_COMPACT,
                        )
                        .clicked()
                    {
                        trigger_remove = Some("banner");
                    }
                });

                ui.add_space(MD);
                let fw = ui.available_width().min(480.0);
                ui.label(typography::caption_strong("Görünen Ad", theme.text_secondary));
                ui.add_space(4.0);
                text_input(ui, theme, "prof_dname", &mut app.edit_display_name, "Adın", fw, false);
                ui.add_space(10.0);

                ui.label(typography::caption_strong("Hakkında (Bio)", theme.text_secondary));
                ui.add_space(4.0);
                text_input(ui, theme, "prof_bio", &mut app.edit_bio, "Kendinden kısaca bahset...", fw, false);
                ui.add_space(12.0);

                ui.label(typography::caption_strong("Profil Rengi", theme.text_secondary));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    for hex in AVATAR_COLOR_PALETTE {
                        let col = parse_hex_color(hex);
                        let sel = app.edit_avatar_color.eq_ignore_ascii_case(hex);
                        let (r, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                        ui.painter().circle_filled(r.center(), 9.5, col);
                        if sel {
                            ui.painter()
                                .circle_stroke(r.center(), 12.2, Stroke::new(1.8, Color32::WHITE));
                        }
                        if resp.clicked() {
                            app.edit_avatar_color = hex.to_string();
                        }
                    }
                });

                ui.add_space(MD);
                ui.horizontal(|ui| {
                    if button(
                        ui,
                        theme,
                        if app.profile_busy { "Kaydediliyor..." } else { "Kaydet" },
                        Some(Icon::Check),
                        ButtonVariant::Primary,
                        HEIGHT_STANDARD,
                    )
                    .clicked()
                        && !app.profile_busy
                    {
                        do_save = true;
                    }
                    if button(ui, theme, s.cancel, None, ButtonVariant::Ghost, HEIGHT_STANDARD)
                        .clicked()
                    {
                        app.profile_editing = false;
                    }
                });
            });
        }

        if let Some(kind) = trigger_upload {
            app.upload_profile_media(kind, ctx);
        }
        if let Some(kind) = trigger_remove {
            app.remove_profile_media(kind, ctx);
        }
        if do_save {
            app.save_profile_edits(ctx);
        }
        if do_sync {
            app.sync_cloud_library(ctx);
            app.toast("Bulut profili ve kitaplık senkronize ediliyor...", false);
        }
        if do_sign_out {
            app.cloud_sign_out();
        }
    } else {
        ui.label(typography::hero(s.nav_profile, theme.text_primary));
        ui.add_space(MD);
        section_card(ui, theme, "Aether Cloud Hesabı", |ui| {
            ui.label(typography::secondary(
                "Beğenilerin, çalma listelerin, profil fotoğrafın ve dinleme geçmişin PC ve Android arasında otomatik senkronize olur.",
                theme.text_secondary,
            ));
            ui.add_space(MD);
            ui.horizontal(|ui| {
                if button(ui, theme, s.sign_in, Some(Icon::User), ButtonVariant::Primary, HEIGHT_STANDARD).clicked() {
                    app.auth_is_signup = false;
                    app.auth_message = None;
                    app.modal = ModalState::Auth;
                }
                if button(ui, theme, s.sign_up, Some(Icon::Plus), ButtonVariant::Secondary, HEIGHT_STANDARD).clicked() {
                    app.auth_is_signup = true;
                    app.auth_message = None;
                    app.modal = ModalState::Auth;
                }
            });
        });
    }

    ui.add_space(LG);

    // 3. Five-Column Clean Flat Metrics Row
    let plays_val = app.cloud_stats.plays.max(app.recent_tracks.len());
    let stats_items = [
        ("Beğenilen Şarkı", app.liked_tracks.len().to_string()),
        ("Çalma Listesi", app.playlists.len().to_string()),
        ("Toplam Dinleme", plays_val.to_string()),
        ("Takipçi", app.cloud_stats.followers.to_string()),
        ("Takip", app.cloud_stats.following.to_string()),
    ];
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = MD;
        let card_w = ((ui.available_width() - MD * 4.0) / 5.0).max(112.0);
        for (lbl, val) in stats_items {
            egui::Frame::NONE
                .fill(Color32::from_rgb(20, 20, 27))
                .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 11)))
                .corner_radius(CornerRadius::same(RADIUS_XL))
                .inner_margin(Margin::symmetric(14, 12))
                .show(ui, |ui| {
                    ui.set_width((card_w - 28.0).max(80.0));
                    ui.label(
                        egui::RichText::new(&val)
                            .font(typography::font_bold(22.0))
                            .color(theme.text_primary),
                    );
                    ui.add_space(2.0);
                    ui.label(typography::caption(lbl, theme.text_muted));
                });
        }
    });

    // 4. Birlikte Dinle (Jam) Room Card
    ui.add_space(LG);
    render_jam_card(app, ui, ctx, theme);

    // 5. Top Artists Circular Shelf (borderless Spotify-clean cards)
    if !app.cloud_top_artists.is_empty() {
        ui.add_space(XL);
        ui.label(typography::section("En Çok Dinlediğin Sanatçılar", theme.text_primary));
        ui.add_space(SM);
        let artists = app.cloud_top_artists.clone();
        let mut open_artist: Option<(Option<String>, String)> = None;
        egui::ScrollArea::horizontal()
            .id_salt("prof_top_artists")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    for a in &artists {
                        let card_w = 142.0;
                        let card_h = 184.0;
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
                        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                        let h = animate_bool(ui.ctx(), resp.id.with("pta"), resp.hovered(), SPEED_FAST);
                        let bg = lerp_color(
                            Color32::from_rgb(20, 20, 27),
                            Color32::from_rgb(30, 30, 40),
                            h,
                        );
                        ui.painter().rect_filled(rect, CornerRadius::same(RADIUS_XL), bg);
                        let sz = 104.0;
                        let av_rect = Rect::from_min_size(
                            Pos2::new(rect.center().x - sz * 0.5, rect.top() + 14.0),
                            Vec2::splat(sz),
                        );
                        app.images.paint_avatar(
                            ui,
                            av_rect,
                            a.artwork_url.as_deref(),
                            &a.name,
                            "#7c5cff",
                            app.rt.handle(),
                        );
                        let n_font = typography::font_semibold(typography::SIZE_BODY - 0.5);
                        let n_fit = ellipsize(ui.painter(), &a.name, n_font.clone(), card_w - 18.0);
                        ui.painter().text(
                            Pos2::new(rect.center().x, av_rect.bottom() + 20.0),
                            egui::Align2::CENTER_CENTER,
                            n_fit,
                            n_font,
                            theme.text_primary,
                        );
                        ui.painter().text(
                            Pos2::new(rect.center().x, av_rect.bottom() + 38.0),
                            egui::Align2::CENTER_CENTER,
                            format!("{} dinleme", a.play_count),
                            typography::font_regular(typography::SIZE_CAPTION),
                            theme.text_muted,
                        );
                        if resp.clicked() {
                            open_artist = Some((a.artist_id.clone(), a.name.clone()));
                        }
                    }
                });
                ui.add_space(6.0);
            });
        if let Some((aid_opt, name)) = open_artist {
            if let Some(aid) = aid_opt {
                app.navigate(Route::Artist(aid), ctx);
            } else {
                app.trigger_search(name, ctx);
            }
        }
    }

    // 5. User's Cloud Playlists Shelf (borderless Spotify-clean cards)
    if !app.playlists.is_empty() {
        ui.add_space(XL);
        ui.label(typography::section("Çalma Listelerin", theme.text_primary));
        ui.add_space(SM);
        let pls = app.playlists.clone();
        let mut open_pl: Option<String> = None;
        egui::ScrollArea::horizontal()
            .id_salt("prof_playlists")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    for pl in &pls {
                        let card_w = 166.0;
                        let card_h = 220.0;
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
                        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                        let h = animate_bool(ui.ctx(), resp.id.with("ppl"), resp.hovered(), SPEED_FAST);
                        let bg = lerp_color(
                            Color32::from_rgb(20, 20, 27),
                            Color32::from_rgb(30, 30, 40),
                            h,
                        );
                        ui.painter().rect_filled(rect, CornerRadius::same(RADIUS_XL), bg);
                        let art = Rect::from_min_size(
                            Pos2::new(rect.left() + 10.0, rect.top() + 10.0),
                            Vec2::splat(card_w - 20.0),
                        );
                        app.images.paint_artwork(
                            ui,
                            art,
                            pl.artwork_url.as_deref(),
                            RADIUS_LG,
                            theme,
                            app.rt.handle(),
                        );
                        let t_font = typography::font_semibold(typography::SIZE_BODY - 0.3);
                        let t_fit = ellipsize(ui.painter(), &pl.name, t_font.clone(), card_w - 20.0);
                        ui.painter().text(
                            Pos2::new(rect.left() + 10.0, art.bottom() + 17.0),
                            egui::Align2::LEFT_CENTER,
                            t_fit,
                            t_font,
                            theme.text_primary,
                        );
                        ui.painter().text(
                            Pos2::new(rect.left() + 10.0, art.bottom() + 35.0),
                            egui::Align2::LEFT_CENTER,
                            format!("{} şarkı", pl.track_count),
                            typography::font_regular(typography::SIZE_CAPTION),
                            theme.text_muted,
                        );
                        if resp.clicked() {
                            open_pl = Some(pl.id.clone());
                        }
                    }
                });
                ui.add_space(6.0);
            });
        if let Some(pid) = open_pl {
            app.navigate(Route::Playlist(pid), ctx);
        }
    }

    // 6. Recently Played
    if !app.recent_tracks.is_empty() {
        ui.add_space(XL);
        ui.label(typography::section(s.nav_recent, theme.text_primary));
        ui.add_space(SM);
        let rec: Vec<_> = app.recent_tracks.iter().take(10).cloned().collect();
        render_track_list(app, ui, ctx, theme, &rec, true);
    }
}

fn device_icon_for(name: &str) -> Icon {
    let low = name.to_ascii_lowercase();
    if low.contains("headphone")
        || low.contains("headset")
        || low.contains("kulakl")
        || low.contains("earbud")
        || low.contains("airpod")
        || low.contains("hyperx")
        || low.contains("razer")
        || low.contains("steelseries")
        || low.contains("logitech")
    {
        Icon::Headphones
    } else {
        Icon::Speaker
    }
}

fn settings_card_head(ui: &mut Ui, theme: &Theme, icon: Icon, title: &str, subtitle: Option<&str>) {
    ui.horizontal(|ui| {
        let (ir, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
        paint_icon(ui.painter(), ir.center(), 17.0, icon, theme.accent_hover);
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.label(typography::section(title, theme.text_primary));
            if let Some(sub) = subtitle {
                ui.label(typography::caption(sub, theme.text_muted));
            }
        });
    });
    ui.add_space(MD);
}

pub fn render_settings(app: &mut AetherApp, ui: &mut Ui, ctx: &egui::Context, theme: &Theme) {
    let s = i18n::strings(app.lang);
    ui.label(typography::hero(s.settings_title, theme.text_primary));
    ui.add_space(LG);

    // 1. Ses Kalitesi — 4-Column Quality Cards (exact SettingsPage.tsx!)
    section_card(ui, theme, "", |ui| {
        settings_card_head(
            ui,
            theme,
            Icon::Volume,
            "Ses Kalitesi",
            Some("Akış bitrate hedefi (saf AAC-LC / M4A)"),
        );
        let qualities = [
            ("low", "Düşük", "64 kbps • Veri tasarrufu"),
            ("normal", "Normal", "128 kbps • Dengeli"),
            ("high", "Yüksek", "256 kbps • Önerilen"),
            ("best", "En İyi", "Maksimum kalite"),
        ];
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let card_w = ((ui.available_width() - 30.0) / 4.0).max(115.0);
            for (code, title, sub) in qualities {
                let active = app.quality == code;
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, 64.0), Sense::click());
                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                let bg = if active {
                    theme.accent_soft_bg
                } else if resp.hovered() {
                    theme.surface_hover
                } else {
                    theme.surface_elevated
                };
                let bd = if active {
                    theme.accent
                } else {
                    theme.border_subtle
                };
                ui.painter().rect(
                    rect,
                    CornerRadius::same(RADIUS_LG),
                    bg,
                    Stroke::new(if active { 1.4 } else { 1.0 }, bd),
                    StrokeKind::Inside,
                );
                ui.painter().text(
                    Pos2::new(rect.left() + 14.0, rect.center().y - 9.0),
                    egui::Align2::LEFT_CENTER,
                    title,
                    typography::font_semibold(13.5),
                    if active { theme.accent_hover } else { theme.text_primary },
                );
                ui.painter().text(
                    Pos2::new(rect.left() + 14.0, rect.center().y + 10.0),
                    egui::Align2::LEFT_CENTER,
                    ellipsize(ui.painter(), sub, typography::font_regular(11.0), card_w - 22.0),
                    typography::font_regular(11.0),
                    theme.text_muted,
                );
                if resp.clicked() {
                    app.quality = code.to_string();
                }
            }
        });
    });

    ui.add_space(MD);

    // 2. Geçişler & Karıştırma (Mixing & Transitions — exact SettingsPage.tsx!)
    section_card(ui, theme, "", |ui| {
        settings_card_head(
            ui,
            theme,
            Icon::Blend,
            "Geçişler & Karıştırma (Mixing)",
            Some("Çift deck pürüzsüz crossfade, otomatik geçiş ve ses dengesi"),
        );

        let cf_lbl = if app.crossfade_secs < 0.5 {
            "Kapalı".to_string()
        } else {
            format!("{:.0} sn", app.crossfade_secs)
        };
        setting_row(
            ui,
            theme,
            "Crossfade Süresi",
            Some("Şarkılar arasında pürüzsüz ses geçişi (0–12 saniye)"),
            |ui| {
                ui.label(typography::caption_strong(&cf_lbl, theme.accent_hover));
                ui.add_space(8.0);
                let mut cf = app.crossfade_secs;
                if custom_slider(ui, theme, "settings_crossfade", &mut cf, 0.0..=12.0, 150.0).changed() {
                    app.crossfade_secs = cf.round();
                }
            },
        );
        ui.separator();

        setting_row(
            ui,
            theme,
            "Otomatik Karıştırma (Automix)",
            Some("Çalma listelerinde şarkı sonlarını yumuşakça birbirine bağla"),
            |ui| {
                toggle(ui, theme, &mut app.automix);
            },
        );
        ui.separator();

        setting_row(
            ui,
            theme,
            "Ses Normalizasyonu",
            Some("Yüksek sesli parçalarda yumuşak limiter ile dengeli ses seviyesi"),
            |ui| {
                if toggle(ui, theme, &mut app.eq.normalize).changed() {
                    app.audio.set_eq_settings(app.eq.clone());
                }
            },
        );
        ui.separator();

        setting_row(
            ui,
            theme,
            "Otomatik Oynatma (Autoplay)",
            Some("Sıra bittiğinde benzer şarkılardan radyo başlatarak devam et"),
            |ui| {
                toggle(ui, theme, &mut app.autoplay);
            },
        );
        ui.separator();

        let mut test_ad_now = false;
        setting_row(
            ui,
            theme,
            "Saatlik Aether FM Anonsu",
            Some("Her 1 saatlik kesintisiz dinlemede şarkı geçişinde radyo parodisi + yumuşak mix"),
            |ui| {
                if button(ui, theme, "Test Et", Some(Icon::Radio), ButtonVariant::Ghost, 26.0).clicked() {
                    test_ad_now = true;
                }
                ui.add_space(6.0);
                toggle(ui, theme, &mut app.radio_ad_enabled);
            },
        );
        if test_ad_now {
            app.trigger_radio_ad_preview(ctx);
        }
    });

    ui.add_space(MD);

    // 3. 10 Bantlı Ekolayzır (Full Vertical 10-Band EQ + Live Bézier Curve right inside Settings!)
    section_card(ui, theme, "", |ui| {
        settings_card_head(
            ui,
            theme,
            Icon::Equalizer,
            "Ekolayzır",
            Some("Gerçek zamanlı 10 bantlı Biquad DSP, preamp ve hazır profiller"),
        );
        render_equalizer_controls(app, ui, theme, false);
    });

    ui.add_space(MD);

    // 4. Ses Çıkış Aygıtları (Connect / Windows WASAPI Outputs)
    section_card(ui, theme, "", |ui| {
        ui.horizontal(|ui| {
            settings_card_head(
                ui,
                theme,
                Icon::Speaker,
                s.audio_outputs,
                Some("Kulaklık, hoparlör ve monitör ses çıkışları arasında anında geçiş yap"),
            );
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                if button(ui, theme, s.refresh, Some(Icon::Refresh), ButtonVariant::Ghost, HEIGHT_COMPACT).clicked() {
                    app.audio_outputs = list_audio_outputs().unwrap_or_default();
                }
            });
        });

        let outputs = app.audio_outputs.clone();
        let mut switch_to: Option<String> = None;
        for dev in &outputs {
            let bg = if dev.is_default {
                theme.accent_soft_bg
            } else {
                theme.surface_elevated
            };
            let border = if dev.is_default {
                theme.accent_soft_border
            } else {
                theme.border_subtle
            };
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::click());
            let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
            let fill = if !dev.is_default && resp.hovered() {
                theme.surface_hover
            } else {
                bg
            };
            ui.painter().rect(
                rect,
                CornerRadius::same(RADIUS_MD),
                fill,
                Stroke::new(1.0, border),
                StrokeKind::Inside,
            );
            paint_icon(
                ui.painter(),
                Pos2::new(rect.left() + 20.0, rect.center().y),
                16.0,
                device_icon_for(&dev.name),
                if dev.is_default { theme.accent_hover } else { theme.text_secondary },
            );
            let name_w = (rect.width() - 130.0).max(100.0);
            ui.painter().text(
                Pos2::new(rect.left() + 40.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                ellipsize(ui.painter(), &dev.name, typography::font_semibold(13.0), name_w),
                typography::font_semibold(13.0),
                theme.text_primary,
            );
            if dev.is_default {
                paint_icon(
                    ui.painter(),
                    Pos2::new(rect.right() - 22.0, rect.center().y),
                    15.0,
                    Icon::Check,
                    theme.success,
                );
            } else if resp.clicked() {
                switch_to = Some(dev.id.clone());
            }
            ui.add_space(5.0);
        }
        if let Some(id) = switch_to {
            app.switch_audio_output(&id);
        }
    });

    ui.add_space(MD);

    // 5. Ses Önbelleği (Disk Audio Cache up to 7 GB with usage progress bar & 6/7 GB quick chips)
    section_card(ui, theme, "", |ui| {
        settings_card_head(
            ui,
            theme,
            Icon::HardDrive,
            s.cache_label,
            Some("Tekrar dinlenen şarkıları diskten anında yükler (7 GB'a kadar)"),
        );

        let mut cache_en = app.cache_stats.enabled;
        setting_row(
            ui,
            theme,
            "Önbellek Etkin",
            Some("Çalınan parçaları yerel disk önbelleğinde tut"),
            |ui| {
                if toggle(ui, theme, &mut cache_en).changed() {
                    app.set_cache_enabled(cache_en);
                }
            },
        );
        ui.separator();

        let max_gb = (app.cache_stats.max_bytes / (1024 * 1024 * 1024)).clamp(1, 7) as f32;
        let mut slider_gb = max_gb;
        setting_row(
            ui,
            theme,
            "Önbellek Limiti",
            Some("Limit dolunca en eski parçalar otomatik temizlenir"),
            |ui| {
                ui.label(typography::caption_strong(format!("{:.0} GB", max_gb), theme.accent_hover));
                ui.add_space(8.0);
                if custom_slider(ui, theme, "cache_gb", &mut slider_gb, 1.0..=7.0, 140.0).changed() {
                    app.update_cache_max_gb(slider_gb.round() as u64);
                }
            },
        );
        ui.add_space(SM);

        // Storage usage bar box
        let max_bytes = app.cache_stats.max_bytes.max(1) as f32;
        let used_frac = (app.cache_stats.used_bytes as f32 / max_bytes).clamp(0.0, 1.0);
        egui::Frame::NONE
            .fill(theme.surface_elevated)
            .stroke(Stroke::new(1.0, theme.border_subtle))
            .corner_radius(CornerRadius::same(RADIUS_LG))
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let (bar_rect, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), Sense::hover());
                ui.painter().rect_filled(bar_rect, CornerRadius::same(3), theme.surface_active);
                let fill_w = (bar_rect.width() * used_frac).max(if app.cache_stats.used_bytes > 0 { 6.0 } else { 0.0 });
                if fill_w > 0.0 {
                    let fill_r = Rect::from_min_size(bar_rect.min, Vec2::new(fill_w, bar_rect.height()));
                    ui.painter().rect_filled(fill_r, CornerRadius::same(3), theme.accent);
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let info = format!(
                        "{} / {:.0} GB  •  {} şarkı",
                        format_bytes(app.cache_stats.used_bytes),
                        max_gb,
                        app.cache_stats.track_count
                    );
                    ui.label(typography::caption(info, theme.text_secondary));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(ui, theme, s.cache_clear, Some(Icon::Trash), ButtonVariant::Danger, 26.0).clicked() {
                            app.clear_audio_cache();
                        }
                        if button(ui, theme, "7 GB", None, if max_gb as u64 == 7 { ButtonVariant::Primary } else { ButtonVariant::Secondary }, 26.0).clicked() {
                            app.update_cache_max_gb(7);
                        }
                        if button(ui, theme, "6 GB", None, if max_gb as u64 == 6 { ButtonVariant::Primary } else { ButtonVariant::Secondary }, 26.0).clicked() {
                            app.update_cache_max_gb(6);
                        }
                    });
                });
            });
    });

    ui.add_space(MD);

    // 6. Discord Rich Presence
    section_card(ui, theme, "", |ui| {
        let st = app.discord.status();
        ui.horizontal(|ui| {
            settings_card_head(
                ui,
                theme,
                Icon::Gamepad,
                s.discord_label,
                Some("Dinlediğin şarkıyı kapak ve süre bilgisiyle Discord profilinde göster"),
            );
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                if button(ui, theme, "Bağlantıyı Test Et", Some(Icon::Refresh), ButtonVariant::Ghost, HEIGHT_COMPACT).clicked() {
                    app.sync_discord(true);
                }
                let (badge_txt, badge_col) = if st.connected {
                    ("BAĞLI", theme.success)
                } else {
                    ("HAZIR", theme.text_muted)
                };
                status_badge(ui, badge_txt, badge_col);
            });
        });

        setting_row(ui, theme, "Discord Rich Presence", Some("Aktif şarkıyı Discord'a ilet"), |ui| {
            if toggle(ui, theme, &mut app.discord_enabled).changed() {
                app.sync_discord(true);
            }
        });
        ui.separator();
        setting_row(ui, theme, "Geçen / Kalan Süreyi Göster", Some("Discord kartında canlı süre çubuğu"), |ui| {
            if toggle(ui, theme, &mut app.discord_show_timestamps).changed() {
                app.sync_discord(true);
            }
        });
        ui.separator();
        setting_row(ui, theme, "Dinleme Butonlarını Göster", Some("YouTube'da Dinle bağlantısı ekle"), |ui| {
            if toggle(ui, theme, &mut app.discord_show_buttons).changed() {
                app.sync_discord(true);
            }
        });
    });

    ui.add_space(MD);

    // 7. Görünüm & Dil
    section_card(ui, theme, "", |ui| {
        settings_card_head(ui, theme, Icon::Languages, "Görünüm & Dil", None);
        setting_row(ui, theme, s.language_label, Some("Arayüz dilini değiştir"), |ui| {
            if chip(ui, theme, "English", app.lang == Language::En).clicked() {
                app.lang = Language::En;
            }
            if chip(ui, theme, "Türkçe", app.lang == Language::Tr).clicked() {
                app.lang = Language::Tr;
            }
        });
        ui.separator();
        setting_row(
            ui,
            theme,
            s.accent_label,
            Some("Tüm vurgu, aktif menü ve oynatıcı renklerine uygulanır"),
            |ui| {
                for preset in AccentPreset::ALL.into_iter().rev() {
                    let selected = app.accent == preset;
                    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                    let resp = resp
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(preset.name());
                    ui.painter().circle_filled(rect.center(), 9.0, preset.color());
                    if selected {
                        ui.painter()
                            .circle_stroke(rect.center(), 12.0, Stroke::new(1.8, Color32::WHITE));
                    }
                    if resp.clicked() {
                        app.accent = preset;
                        Theme::from_accent(preset).apply_to_ctx(ctx);
                    }
                }
            },
        );
    });
}

// --------------------------------------------------- Right Contextual Drawer

pub fn render_side_drawer(app: &mut AetherApp, ui: &mut Ui, ctx: &egui::Context, theme: &Theme) {
    let s = i18n::strings(app.lang);
    let title = match app.drawer {
        SideDrawer::Lyrics => s.lyrics,
        SideDrawer::Queue => s.queue,
        SideDrawer::Equalizer => s.equalizer,
        SideDrawer::Outputs => s.audio_outputs,
        SideDrawer::Canvas => "Şimdi Çalıyor",
        SideDrawer::Friends => "Arkadaş Aktivitesi",
        SideDrawer::None => return,
    };

    ui.horizontal(|ui| {
        ui.label(typography::section(title, theme.text_primary));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_button(ui, theme, Icon::Close, 28.0, false, false, "Kapat").clicked() {
                app.drawer = SideDrawer::None;
            }
        });
    });
    ui.add_space(SM);
    ui.separator();
    ui.add_space(SM);

    match app.drawer {
        SideDrawer::Lyrics => render_lyrics_drawer(app, ui, theme),
        SideDrawer::Queue => render_queue_drawer(app, ui, ctx, theme),
        SideDrawer::Equalizer => render_eq_drawer(app, ui, theme),
        SideDrawer::Outputs => render_outputs_drawer(app, ui, theme),
        SideDrawer::Canvas => render_canvas_drawer(app, ui, ctx, theme),
        SideDrawer::Friends => render_friends_drawer(app, ui, ctx, theme),
        SideDrawer::None => {}
    }
}

fn render_canvas_drawer(app: &mut AetherApp, ui: &mut Ui, ctx: &egui::Context, theme: &Theme) {
    let Some(tr) = app.current_track().cloned() else {
        empty_state(ui, theme, Icon::Canvas, "Şu an çalan yok", "Bir şarkı çaldığında görsel sahne burada açılır.");
        return;
    };

    let liked = app.liked_ids.contains(&tr.id);
    let avail_w = ui.available_width();
    let mut open_album = false;
    let mut open_artist = false;

    // Clean Spotify-style Now Playing stage card
    egui::Frame::NONE
        .fill(Color32::from_rgb(20, 20, 27))
        .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 11)))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width((avail_w - 28.0).max(200.0));
            let art_sz = (ui.available_width()).clamp(200.0, 276.0);
            let (art_rect, _) = ui.allocate_exact_size(Vec2::splat(art_sz), Sense::hover());

            app.images.paint_artwork(
                ui,
                art_rect,
                tr.artwork_url.as_deref(),
                12,
                theme,
                app.rt.handle(),
            );
            ui.painter().rect_stroke(
                art_rect,
                CornerRadius::same(12),
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 14)),
                StrokeKind::Inside,
            );

            ui.add_space(14.0);
            ui.horizontal(|ui| {
                let text_w = (ui.available_width() - 36.0).max(120.0);
                ui.vertical(|ui| {
                    ui.set_width(text_w);
                    let tf = typography::font_bold(16.5);
                    let sf = typography::font_regular(13.0);
                    let t_fit = ellipsize(ui.painter(), &tr.title, tf.clone(), text_w);
                    let a_fit = ellipsize(ui.painter(), &tr.artist, sf.clone(), text_w);
                    let t_resp = ui
                        .add(
                            egui::Label::new(
                                egui::RichText::new(t_fit).font(tf).color(theme.text_primary),
                            )
                            .sense(Sense::click()),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand);
                    if t_resp.hovered() {
                        ui.painter().line_segment(
                            [
                                Pos2::new(t_resp.rect.left(), t_resp.rect.bottom() - 1.0),
                                Pos2::new(t_resp.rect.right(), t_resp.rect.bottom() - 1.0),
                            ],
                            Stroke::new(1.0, theme.text_primary),
                        );
                    }
                    if t_resp.clicked() {
                        open_album = true;
                    }
                    let a_resp = ui
                        .add(
                            egui::Label::new(
                                egui::RichText::new(a_fit).font(sf).color(theme.text_secondary),
                            )
                            .sense(Sense::click()),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand);
                    if a_resp.hovered() {
                        ui.painter().line_segment(
                            [
                                Pos2::new(a_resp.rect.left(), a_resp.rect.bottom() - 1.0),
                                Pos2::new(a_resp.rect.right(), a_resp.rect.bottom() - 1.0),
                            ],
                            Stroke::new(1.0, theme.text_secondary),
                        );
                    }
                    if a_resp.clicked() {
                        open_artist = true;
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(
                        ui,
                        theme,
                        if liked { Icon::HeartFilled } else { Icon::Heart },
                        32.0,
                        liked,
                        false,
                        "Beğen",
                    )
                    .clicked()
                    {
                        app.toggle_like(&tr);
                    }
                });
            });
        });

    if open_artist {
        if let Some(ref aid) = tr.artist_id {
            app.navigate(Route::Artist(aid.clone()), ctx);
        } else {
            app.trigger_search(tr.artist.clone(), ctx);
        }
    } else if open_album {
        if let Some(ref aid) = tr.album_id {
            app.navigate(Route::Album(aid.clone()), ctx);
        } else {
            app.trigger_search(tr.title.clone(), ctx);
        }
    }

    if tr.source == "youtube" {
        ui.add_space(MD);
        if button(
            ui,
            theme,
            "Şarkı Radyosu Başlat",
            Some(Icon::Radio),
            ButtonVariant::Secondary,
            HEIGHT_STANDARD,
        )
        .clicked()
        {
            app.start_radio(&tr, ctx);
        }
    }

    // Next Up Preview Card
    if let Some(next_tr) = app
        .current_index
        .and_then(|idx| app.queue.get(idx + 1))
        .cloned()
    {
        ui.add_space(LG);
        ui.label(typography::caption_strong("SIRADAKİ ŞARKI", theme.text_muted));
        ui.add_space(6.0);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(avail_w, 56.0), Sense::click());
        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
        ui.painter().rect(
            rect,
            CornerRadius::same(RADIUS_LG),
            if resp.hovered() { theme.surface_elevated } else { theme.surface },
            Stroke::new(1.0, theme.border_subtle),
            StrokeKind::Inside,
        );
        let art = Rect::from_min_size(Pos2::new(rect.left() + 8.0, rect.center().y - 20.0), Vec2::splat(40.0));
        app.images.paint_artwork(ui, art, next_tr.artwork_url.as_deref(), 6, theme, app.rt.handle());
        let tw = (rect.right() - art.right() - 20.0).max(60.0);
        let tf = typography::font_semibold(13.0);
        let sf = typography::font_regular(11.5);
        ui.painter().text(
            Pos2::new(art.right() + 10.0, rect.center().y - 8.0),
            egui::Align2::LEFT_CENTER,
            ellipsize(ui.painter(), &next_tr.title, tf.clone(), tw),
            tf,
            theme.text_primary,
        );
        ui.painter().text(
            Pos2::new(art.right() + 10.0, rect.center().y + 9.0),
            egui::Align2::LEFT_CENTER,
            ellipsize(ui.painter(), &next_tr.artist, sf.clone(), tw),
            sf,
            theme.text_secondary,
        );
        if resp.clicked() {
            app.skip_next(false, ctx);
        }
    }
}

fn render_jam_card(app: &mut AetherApp, ui: &mut Ui, ctx: &egui::Context, theme: &Theme) {
    let mut create_now = false;
    let mut join_now: Option<String> = None;
    let mut leave_now = false;
    let mut share_now = false;

    egui::Frame::NONE
        .fill(theme.surface)
        .stroke(Stroke::new(1.0, theme.border_subtle))
        .corner_radius(CornerRadius::same(RADIUS_XL))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if let Some(room) = app.jam_room.clone() {
                ui.horizontal(|ui| {
                    let (ir, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    paint_icon(
                        ui.painter(),
                        ir.center(),
                        14.0,
                        Icon::Wifi,
                        if room.connected { theme.success } else { theme.warning },
                    );
                    ui.label(typography::caption_strong(
                        if room.connected { "BİRLİKTE DİNLE • CANLI" } else { "BAĞLANIYOR..." },
                        if room.connected { theme.success } else { theme.warning },
                    ));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, theme, Icon::LogOut, 24.0, false, false, "Odadan Ayrıl").clicked() {
                            leave_now = true;
                        }
                    });
                });
                ui.add_space(8.0);
                // Clickable Invite Room Code Pill
                if button(
                    ui,
                    theme,
                    &format!("Oda Kodu: {}  (Kopyala)", room.code),
                    Some(Icon::Copy),
                    ButtonVariant::Secondary,
                    32.0,
                )
                .clicked()
                {
                    ctx.copy_text(room.code.clone());
                    app.toast("Jam oda kodu kopyalandı! Arkadaşına gönder.", false);
                }
                ui.add_space(8.0);
                ui.label(typography::caption(
                    format!("{} kişi dinliyor", room.members.len().max(1)),
                    theme.text_secondary,
                ));
                if !room.members.is_empty() {
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        for m in &room.members {
                            let (av, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                            app.images.paint_avatar(
                                ui,
                                av,
                                None,
                                &m.name,
                                &m.color,
                                app.rt.handle(),
                            );
                            let lbl = if m.is_host {
                                format!("{} ★", m.name)
                            } else {
                                m.name.clone()
                            };
                            ui.label(typography::caption(lbl, theme.text_primary));
                        }
                    });
                }
                if room.is_host && app.current_track().is_some() {
                    ui.add_space(8.0);
                    if button(
                        ui,
                        theme,
                        "Çalan Şarkıyı Paylaş",
                        Some(Icon::Radio),
                        ButtonVariant::Primary,
                        30.0,
                    )
                    .clicked()
                    {
                        share_now = true;
                    }
                }
            } else {
                ui.horizontal(|ui| {
                    let (ir, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                    paint_icon(ui.painter(), ir.center(), 15.0, Icon::Radio, theme.accent_hover);
                    ui.label(typography::body_strong("Birlikte Dinle (Jam)", theme.text_primary));
                });
                ui.add_space(2.0);
                ui.add(
                    egui::Label::new(typography::caption(
                        "Arkadaşını kodla davet et, aynı anda senkronize müzik dinleyin.",
                        theme.text_secondary,
                    ))
                    .wrap(),
                );
                ui.add_space(8.0);
                if button(
                    ui,
                    theme,
                    "Oda Başlat & Arkadaş Davet Et",
                    Some(Icon::Radio),
                    ButtonVariant::Primary,
                    32.0,
                )
                .clicked()
                {
                    create_now = true;
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let in_w = (ui.available_width() - 78.0).max(90.0);
                    let r = text_input(
                        ui,
                        theme,
                        "jam_code_in",
                        &mut app.jam_code_input,
                        "ODA KODU",
                        in_w,
                        false,
                    );
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if (button(ui, theme, "Katıl", None, ButtonVariant::Secondary, 32.0).clicked() || enter)
                        && app.jam_code_input.trim().len() >= 4
                    {
                        join_now = Some(app.jam_code_input.clone());
                    }
                });
            }
        });

    if create_now {
        app.create_jam_room(ctx);
    }
    if let Some(c) = join_now {
        app.join_jam_room(c, ctx);
    }
    if leave_now {
        app.leave_jam_room();
        app.toast("Jam odasından ayrıldın", false);
    }
    if share_now {
        app.share_current_track_to_jam();
    }
}

fn render_friends_drawer(app: &mut AetherApp, ui: &mut Ui, ctx: &egui::Context, theme: &Theme) {
    // Always show Jam (Birlikte Dinle / Invite Friends) right at the top!
    render_jam_card(app, ui, ctx, theme);
    ui.add_space(MD);

    if app.cloud_session.is_none() {
        empty_state(
            ui,
            theme,
            Icon::Users,
            "Aether Cloud Girişi Gerekli",
            "Arkadaşlarının ne dinlediğini görmek için bulut hesabına giriş yap.",
        );
        ui.vertical_centered(|ui| {
            if button(ui, theme, "Giriş Yap", Some(Icon::User), ButtonVariant::Primary, HEIGHT_STANDARD).clicked() {
                app.auth_is_signup = false;
                app.modal = ModalState::Auth;
            }
        });
        return;
    }

    let fw = ui.available_width();
    let search_resp = text_input(
        ui,
        theme,
        "friends_search",
        &mut app.user_search_query,
        "@kullanıcı adı ara...",
        fw,
        false,
    );
    if search_resp.changed() {
        app.search_cloud_users(ctx);
    }

    ui.add_space(MD);

    let mut toggle_follow: Option<(String, bool)> = None;
    let mut play_track_now: Option<crate::core::models::Track> = None;

    egui::ScrollArea::vertical().id_salt("friends_scroll").show(ui, |ui| {
        if !app.user_search_query.trim().is_empty() {
            ui.label(typography::caption_strong("KULLANICILAR", theme.text_muted));
            ui.add_space(6.0);
            let users = app.user_search_results.clone();
            if users.is_empty() {
                ui.label(typography::secondary("Kullanıcı bulunamadı.", theme.text_muted));
            } else {
                for u in &users {
                    egui::Frame::NONE
                        .fill(theme.surface)
                        .stroke(Stroke::new(1.0, theme.border_subtle))
                        .corner_radius(CornerRadius::same(RADIUS_MD))
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let (av, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                                app.images.paint_avatar(
                                    ui,
                                    av,
                                    u.avatar_url.as_deref(),
                                    &u.display_name,
                                    &u.avatar_color,
                                    app.rt.handle(),
                                );
                                ui.add_space(6.0);
                                ui.vertical(|ui| {
                                    ui.label(typography::body_strong(&u.display_name, theme.text_primary));
                                    ui.label(typography::caption(format!("@{}", u.username), theme.text_muted));
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let lbl = if u.is_following { "Takip" } else { "Takip Et" };
                                    let var = if u.is_following {
                                        ButtonVariant::Secondary
                                    } else {
                                        ButtonVariant::Primary
                                    };
                                    if button(ui, theme, lbl, None, var, 26.0).clicked() {
                                        toggle_follow = Some((u.id.clone(), !u.is_following));
                                    }
                                });
                            });
                        });
                    ui.add_space(6.0);
                }
            }
            ui.add_space(MD);
        }

        ui.horizontal(|ui| {
            ui.label(typography::caption_strong("TAKİP EDİLENLER", theme.text_muted));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_button(ui, theme, Icon::Refresh, 24.0, false, false, "Yenile").clicked() {
                    app.fetch_friends(ctx);
                }
            });
        });
        ui.add_space(6.0);

        if app.friends_loading && app.friend_activity.is_empty() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(typography::secondary("Yükleniyor...", theme.text_secondary));
            });
        } else if app.friend_activity.is_empty() {
            ui.label(typography::secondary(
                "Henüz kimseyi takip etmiyorsun. Yukarıdan kullanıcı arayıp takip edebilirsin.",
                theme.text_muted,
            ));
        } else {
            let list = app.friend_activity.clone();
            for item in &list {
                egui::Frame::NONE
                    .fill(theme.surface)
                    .stroke(Stroke::new(1.0, theme.border_subtle))
                    .corner_radius(CornerRadius::same(RADIUS_MD))
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (av, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                            app.images.paint_avatar(
                                ui,
                                av,
                                item.user.avatar_url.as_deref(),
                                &item.user.display_name,
                                &item.user.avatar_color,
                                app.rt.handle(),
                            );
                            ui.add_space(6.0);
                            let info_w = (ui.available_width() - 36.0).max(80.0);
                            ui.vertical(|ui| {
                                ui.set_width(info_w);
                                ui.label(typography::body_strong(&item.user.display_name, theme.text_primary));
                                if let Some(ref tr) = item.last_track {
                                    let line = ellipsize(
                                        ui.painter(),
                                        &format!("{} • {}", tr.title, tr.artist),
                                        typography::font_regular(11.5),
                                        info_w,
                                    );
                                    ui.label(typography::caption(line, theme.text_secondary));
                                } else {
                                    ui.label(typography::caption("Yakın zamanda dinleme yok", theme.text_muted));
                                }
                            });
                            if let Some(ref tr) = item.last_track {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if icon_button(ui, theme, Icon::Play, 28.0, false, false, "Çal").clicked() {
                                        play_track_now = Some(tr.clone());
                                    }
                                });
                            }
                        });
                    });
                ui.add_space(6.0);
            }
        }
    });

    if let Some((uid, follow)) = toggle_follow {
        app.toggle_follow_user(uid, follow, ctx);
    }
    if let Some(tr) = play_track_now {
        app.play_track(tr, None, ctx);
    }
}

fn render_lyrics_drawer(app: &mut AetherApp, ui: &mut Ui, theme: &Theme) {
    let s = i18n::strings(app.lang);
    if let Some(tr) = app.current_track() {
        let sub = ellipsize(
            ui.painter(),
            &format!("{}  •  {}", tr.title, tr.artist),
            typography::font_regular(12.0),
            ui.available_width(),
        );
        ui.label(typography::caption(sub, theme.text_secondary));
        ui.add_space(SM);
    }

    if app.lyrics_loading {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(typography::body(s.loading, theme.text_secondary));
        });
        return;
    }

    let pos = app.audio.snapshot().position_secs;
    if !app.parsed_synced_lyrics.is_empty() {
        let active_idx = app
            .parsed_synced_lyrics
            .iter()
            .rposition(|l| l.time_secs <= pos + 0.25);

        let should_autoscroll = active_idx.is_some() && active_idx != app.last_lyrics_active_idx;
        app.last_lyrics_active_idx = active_idx;

        let lines = app.parsed_synced_lyrics.clone();
        let mut seek_to: Option<f64> = None;
        let scroll_h = (ui.available_height() - 32.0).max(160.0);

        egui::ScrollArea::vertical()
            .id_salt("lyrics_scroll")
            .max_height(scroll_h)
            .show(ui, |ui| {
                ui.add_space(8.0);
                for (idx, line) in lines.iter().enumerate() {
                    let is_active = active_idx == Some(idx);
                    let is_near = active_idx
                        .map(|a| a != idx && (a as isize - idx as isize).abs() == 1)
                        .unwrap_or(false);

                    let act_t = animate_float(
                        ui.ctx(),
                        egui::Id::new(("lyr_a", idx)),
                        if is_active { 1.0 } else { 0.0 },
                        SPEED_NORMAL,
                    );
                    let near_t = animate_float(
                        ui.ctx(),
                        egui::Id::new(("lyr_n", idx)),
                        if is_near { 1.0 } else { 0.0 },
                        SPEED_NORMAL,
                    );

                    let fill = Color32::from_rgba_unmultiplied(
                        theme.accent.r(),
                        theme.accent.g(),
                        theme.accent.b(),
                        (30.0 * act_t) as u8,
                    );
                    let base_col = lerp_color(theme.text_muted, Color32::from_rgb(198, 198, 214), near_t);
                    let text_col = lerp_color(base_col, Color32::WHITE, act_t);
                    let font_size = 13.6 + near_t * 0.9 + act_t * 2.6;
                    let font = if act_t > 0.45 {
                        typography::font_bold(font_size)
                    } else if near_t > 0.45 {
                        typography::font_semibold(font_size)
                    } else {
                        typography::font_regular(font_size)
                    };

                    let fr = egui::Frame::NONE
                        .fill(fill)
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(14, 9))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let resp = ui
                                .add(
                                    egui::Label::new(
                                        egui::RichText::new(&line.text)
                                            .font(font)
                                            .color(text_col),
                                    )
                                    .wrap()
                                    .sense(Sense::click()),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand);
                            if resp.clicked() {
                                seek_to = Some(line.time_secs);
                            }
                        });

                    if act_t > 0.05 {
                        let bar = Rect::from_min_size(
                            Pos2::new(fr.response.rect.left() + 3.0, fr.response.rect.top() + 7.0),
                            Vec2::new(3.0, (fr.response.rect.height() - 14.0).max(8.0)),
                        );
                        ui.painter().rect_filled(
                            bar,
                            CornerRadius::same(2),
                            theme.accent_hover.gamma_multiply(act_t),
                        );
                    }
                    if is_active && should_autoscroll {
                        fr.response.scroll_to_me(Some(Align::Center));
                    }
                    ui.add_space(4.0);
                }
                ui.add_space(24.0);
            });

        ui.separator();
        ui.add_space(4.0);
        let src = app
            .current_lyrics
            .as_ref()
            .map(|l| l.source.to_uppercase())
            .unwrap_or_else(|| "LRCLIB".to_string());
        ui.label(typography::caption_strong(
            format!("SENKRONİZE  •  {src}"),
            theme.text_muted,
        ));

        if let Some(t) = seek_to {
            app.audio.seek(t);
        }
        return;
    }

    if let Some(plain) = app.current_lyrics.as_ref().and_then(|l| l.plain.as_deref()) {
        egui::ScrollArea::vertical().id_salt("plain_lyrics").show(ui, |ui| {
            ui.add(egui::Label::new(typography::body(plain, theme.text_secondary)).wrap());
        });
    } else {
        empty_state(ui, theme, Icon::Lyrics, s.no_lyrics, "LRCLIB");
    }
}

fn render_queue_drawer(app: &mut AetherApp, ui: &mut Ui, ctx: &egui::Context, theme: &Theme) {
    if app.queue.is_empty() {
        empty_state(ui, theme, Icon::Queue, "Çalma sırası boş", "");
        return;
    }
    let q = app.queue.clone();
    let cur = app.current_index;
    let mut jump_idx: Option<usize> = None;

    egui::ScrollArea::vertical().id_salt("queue_scroll").show(ui, |ui| {
        for (i, tr) in q.iter().enumerate() {
            let is_cur = cur == Some(i);
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 50.0), Sense::click());
            let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
            let bg = if is_cur {
                theme.accent_soft_bg
            } else if resp.hovered() {
                theme.surface_elevated
            } else {
                Color32::TRANSPARENT
            };
            if bg.a() > 0 {
                ui.painter().rect_filled(rect, CornerRadius::same(RADIUS_MD), bg);
            }
            let art = Rect::from_min_size(Pos2::new(rect.left() + 6.0, rect.center().y - 18.0), Vec2::splat(36.0));
            app.images.paint_artwork(ui, art, tr.artwork_url.as_deref(), 6, theme, app.rt.handle());
            let clip = Rect::from_min_max(Pos2::new(art.right() + 10.0, rect.top()), Pos2::new(rect.right() - 44.0, rect.bottom()));
            let tp = ui.painter().with_clip_rect(clip);
            tp.text(
                Pos2::new(clip.left(), rect.center().y - 8.0),
                egui::Align2::LEFT_CENTER,
                &tr.title,
                egui::FontId::proportional(typography::SIZE_SECONDARY),
                if is_cur { theme.accent_hover } else { theme.text_primary },
            );
            tp.text(
                Pos2::new(clip.left(), rect.center().y + 8.0),
                egui::Align2::LEFT_CENTER,
                &tr.artist,
                egui::FontId::proportional(typography::SIZE_CAPTION),
                theme.text_muted,
            );
            ui.painter().text(
                Pos2::new(rect.right() - 8.0, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                format_time(tr.duration),
                egui::FontId::proportional(typography::SIZE_CAPTION),
                theme.text_muted,
            );
            if resp.clicked() {
                jump_idx = Some(i);
            }
        }
    });

    if let Some(idx) = jump_idx {
        app.current_index = Some(idx);
        app.load_current_track(ctx);
    }
}

fn render_eq_drawer(app: &mut AetherApp, ui: &mut Ui, theme: &Theme) {
    egui::ScrollArea::vertical().id_salt("eq_drawer_scroll").show(ui, |ui| {
        render_equalizer_controls(app, ui, theme, true);
    });
}

/// Reusable 10-Band Vertical Equalizer + Smooth Live Frequency Curve + Preamp + 9 Presets
/// matching `EqualizerPanel.tsx` in both the right drawer and Settings page!
fn render_equalizer_controls(app: &mut AetherApp, ui: &mut Ui, theme: &Theme, compact: bool) {
    let mut changed = false;

    // Top toggle + Reset row
    ui.horizontal(|ui| {
        if toggle(ui, theme, &mut app.eq.enabled).changed() {
            changed = true;
        }
        ui.add_space(6.0);
        ui.label(typography::body_strong("Ekolayzır Etkin", theme.text_primary));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if button(ui, theme, "Sıfırla", Some(Icon::RotateCcw), ButtonVariant::Ghost, 26.0).clicked() {
                app.eq.bands_db = [0.0; 10];
                app.eq.preamp_db = 0.0;
                app.eq.preset_name = "Flat".to_string();
                changed = true;
            }
        });
    });

    ui.add_space(10.0);

    // 9 Preset chips
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        for (en, tr, bands) in eq_presets() {
            let label = if app.lang == Language::Tr { tr } else { en };
            if chip(ui, theme, label, app.eq.preset_name == en).clicked() {
                app.eq.enabled = true;
                app.eq.preset_name = en.to_string();
                app.eq.bands_db = bands;
                changed = true;
            }
        }
        if app.eq.preset_name == "Custom" {
            let _ = chip(ui, theme, "Özel", true);
        }
    });

    ui.add_space(12.0);

    // Preamp slider row (-6..+6 dB)
    ui.horizontal(|ui| {
        ui.label(typography::caption_strong("Preamp", theme.text_secondary));
        ui.add_space(6.0);
        let pw = (ui.available_width() - 62.0).max(80.0);
        if custom_slider(ui, theme, ("eq_preamp", compact), &mut app.eq.preamp_db, -6.0..=6.0, pw).changed() {
            app.eq.enabled = true;
            changed = true;
        }
        let pre_txt = if app.eq.preamp_db.abs() < 0.05 {
            "0.0 dB".to_string()
        } else {
            format!("{:+.1} dB", app.eq.preamp_db)
        };
        ui.label(typography::caption_strong(pre_txt, theme.accent_hover));
    });

    ui.add_space(10.0);

    // Live Smooth Animated Cubic Bézier Frequency Response Curve with true GPU vertical gradient fill
    let graph_w = ui.available_width();
    let graph_h = if compact { 72.0 } else { 88.0 };
    let (g_rect, _) = ui.allocate_exact_size(Vec2::new(graph_w, graph_h), Sense::hover());
    let pad_x = 14.0;
    let pad_y = 12.0;
    let plot_w = (g_rect.width() - pad_x * 2.0).max(40.0);
    let plot_h = (g_rect.height() - pad_y * 2.0).max(20.0);
    let mid_y = g_rect.top() + pad_y + plot_h * 0.5;

    let mut anim_db = [0.0f32; 10];
    for i in 0..10 {
        anim_db[i] = animate_float(
            ui.ctx(),
            egui::Id::new(("eq_anim", compact, i)),
            app.eq.bands_db[i],
            SPEED_NORMAL,
        );
    }

    let painter = ui.painter();
    painter.rect(
        g_rect,
        CornerRadius::same(RADIUS_LG),
        Color32::from_rgb(14, 14, 20),
        Stroke::new(1.0, theme.border_subtle),
        StrokeKind::Inside,
    );

    // Subtle horizontal grid lines (+6 / 0 / -6 dB)
    for frac in [0.25f32, 0.5, 0.75] {
        let gy = g_rect.top() + pad_y + plot_h * frac;
        let alpha = if (frac - 0.5).abs() < 0.01 { 28 } else { 12 };
        painter.line_segment(
            [Pos2::new(g_rect.left() + pad_x, gy), Pos2::new(g_rect.right() - pad_x, gy)],
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, alpha)),
        );
    }

    let mut nodes: [Pos2; 10] = [Pos2::ZERO; 10];
    for i in 0..10 {
        let x = g_rect.left() + pad_x + (i as f32 / 9.0) * plot_w;
        let y = mid_y - (anim_db[i].clamp(-12.0, 12.0) / 12.0) * (plot_h * 0.5);
        nodes[i] = Pos2::new(x, y);
    }

    let curve_alpha = if app.eq.enabled { 1.0 } else { 0.35 };
    let curve_col = theme.accent_hover.gamma_multiply(curve_alpha);
    let grad_top = Color32::from_rgba_unmultiplied(
        theme.accent.r(),
        theme.accent.g(),
        theme.accent.b(),
        (78.0 * curve_alpha) as u8,
    );
    let grad_bot = Color32::from_rgba_unmultiplied(theme.accent.r(), theme.accent.g(), theme.accent.b(), 0);

    let mut curve_pts: Vec<Pos2> = Vec::with_capacity(91);
    for seg in 0..9 {
        let p0 = nodes[seg];
        let p1 = nodes[seg + 1];
        let cx = (p0.x + p1.x) * 0.5;
        let c1 = Pos2::new(cx, p0.y);
        let c2 = Pos2::new(cx, p1.y);
        for step in 0..=8 {
            let t = step as f32 / 8.0;
            let u = 1.0 - t;
            let bx = u * u * u * p0.x + 3.0 * u * u * t * c1.x + 3.0 * u * t * t * c2.x + t * t * t * p1.x;
            let by = u * u * u * p0.y + 3.0 * u * u * t * c1.y + 3.0 * u * t * t * c2.y + t * t * t * p1.y;
            curve_pts.push(Pos2::new(bx, by));
        }
    }
    // Silky smooth GPU vertical gradient fade from curve -> transparent bottom
    let bot_line = g_rect.bottom() - 2.0;
    for w in curve_pts.windows(2) {
        paint_v_gradient_quad(painter, w[0], w[1], bot_line, grad_top, grad_bot);
    }
    painter.add(egui::Shape::line(curve_pts, Stroke::new(2.0, curve_col)));
    for pt in nodes {
        painter.circle_filled(pt, 3.0, Color32::WHITE.gamma_multiply(curve_alpha));
        painter.circle_stroke(pt, 3.0, Stroke::new(1.3, curve_col));
    }

    ui.add_space(12.0);

    // 10 VERTICAL Band Sliders (exact EqualizerPanel.tsx — zero "-0"!)
    let bands_w = ui.available_width();
    let col_w = (bands_w / 10.0).max(26.0);
    let track_h = if compact { 112.0 } else { 132.0 };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for i in 0..10 {
            let (col_rect, resp) =
                ui.allocate_exact_size(Vec2::new(col_w, track_h + 40.0), Sense::click_and_drag());
            let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
            let top_y = col_rect.top() + 18.0;
            let bot_y = top_y + track_h;
            let cx = col_rect.center().x;

            if resp.clicked() || resp.dragged() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let frac = (1.0 - (pos.y - top_y) / track_h).clamp(0.0, 1.0);
                    let raw_db = -12.0 + frac * 24.0;
                    let snapped = (raw_db * 2.0).round() * 0.5;
                    app.eq.bands_db[i] = if snapped.abs() < 0.05 { 0.0 } else { snapped };
                    app.eq.enabled = true;
                    app.eq.preset_name = "Custom".to_string();
                    changed = true;
                }
            }

            let db = app.eq.bands_db[i];
            let frac = ((anim_db[i] + 12.0) / 24.0).clamp(0.0, 1.0);
            let knob_y = bot_y - frac * track_h;
            let mid_track_y = (top_y + bot_y) * 0.5;

            let p = ui.painter();
            let db_txt = if db.abs() < 0.25 {
                "0".to_string()
            } else if db > 0.0 {
                format!("+{:.0}", db)
            } else {
                format!("{:.0}", db)
            };
            p.text(
                Pos2::new(cx, col_rect.top() + 7.0),
                egui::Align2::CENTER_CENTER,
                db_txt,
                typography::font_regular(10.0),
                if db.abs() > 0.1 { theme.accent_hover } else { theme.text_muted },
            );

            // Vertical track
            let tr = Rect::from_min_max(Pos2::new(cx - 2.0, top_y), Pos2::new(cx + 2.0, bot_y));
            p.rect_filled(tr, CornerRadius::same(2), theme.surface_active);

            // Center-to-knob violet fill
            let fill_min_y = knob_y.min(mid_track_y);
            let fill_max_y = knob_y.max(mid_track_y);
            let fr = Rect::from_min_max(Pos2::new(cx - 2.0, fill_min_y), Pos2::new(cx + 2.0, fill_max_y));
            p.rect_filled(fr, CornerRadius::same(2), theme.accent.gamma_multiply(curve_alpha));

            // Knob thumb
            let kr = if resp.hovered() || resp.dragged() { 6.2 } else { 5.0 };
            p.circle_filled(Pos2::new(cx, knob_y), kr, Color32::WHITE);
            p.circle_stroke(Pos2::new(cx, knob_y), kr, Stroke::new(1.5, theme.accent));

            // Frequency label below
            p.text(
                Pos2::new(cx, bot_y + 13.0),
                egui::Align2::CENTER_CENTER,
                EQ_BAND_LABELS[i],
                typography::font_semibold(10.0),
                theme.text_secondary,
            );
        }
    });

    if changed {
        app.audio.set_eq_settings(app.eq.clone());
    }
}

fn render_outputs_drawer(app: &mut AetherApp, ui: &mut Ui, theme: &Theme) {
    let s = i18n::strings(app.lang);
    ui.horizontal(|ui| {
        ui.label(typography::caption_strong("SES ÇIKIŞ AYGıTLARI", theme.text_muted));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_button(ui, theme, Icon::Refresh, 26.0, false, false, s.refresh).clicked() {
                app.audio_outputs = list_audio_outputs().unwrap_or_default();
            }
        });
    });
    ui.add_space(SM);

    let outputs = app.audio_outputs.clone();
    if outputs.is_empty() {
        empty_state(ui, theme, Icon::Speaker, "Çıkış aygıtı bulunamadı", "");
        return;
    }

    let mut switch_to: Option<String> = None;
    let mut transfer_to: Option<String> = None;
    let mut remote_cmd: Option<(String, &'static str)> = None;
    let mut takeover_dev: Option<crate::core::realtime::ConnectDevice> = None;
    let my_dev_id = app.device_id.clone();
    let remote_devs = app.connect_devices.clone();
    let has_track = app.current_track().is_some();

    egui::ScrollArea::vertical().id_salt("outputs_scroll").show(ui, |ui| {
        for dev in &outputs {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 48.0), Sense::click());
            let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
            let bg = if dev.is_default {
                theme.accent_soft_bg
            } else if resp.hovered() {
                theme.surface_hover
            } else {
                theme.surface
            };
            let border = if dev.is_default {
                theme.accent_soft_border
            } else {
                theme.border_subtle
            };
            ui.painter().rect(
                rect,
                CornerRadius::same(RADIUS_LG),
                bg,
                Stroke::new(1.0, border),
                StrokeKind::Inside,
            );
            paint_icon(
                ui.painter(),
                Pos2::new(rect.left() + 20.0, rect.center().y),
                17.0,
                device_icon_for(&dev.name),
                if dev.is_default { theme.accent_hover } else { theme.text_secondary },
            );
            let name_w = (rect.width() - 74.0).max(80.0);
            ui.painter().text(
                Pos2::new(rect.left() + 40.0, rect.center().y - (if dev.is_default { 7.0 } else { 0.0 })),
                egui::Align2::LEFT_CENTER,
                ellipsize(ui.painter(), &dev.name, typography::font_semibold(12.8), name_w),
                typography::font_semibold(12.8),
                theme.text_primary,
            );
            if dev.is_default {
                ui.painter().text(
                    Pos2::new(rect.left() + 40.0, rect.center().y + 9.0),
                    egui::Align2::LEFT_CENTER,
                    "Aktif ses çıkışı",
                    typography::font_regular(10.8),
                    theme.success,
                );
                paint_icon(
                    ui.painter(),
                    Pos2::new(rect.right() - 18.0, rect.center().y),
                    15.0,
                    Icon::Check,
                    theme.success,
                );
            } else if resp.clicked() {
                switch_to = Some(dev.id.clone());
            }
            ui.add_space(6.0);
        }

        // Section 2: Aether Connect — Multi-Device Playback Transfer (PC <-> Android!)
        ui.add_space(LG);
        ui.separator();
        ui.add_space(MD);
        ui.label(typography::caption_strong("BAŞKA CİHAZDA DİNLE (CONNECT)", theme.text_muted));
        ui.add_space(6.0);

        if app.cloud_session.is_none() {
            ui.label(typography::caption(
                "Telefon ve diğer PC'lerine çalma aktarmak için Aether Cloud hesabına giriş yap.",
                theme.text_muted,
            ));
        } else {
            let others: Vec<_> = remote_devs
                .iter()
                .filter(|d| d.device_id != my_dev_id)
                .collect();
            if others.is_empty() {
                egui::Frame::NONE
                    .fill(theme.surface)
                    .stroke(Stroke::new(1.0, theme.border_subtle))
                    .corner_radius(CornerRadius::same(RADIUS_LG))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (ir, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                            paint_icon(ui.painter(), ir.center(), 16.0, Icon::Smartphone, theme.text_muted);
                            ui.add(
                                egui::Label::new(typography::caption(
                                    "Aynı hesapla açık başka cihaz bulunamadı. Android uygulamasını açtığında burada anında görünür.",
                                    theme.text_secondary,
                                ))
                                .wrap(),
                            );
                        });
                    });
            } else {
                for dev in others {
                    let is_mobile = dev.kind.eq_ignore_ascii_case("mobile")
                        || dev.kind.eq_ignore_ascii_case("android");
                    egui::Frame::NONE
                        .fill(if dev.playing { Color32::from_rgb(20, 32, 27) } else { theme.surface })
                        .stroke(Stroke::new(
                            1.0,
                            if dev.playing {
                                Color32::from_rgba_unmultiplied(63, 185, 132, 95)
                            } else {
                                theme.border_subtle
                            },
                        ))
                        .corner_radius(CornerRadius::same(RADIUS_LG))
                        .inner_margin(Margin::symmetric(12, 10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let (ir, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                                paint_icon(
                                    ui.painter(),
                                    ir.center(),
                                    17.0,
                                    if is_mobile { Icon::Smartphone } else { Icon::Laptop },
                                    if dev.playing { theme.success } else { theme.accent_hover },
                                );
                                let info_w = (ui.available_width() - 32.0).max(100.0);
                                ui.vertical(|ui| {
                                    ui.set_width(info_w);
                                    ui.horizontal(|ui| {
                                        ui.label(typography::body_strong(&dev.name, theme.text_primary));
                                        if dev.playing {
                                            ui.label(typography::caption_strong("• Çalıyor", theme.success));
                                        }
                                    });
                                    let sub = dev
                                        .track
                                        .as_ref()
                                        .map(|t| format!("{} • {}", t.title, t.artist))
                                        .unwrap_or_else(|| "Çevrimiçi".to_string());
                                    ui.label(typography::caption(
                                        ellipsize(ui.painter(), &sub, typography::font_regular(11.0), info_w),
                                        theme.text_secondary,
                                    ));
                                });
                            });
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                if dev.track.is_some() {
                                    if icon_button(
                                        ui,
                                        theme,
                                        if dev.playing { Icon::Pause } else { Icon::Play },
                                        26.0,
                                        false,
                                        false,
                                        "Uzak Oynat / Duraklat",
                                    )
                                    .clicked()
                                    {
                                        remote_cmd = Some((dev.device_id.clone(), "toggle_play"));
                                    }
                                    if icon_button(ui, theme, Icon::Next, 26.0, false, false, "Uzak Sonraki").clicked() {
                                        remote_cmd = Some((dev.device_id.clone(), "next"));
                                    }
                                    if button(ui, theme, "Burada Çal", None, ButtonVariant::Secondary, 26.0).clicked() {
                                        takeover_dev = Some(dev.clone());
                                    }
                                }
                                if has_track
                                    && button(
                                        ui,
                                        theme,
                                        "Aktar",
                                        Some(Icon::Send),
                                        ButtonVariant::Primary,
                                        26.0,
                                    )
                                    .clicked()
                                {
                                    transfer_to = Some(dev.device_id.clone());
                                }
                            });
                        });
                    ui.add_space(6.0);
                }
            }
        }
    });

    if let Some(id) = switch_to {
        app.switch_audio_output(&id);
    }
    if let Some(target_id) = transfer_to {
        app.transfer_to_device(&target_id);
    }
    if let Some((did, act)) = remote_cmd {
        app.send_remote_control(&did, act, 0.0);
    }
    if let Some(dev) = takeover_dev {
        app.take_over_from_device(&dev, ui.ctx());
    }
}

// ------------------------------------------------------------ Modals & Toasts

fn modal_header(ui: &mut Ui, theme: &Theme, icon: Icon, title: &str, subtitle: &str) -> bool {
    let mut closed = false;
    ui.horizontal(|ui| {
        let (ir, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
        ui.painter().rect(
            ir,
            CornerRadius::same(10),
            theme.accent_soft_bg,
            Stroke::new(1.0, theme.accent_soft_border),
            StrokeKind::Inside,
        );
        paint_icon(ui.painter(), ir.center(), 17.0, icon, theme.accent_hover);
        ui.add_space(6.0);
        let max_tw = (ui.available_width() - 36.0).max(120.0);
        ui.vertical(|ui| {
            ui.set_width(max_tw);
            ui.label(
                egui::RichText::new(title)
                    .font(typography::font_bold(17.0))
                    .color(theme.text_primary),
            );
            if !subtitle.is_empty() {
                ui.add(
                    egui::Label::new(typography::caption(subtitle, theme.text_secondary)).wrap(),
                );
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            if icon_button(ui, theme, Icon::Close, 28.0, false, false, "Kapat").clicked() {
                closed = true;
            }
        });
    });
    closed
}

pub fn render_modals(app: &mut AetherApp, ctx: &egui::Context, theme: &Theme) {
    if matches!(app.modal, ModalState::None) {
        return;
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.modal = ModalState::None;
        return;
    }
    let s = i18n::strings(app.lang);
    let screen = ctx.screen_rect();

    // Backdrop strictly BELOW the modal Window layer so it NEVER steals keyboard focus!
    egui::Area::new(egui::Id::new("modal_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter()
                .rect_filled(rect, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(4, 4, 9, 195));
            if resp.clicked() {
                app.modal = ModalState::None;
            }
        });

    if matches!(app.modal, ModalState::None) {
        return;
    }

    let mut close = false;
    let mut create_name: Option<String> = None;
    let mut import_url: Option<String> = None;
    let mut join_code: Option<String> = None;
    let mut add_target: Option<(String, crate::core::models::Track)> = None;
    let mut do_sign_in = false;
    let mut do_sign_up = false;

    let modal_w = match app.modal {
        ModalState::Auth => 420.0,
        ModalState::ImportPlaylist { .. } => 470.0,
        ModalState::AddToPlaylist { .. } => 420.0,
        _ => 440.0,
    };

    egui::Window::new("modal_dialog")
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .default_width(modal_w)
        .max_width(modal_w)
        .frame(
            egui::Frame::NONE
                .fill(Color32::from_rgb(20, 20, 28))
                .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 28)))
                .corner_radius(CornerRadius::same(16))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 14],
                    blur: 42,
                    spread: 0,
                    color: Color32::from_rgba_unmultiplied(0, 0, 0, 185),
                })
                .inner_margin(Margin::same(24)),
        )
        .order(egui::Order::Foreground)
        .show(ctx, |ui| match &mut app.modal {
            ModalState::Auth => {
                ui.horizontal(|ui| {
                    if let Some(logo) = app.images.logo_texture() {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                        ui.painter().image(
                            logo.id(),
                            r,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                    ui.add_space(6.0);
                    ui.label(typography::title("Aether Cloud", theme.text_primary));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, theme, Icon::Close, 28.0, false, false, "Kapat").clicked() {
                            close = true;
                        }
                    });
                });
                ui.add_space(4.0);
                ui.label(typography::caption(
                    "PC ve Android kütüphaneni bulut hesabınla eşitle.",
                    theme.text_secondary,
                ));
                ui.add_space(MD);

                ui.horizontal(|ui| {
                    if chip(ui, theme, s.sign_in, !app.auth_is_signup).clicked() {
                        app.auth_is_signup = false;
                        app.auth_message = None;
                    }
                    if chip(ui, theme, s.sign_up, app.auth_is_signup).clicked() {
                        app.auth_is_signup = true;
                        app.auth_message = None;
                    }
                });
                ui.add_space(LG);

                let fw = ui.available_width();
                if app.auth_is_signup {
                    ui.label(typography::caption("Kullanıcı Adı", theme.text_secondary));
                    ui.add_space(4.0);
                    text_input(ui, theme, "auth_u", &mut app.auth_username, "kullaniciadi", fw, false);
                    ui.add_space(10.0);

                    ui.label(typography::caption("Görünen Ad", theme.text_secondary));
                    ui.add_space(4.0);
                    text_input(ui, theme, "auth_d", &mut app.auth_display_name, "Adın", fw, false);
                    ui.add_space(10.0);
                }

                ui.label(typography::caption(
                    if app.auth_is_signup { "E-posta" } else { "E-posta veya Kullanıcı Adı" },
                    theme.text_secondary,
                ));
                ui.add_space(4.0);
                text_input(ui, theme, "auth_e", &mut app.auth_email, "ornek@mail.com", fw, false);
                ui.add_space(10.0);

                ui.label(typography::caption("Şifre", theme.text_secondary));
                ui.add_space(4.0);
                let pass_resp = text_input(ui, theme, "auth_p", &mut app.auth_password, "••••••••", fw, true);
                ui.add_space(MD);

                if let Some(ref msg) = app.auth_message {
                    egui::Frame::NONE
                        .fill(Color32::from_rgba_unmultiplied(theme.warning.r(), theme.warning.g(), theme.warning.b(), 24))
                        .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(theme.warning.r(), theme.warning.g(), theme.warning.b(), 80)))
                        .corner_radius(CornerRadius::same(RADIUS_MD))
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.add(egui::Label::new(typography::secondary(msg, theme.warning)).wrap());
                        });
                    ui.add_space(MD);
                }

                let enter_pressed = pass_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let btn_label = if app.auth_busy {
                    s.loading
                } else if app.auth_is_signup {
                    s.sign_up
                } else {
                    s.sign_in
                };

                let clicked = button(ui, theme, btn_label, None, ButtonVariant::Primary, HEIGHT_LARGE).clicked();
                if (clicked || enter_pressed) && !app.auth_busy && !app.auth_email.trim().is_empty() && app.auth_password.len() >= 4 {
                    if app.auth_is_signup {
                        do_sign_up = true;
                    } else {
                        do_sign_in = true;
                    }
                }
            }
            ModalState::CreatePlaylist { name } => {
                if modal_header(
                    ui,
                    theme,
                    Icon::Plus,
                    s.create_playlist,
                    "Şarkılarını düzenlemek ve paylaşmak için yeni liste oluştur.",
                ) {
                    close = true;
                }
                ui.add_space(18.0);
                ui.label(typography::caption_strong("ÇALMA LİSTESİ ADI", theme.text_muted));
                ui.add_space(6.0);
                let r = text_input(
                    ui,
                    theme,
                    "new_pl_name",
                    name,
                    "Örn: Gece Yolculuğu",
                    ui.available_width(),
                    false,
                );
                ui.add_space(18.0);
                ui.separator();
                ui.add_space(14.0);
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if (button(ui, theme, s.create, Some(Icon::Check), ButtonVariant::Primary, HEIGHT_STANDARD).clicked()
                        || enter)
                        && !name.trim().is_empty()
                    {
                        create_name = Some(name.clone());
                        close = true;
                    }
                    ui.add_space(4.0);
                    if button(ui, theme, s.cancel, None, ButtonVariant::Ghost, HEIGHT_STANDARD).clicked() {
                        close = true;
                    }
                });
            }
            ModalState::ImportPlaylist { url, busy } => {
                if modal_header(
                    ui,
                    theme,
                    Icon::Import,
                    s.import_playlist,
                    "Herkese açık Spotify veya YouTube / YT Music çalma listesini aktar.",
                ) {
                    close = true;
                }
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    status_badge(ui, "Spotify", Color32::from_rgb(30, 215, 96));
                    ui.add_space(4.0);
                    status_badge(ui, "YouTube Music", Color32::from_rgb(255, 78, 92));
                    ui.add_space(4.0);
                    status_badge(ui, "YouTube", theme.accent_hover);
                });
                ui.add_space(14.0);
                ui.label(typography::caption_strong("ÇALMA LİSTESİ BAĞLANTISI", theme.text_muted));
                ui.add_space(6.0);
                let r = text_input(
                    ui,
                    theme,
                    "imp_url",
                    url,
                    "https://open.spotify.com/playlist/...",
                    ui.available_width(),
                    false,
                );
                ui.add_space(10.0);
                egui::Frame::NONE
                    .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 8))
                    .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 14)))
                    .corner_radius(CornerRadius::same(RADIUS_MD))
                    .inner_margin(Margin::symmetric(12, 9))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(
                            egui::Label::new(typography::caption(
                                "Şarkılar otomatik olarak eşleştirilir ve kitaplığına yeni bir çalma listesi olarak kaydedilir.",
                                theme.text_secondary,
                            ))
                            .wrap(),
                        );
                    });
                ui.add_space(18.0);
                ui.separator();
                ui.add_space(14.0);
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if *busy {
                        ui.spinner();
                        ui.add_space(6.0);
                        ui.label(typography::secondary("Şarkılar eşleştiriliyor...", theme.text_secondary));
                    } else {
                        if (button(ui, theme, "İçe Aktar", Some(Icon::Import), ButtonVariant::Primary, HEIGHT_STANDARD)
                            .clicked()
                            || enter)
                            && !url.trim().is_empty()
                        {
                            *busy = true;
                            import_url = Some(url.clone());
                        }
                        ui.add_space(4.0);
                        if button(ui, theme, s.cancel, None, ButtonVariant::Ghost, HEIGHT_STANDARD).clicked() {
                            close = true;
                        }
                    }
                });
            }
            ModalState::JoinByCode { code, busy } => {
                if modal_header(
                    ui,
                    theme,
                    Icon::Users,
                    s.join_by_code,
                    "Arkadaşının paylaştığı davet koduyla ortak çalma listesine katıl.",
                ) {
                    close = true;
                }
                ui.add_space(18.0);
                ui.label(typography::caption_strong("DAVET KODU", theme.text_muted));
                ui.add_space(6.0);
                let r = text_input(ui, theme, "join_cd", code, "Örn: PL-A7X9K2", ui.available_width(), false);
                if r.changed() {
                    *code = code.to_uppercase();
                }
                ui.add_space(10.0);
                ui.add(
                    egui::Label::new(typography::caption(
                        "Kodu arkadaşının çalma listesindeki \"Paylaş & Ortaklar\" bölümünden kopyalayabilirsin.",
                        theme.text_muted,
                    ))
                    .wrap(),
                );
                ui.add_space(18.0);
                ui.separator();
                ui.add_space(14.0);
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if *busy {
                        ui.spinner();
                        ui.add_space(6.0);
                        ui.label(typography::secondary("Katılınıyor...", theme.text_secondary));
                    } else {
                        if (button(ui, theme, "Listeye Katıl", Some(Icon::Link), ButtonVariant::Primary, HEIGHT_STANDARD)
                            .clicked()
                            || enter)
                            && !code.trim().is_empty()
                        {
                            *busy = true;
                            join_code = Some(code.clone());
                        }
                        ui.add_space(4.0);
                        if button(ui, theme, s.cancel, None, ButtonVariant::Ghost, HEIGHT_STANDARD).clicked() {
                            close = true;
                        }
                    }
                });
            }
            ModalState::AddToPlaylist { track } => {
                if modal_header(
                    ui,
                    theme,
                    Icon::Library,
                    "Çalma Listesine Ekle",
                    &format!("{}  •  {}", track.title, track.artist),
                ) {
                    close = true;
                }
                ui.add_space(14.0);
                if app.playlists.is_empty() {
                    empty_state(
                        ui,
                        theme,
                        Icon::Library,
                        "Henüz çalma listen yok",
                        "Önce Kitaplık'tan yeni bir çalma listesi oluştur.",
                    );
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("add_to_pl_scroll")
                        .max_height(260.0)
                        .show(ui, |ui| {
                            for pl in &app.playlists {
                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 48.0),
                                    Sense::click(),
                                );
                                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                                let bg = if resp.hovered() {
                                    Color32::from_rgb(32, 32, 43)
                                } else {
                                    Color32::from_rgb(24, 24, 33)
                                };
                                ui.painter().rect_filled(rect, CornerRadius::same(10), bg);
                                let art_r = Rect::from_min_size(
                                    Pos2::new(rect.left() + 8.0, rect.center().y - 16.0),
                                    Vec2::splat(32.0),
                                );
                                app.images.paint_artwork(
                                    ui,
                                    art_r,
                                    pl.artwork_url.as_deref(),
                                    6,
                                    theme,
                                    app.rt.handle(),
                                );
                                let tw = (rect.width() - 88.0).max(80.0);
                                let nf = typography::font_semibold(13.2);
                                ui.painter().text(
                                    Pos2::new(art_r.right() + 10.0, rect.center().y - 7.0),
                                    egui::Align2::LEFT_CENTER,
                                    ellipsize(ui.painter(), &pl.name, nf.clone(), tw),
                                    nf,
                                    theme.text_primary,
                                );
                                ui.painter().text(
                                    Pos2::new(art_r.right() + 10.0, rect.center().y + 8.0),
                                    egui::Align2::LEFT_CENTER,
                                    format!("{} şarkı", pl.track_count),
                                    typography::font_regular(11.0),
                                    theme.text_muted,
                                );
                                paint_icon(
                                    ui.painter(),
                                    Pos2::new(rect.right() - 18.0, rect.center().y),
                                    14.0,
                                    Icon::Plus,
                                    if resp.hovered() {
                                        theme.accent_hover
                                    } else {
                                        theme.text_muted
                                    },
                                );
                                if resp.clicked() {
                                    add_target = Some((pl.id.clone(), track.clone()));
                                    close = true;
                                }
                                ui.add_space(6.0);
                            }
                        });
                }
                ui.add_space(12.0);
                ui.separator();
                ui.add_space(10.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(ui, theme, s.cancel, None, ButtonVariant::Ghost, HEIGHT_STANDARD).clicked() {
                        close = true;
                    }
                });
            }
            ModalState::None => {}
        });

    if close {
        app.modal = ModalState::None;
    }
    if do_sign_in {
        app.cloud_sign_in(ctx);
    }
    if do_sign_up {
        app.cloud_sign_up(ctx);
    }
    if let Some(n) = create_name {
        app.create_playlist(&n, ctx);
    }
    if let Some(u) = import_url {
        app.import_external_playlist(u, ctx);
    }
    if let Some(c) = join_code {
        app.join_cloud_playlist_code(c, ctx);
    }
    if let Some((pid, tr)) = add_target {
        app.add_track_to_playlist(&pid, &tr);
    }
}

pub fn render_context_menu(app: &mut AetherApp, ctx: &egui::Context, theme: &Theme) {
    let Some((raw_pos, track)) = app.context_menu.clone() else {
        return;
    };
    let screen = ctx.screen_rect();
    let menu_w = 216.0;
    let menu_h = 236.0;
    let pos = Pos2::new(
        raw_pos.x.min((screen.right() - menu_w - 8.0).max(8.0)),
        raw_pos.y.min((screen.bottom() - menu_h - 8.0).max(8.0)),
    );

    let mut close_menu = false;
    let liked = app.liked_ids.contains(&track.id);

    // Dismiss on Escape or outside click
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        close_menu = true;
    }

    let area_resp = egui::Area::new(egui::Id::new("track_context_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(theme.surface_overlay)
                .stroke(Stroke::new(1.0, theme.border))
                .corner_radius(CornerRadius::same(12))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 8],
                    blur: 24,
                    spread: 0,
                    color: Color32::from_rgba_unmultiplied(0, 0, 0, 165),
                })
                .inner_margin(Margin::same(6))
                .show(ui, |ui| {
                    ui.set_width(menu_w - 12.0);
                    let title_fit = ellipsize(
                        ui.painter(),
                        &track.title,
                        typography::font_semibold(11.5),
                        menu_w - 28.0,
                    );
                    egui::Frame::NONE
                        .inner_margin(Margin::symmetric(8, 4))
                        .show(ui, |ui| {
                            ui.label(typography::caption_strong(title_fit, theme.text_muted));
                        });
                    ui.separator();

                    let in_playlist_id = match &app.route {
                        Route::Playlist(pid) => Some(pid.clone()),
                        _ => None,
                    };

                    let mut items: Vec<(&str, Icon, usize)> = vec![
                        ("Şimdi Çal", Icon::Play, 0),
                        ("Sıradaki Olarak Çal", Icon::Next, 1),
                        ("Sıraya Ekle", Icon::Playlist, 2),
                        (
                            if liked { "Beğenilenlerden Kaldır" } else { "Beğenilenlere Ekle" },
                            if liked { Icon::HeartFilled } else { Icon::Heart },
                            3,
                        ),
                        ("Şarkı Radyosu Başlat", Icon::Radio, 4),
                        ("Çalma Listesine Ekle", Icon::Plus, 5),
                    ];
                    if in_playlist_id.is_some() {
                        items.push(("Çalma Listesinden Kaldır", Icon::Trash, 6));
                    }
                    for (label, ic, action_id) in items {
                        let (r, resp) =
                            ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
                        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                        if resp.hovered() {
                            ui.painter().rect_filled(r, CornerRadius::same(6), theme.surface_hover);
                        }
                        let ic_col = if action_id == 6 {
                            theme.error
                        } else if action_id == 3 && liked {
                            theme.accent_hover
                        } else {
                            theme.text_secondary
                        };
                        let txt_col = if action_id == 6 { theme.error } else { theme.text_primary };
                        paint_icon(
                            ui.painter(),
                            Pos2::new(r.left() + 14.0, r.center().y),
                            13.5,
                            ic,
                            ic_col,
                        );
                        ui.painter().text(
                            Pos2::new(r.left() + 30.0, r.center().y),
                            egui::Align2::LEFT_CENTER,
                            label,
                            typography::font_regular(12.8),
                            txt_col,
                        );
                        if resp.clicked() {
                            match action_id {
                                0 => app.play_track(track.clone(), None, ctx),
                                1 => app.play_next(track.clone()),
                                2 => app.add_to_queue(vec![track.clone()]),
                                3 => app.toggle_like(&track),
                                4 => app.start_radio(&track, ctx),
                                5 => app.modal = ModalState::AddToPlaylist { track: track.clone() },
                                6 => {
                                    if let Some(ref pid) = in_playlist_id {
                                        app.remove_track_from_playlist(pid, &track.id);
                                    }
                                }
                                _ => {}
                            }
                            close_menu = true;
                        }
                    }
                });
        });

    if ctx.input(|i| i.pointer.any_pressed()) {
        if let Some(ptr) = ctx.input(|i| i.pointer.interact_pos()) {
            if !area_resp.response.rect.contains(ptr) {
                close_menu = true;
            }
        }
    }

    if close_menu {
        app.context_menu = None;
    }
}

pub fn render_sidebar_menu(app: &mut AetherApp, ctx: &egui::Context, theme: &Theme) {
    let Some((raw_pos, target)) = app.sidebar_menu.clone() else {
        return;
    };
    let screen = ctx.screen_rect();
    let menu_w = 212.0;
    let menu_h = 200.0;
    let pos = Pos2::new(
        raw_pos.x.min((screen.right() - menu_w - 8.0).max(8.0)),
        raw_pos.y.min((screen.bottom() - menu_h - 8.0).max(8.0)),
    );

    let mut close_menu = ctx.input(|i| i.key_pressed(egui::Key::Escape));

    let area_resp = egui::Area::new(egui::Id::new("sidebar_context_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(theme.surface_overlay)
                .stroke(Stroke::new(1.0, theme.border))
                .corner_radius(CornerRadius::same(12))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 8],
                    blur: 24,
                    spread: 0,
                    color: Color32::from_rgba_unmultiplied(0, 0, 0, 165),
                })
                .inner_margin(Margin::same(6))
                .show(ui, |ui| {
                    ui.set_width(menu_w - 12.0);
                    match target {
                        SidebarMenuTarget::Playlist(pl) => {
                            let title_fit = ellipsize(
                                ui.painter(),
                                &pl.name,
                                typography::font_semibold(11.5),
                                menu_w - 28.0,
                            );
                            egui::Frame::NONE
                                .inner_margin(Margin::symmetric(8, 4))
                                .show(ui, |ui| {
                                    ui.label(typography::caption_strong(title_fit, theme.text_muted));
                                });
                            ui.separator();

                            let tracks = app
                                .cloud_playlist_tracks
                                .get(&pl.id)
                                .cloned()
                                .unwrap_or_else(|| {
                                    let conn = app.db.lock();
                                    crate::core::db::get_playlist_detail(&conn, &pl.id)
                                        .ok()
                                        .flatten()
                                        .map(|d| d.tracks)
                                        .unwrap_or_default()
                                });

                            let rows: [(&str, Icon, usize); 5] = [
                                ("Çal", Icon::Play, 0),
                                ("Sıraya Ekle", Icon::Playlist, 1),
                                ("Listeyi Aç", Icon::Library, 2),
                                ("Yeniden Adlandır", Icon::Edit, 3),
                                ("Sil", Icon::Trash, 4),
                            ];
                            for (lbl, ic, act) in rows {
                                let (r, resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 30.0),
                                    Sense::click(),
                                );
                                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                                if resp.hovered() {
                                    ui.painter().rect_filled(r, CornerRadius::same(6), theme.surface_hover);
                                }
                                let col = if act == 4 { theme.error } else { theme.text_primary };
                                let ic_col = if act == 4 { theme.error } else { theme.text_secondary };
                                paint_icon(ui.painter(), Pos2::new(r.left() + 14.0, r.center().y), 13.5, ic, ic_col);
                                ui.painter().text(
                                    Pos2::new(r.left() + 30.0, r.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    lbl,
                                    typography::font_regular(12.8),
                                    col,
                                );
                                if resp.clicked() {
                                    match act {
                                        0 => {
                                            if tracks.is_empty() {
                                                app.toast("Çalma listesi boş", true);
                                            } else {
                                                app.play_queue(tracks.clone(), 0, ctx);
                                            }
                                        }
                                        1 => {
                                            if tracks.is_empty() {
                                                app.toast("Çalma listesi boş", true);
                                            } else {
                                                app.add_to_queue(tracks.clone());
                                            }
                                        }
                                        2 => app.navigate(Route::Playlist(pl.id.clone()), ctx),
                                        3 => {
                                            app.sidebar_collapsed = false;
                                            app.renaming_playlist_id = Some(pl.id.clone());
                                            app.rename_playlist_buf = pl.name.clone();
                                        }
                                        4 => app.delete_local_playlist(&pl.id, ctx),
                                        _ => {}
                                    }
                                    close_menu = true;
                                }
                            }
                        }
                        SidebarMenuTarget::Library(kind) => {
                            let (header, tracks, dest) = match kind {
                                "liked" => ("Beğenilen Şarkılar", app.liked_tracks.clone(), Route::Liked),
                                "recent" => ("Son Çalınanlar", app.recent_tracks.clone(), Route::Recent),
                                _ => ("Yerel Dosyalar", app.local_tracks.clone(), Route::Local),
                            };
                            egui::Frame::NONE
                                .inner_margin(Margin::symmetric(8, 4))
                                .show(ui, |ui| {
                                    ui.label(typography::caption_strong(header, theme.text_muted));
                                });
                            ui.separator();

                            for (lbl, ic, act) in [
                                ("Tümünü Çal", Icon::Play, 0usize),
                                ("Sıraya Ekle", Icon::Playlist, 1),
                                ("Aç", Icon::Library, 2),
                            ] {
                                let (r, resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 30.0),
                                    Sense::click(),
                                );
                                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                                if resp.hovered() {
                                    ui.painter().rect_filled(r, CornerRadius::same(6), theme.surface_hover);
                                }
                                paint_icon(
                                    ui.painter(),
                                    Pos2::new(r.left() + 14.0, r.center().y),
                                    13.5,
                                    ic,
                                    theme.text_secondary,
                                );
                                ui.painter().text(
                                    Pos2::new(r.left() + 30.0, r.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    lbl,
                                    typography::font_regular(12.8),
                                    theme.text_primary,
                                );
                                if resp.clicked() {
                                    match act {
                                        0 => {
                                            if tracks.is_empty() {
                                                app.toast("Liste boş", true);
                                            } else {
                                                app.play_queue(tracks.clone(), 0, ctx);
                                            }
                                        }
                                        1 => {
                                            if tracks.is_empty() {
                                                app.toast("Liste boş", true);
                                            } else {
                                                app.add_to_queue(tracks.clone());
                                            }
                                        }
                                        _ => app.navigate(dest.clone(), ctx),
                                    }
                                    close_menu = true;
                                }
                            }
                        }
                    }
                });
        });

    if ctx.input(|i| i.pointer.any_pressed()) {
        if let Some(ptr) = ctx.input(|i| i.pointer.interact_pos()) {
            if !area_resp.response.rect.contains(ptr) {
                close_menu = true;
            }
        }
    }

    if close_menu {
        app.sidebar_menu = None;
    }
}

pub fn render_toasts(app: &AetherApp, ctx: &egui::Context, theme: &Theme) {
    if app.toasts.is_empty() {
        return;
    }
    egui::Area::new(egui::Id::new("aether_toasts"))
        .order(egui::Order::Tooltip)
        .anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, -104.0))
        .show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                for t in &app.toasts {
                    let accent = if t.is_error { theme.error } else { theme.success };
                    let border_col = Color32::from_rgba_unmultiplied(
                        accent.r(),
                        accent.g(),
                        accent.b(),
                        120,
                    );
                    egui::Frame::NONE
                        .fill(theme.surface_overlay)
                        .stroke(Stroke::new(1.0, border_col))
                        .corner_radius(CornerRadius::same(RADIUS_LG))
                        .shadow(egui::epaint::Shadow {
                            offset: [0, 6],
                            blur: 20,
                            spread: 0,
                            color: Color32::from_rgba_unmultiplied(0, 0, 0, 140),
                        })
                        .inner_margin(Margin::symmetric(16, 10))
                        .show(ui, |ui| {
                            ui.set_min_width(240.0);
                            ui.set_max_width(420.0);
                            ui.horizontal(|ui| {
                                let (dot_r, _) =
                                    ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                                ui.painter().circle_filled(dot_r.center(), 4.0, accent);
                                ui.add_space(4.0);
                                ui.add(
                                    egui::Label::new(typography::body_strong(
                                        &t.message,
                                        theme.text_primary,
                                    ))
                                    .wrap(),
                                );
                            });
                        });
                    ui.add_space(6.0);
                }
            });
        });
}
