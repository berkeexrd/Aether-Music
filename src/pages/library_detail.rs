//! Library, Liked, Recent, Local Files, and Collection Detail views.

use egui::{
    Align, Color32, CornerRadius, CursorIcon, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Ui,
    Vec2,
};

use crate::app::{song_to_track, AetherApp, ModalState, Route};
use crate::core::i18n;
use crate::core::models::Track;
use crate::pages::home_search::{render_album_grid, render_album_shelf, render_track_list};
use crate::ui::anim::{animate_bool, SPEED_FAST};
use crate::ui::components::{
    button, chip, ellipsize, empty_state, icon_button, text_input, ButtonVariant,
};
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::theme::{
    lerp_color, Theme, HEIGHT_STANDARD, LG, MD, RADIUS_LG, RADIUS_XL, SM, XL,
};
use crate::ui::typography;

fn format_total_duration(total_secs: f64) -> String {
    let mins = (total_secs / 60.0).round() as u64;
    if mins >= 60 {
        format!("{} sa {} dk", mins / 60, mins % 60)
    } else {
        format!("{mins} dk")
    }
}

/// Slim outlined pill button matching Image 2 (`Herkese Açık`, `Katılımcılar`, `Karışık`, `Radyo`).
fn hero_outline_pill(
    ui: &mut Ui,
    theme: &Theme,
    icon: Icon,
    label: &str,
    active: bool,
) -> egui::Response {
    let font = typography::font_semibold(12.2);
    let txt_w = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), theme.text_primary)
        .size()
        .x;
    let total_w = 14.0 + 14.0 + 6.0 + txt_w + 14.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(total_w, 32.0), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let h = animate_bool(ui.ctx(), resp.id.with("hop"), resp.hovered(), SPEED_FAST);

    let bg = if active {
        theme.accent_soft_bg
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, (8.0 + h * 14.0) as u8)
    };
    let border = if active {
        theme.accent_soft_border
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, (28.0 + h * 26.0) as u8)
    };
    let fg = if active {
        theme.accent_hover
    } else {
        lerp_color(theme.text_secondary, theme.text_primary, h)
    };

    ui.painter().rect(
        rect,
        CornerRadius::same(16),
        bg,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    paint_icon(ui.painter(), Pos2::new(rect.left() + 19.0, rect.center().y), 13.5, icon, fg);
    ui.painter().text(
        Pos2::new(rect.left() + 31.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        font,
        fg,
    );
    resp
}

/// Subtle inline metadata pill matching Image 2 (`Herkese Açık` / `Sahibi`).
fn hero_meta_pill(ui: &mut Ui, icon: Option<Icon>, label: &str, fill: Color32, text_col: Color32) {
    let font = typography::font_semibold(11.0);
    let txt_w = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), text_col)
        .size()
        .x;
    let extra_ic = if icon.is_some() { 15.0 } else { 0.0 };
    let w = 9.0 + extra_ic + txt_w + 9.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 21.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(10), fill);
    if let Some(ic) = icon {
        paint_icon(ui.painter(), Pos2::new(rect.left() + 13.0, rect.center().y), 11.0, ic, text_col);
    }
    ui.painter().text(
        Pos2::new(rect.left() + 9.0 + extra_ic, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        font,
        text_col,
    );
}

/// Large 48px glowing purple Play FAB matching Image 2.
fn hero_play_fab(ui: &mut Ui, theme: &Theme, tooltip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tooltip);
    let h = animate_bool(ui.ctx(), resp.id.with("hpf"), resp.hovered(), SPEED_FAST);
    let c = rect.center();
    // Subtle ambient glow under the Play circle
    ui.painter().circle_filled(
        Pos2::new(c.x, c.y + 3.0),
        25.0 + h * 2.0,
        Color32::from_rgba_unmultiplied(theme.accent.r(), theme.accent.g(), theme.accent.b(), (42.0 + h * 30.0) as u8),
    );
    ui.painter().circle_filled(c, 23.0 + h * 1.0, lerp_color(theme.accent, theme.accent_hover, h));
    paint_icon(ui.painter(), Pos2::new(c.x + 1.0, c.y), 18.0, Icon::Play, Color32::WHITE);
    resp
}

pub fn render_library(app: &mut AetherApp, ui: &mut Ui, ctx: &egui::Context, theme: &Theme) {
    let s = i18n::strings(app.lang);

    ui.horizontal(|ui| {
        ui.label(typography::hero(s.nav_library, theme.text_primary));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if button(ui, theme, s.join_by_code, Some(Icon::Link), ButtonVariant::Secondary, HEIGHT_STANDARD).clicked() {
                app.modal = ModalState::JoinByCode { code: String::new(), busy: false };
            }
            if button(ui, theme, s.import_playlist, Some(Icon::Import), ButtonVariant::Secondary, HEIGHT_STANDARD).clicked() {
                app.modal = ModalState::ImportPlaylist { url: String::new(), busy: false };
            }
            if button(ui, theme, s.create_playlist, Some(Icon::Plus), ButtonVariant::Primary, HEIGHT_STANDARD).clicked() {
                app.modal = ModalState::CreatePlaylist { name: String::new() };
            }
        });
    });

    ui.add_space(LG);

    let avail = ui.available_width();
    let card_w = ((avail - MD * 2.0) / 3.0).max(180.0);
    let mut nav_target: Option<Route> = None;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = MD;
        let quick = [
            (Icon::HeartFilled, s.nav_liked, format!("{} şarkı", app.liked_tracks.len()), Route::Liked),
            (Icon::Clock, s.nav_recent, format!("{} şarkı", app.recent_tracks.len()), Route::Recent),
            (Icon::Folder, s.nav_local, format!("{} dosya", app.local_tracks.len()), Route::Local),
        ];
        for (ic, title, sub, route) in quick {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, 80.0), Sense::click());
            let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
            let h = animate_bool(ui.ctx(), resp.id.with("lqc"), resp.hovered(), SPEED_FAST);
            let bg = lerp_color(theme.surface, theme.surface_elevated, h);
            let border = lerp_color(theme.border_subtle, theme.border_hover, h);
            let painter = ui.painter();
            painter.rect(rect, CornerRadius::same(RADIUS_XL), bg, Stroke::new(1.0, border), StrokeKind::Inside);
            let ic_rect = Rect::from_min_size(Pos2::new(rect.left() + 16.0, rect.center().y - 24.0), Vec2::splat(48.0));
            painter.rect_filled(ic_rect, CornerRadius::same(RADIUS_LG), theme.accent_soft_bg);
            paint_icon(painter, ic_rect.center(), 19.0, ic, theme.accent_hover);
            painter.text(
                Pos2::new(ic_rect.right() + 14.0, rect.center().y - 9.0),
                egui::Align2::LEFT_CENTER,
                title,
                typography::font_semibold(typography::SIZE_BODY),
                theme.text_primary,
            );
            painter.text(
                Pos2::new(ic_rect.right() + 14.0, rect.center().y + 10.0),
                egui::Align2::LEFT_CENTER,
                sub,
                typography::font_regular(typography::SIZE_CAPTION),
                theme.text_secondary,
            );
            if resp.clicked() {
                nav_target = Some(route);
            }
        }
    });

    if let Some(r) = nav_target {
        app.navigate(r, ctx);
        return;
    }

    ui.add_space(XL);
    ui.label(typography::section(s.nav_playlists, theme.text_primary));
    ui.add_space(MD);

    if app.playlists.is_empty() {
        empty_state(
            ui,
            theme,
            Icon::Library,
            "Henüz çalma listen yok",
            "Yukarıdan yeni liste oluşturabilir veya Spotify / YouTube linki içe aktarabilirsin.",
        );
        return;
    }

    let playlists = app.playlists.clone();
    let cols = ((avail / 190.0).floor() as usize).clamp(2, 5);
    let pl_w = ((avail - 14.0 * (cols as f32 - 1.0)) / cols as f32).clamp(150.0, 210.0);
    let mut open_pl: Option<String> = None;

    for row in playlists.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            for pl in row {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(pl_w, pl_w + 54.0), Sense::click());
                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                let h = animate_bool(ui.ctx(), resp.id.with("plc"), resp.hovered(), SPEED_FAST);
                let bg = lerp_color(egui::Color32::from_rgb(18, 18, 25), theme.surface_elevated, h);
                ui.painter().rect(
                    rect,
                    CornerRadius::same(RADIUS_XL),
                    bg,
                    Stroke::new(1.0, lerp_color(egui::Color32::TRANSPARENT, theme.border, h)),
                    StrokeKind::Inside,
                );
                let art_rect = Rect::from_min_size(Pos2::new(rect.left() + 10.0, rect.top() + 10.0), Vec2::splat(pl_w - 20.0));
                app.images.paint_artwork(ui, art_rect, pl.artwork_url.as_deref(), RADIUS_LG, theme, app.rt.handle());
                let clip = Rect::from_min_max(
                    Pos2::new(rect.left() + 10.0, art_rect.bottom() + 9.0),
                    Pos2::new(rect.right() - 10.0, rect.bottom() - 8.0),
                );
                let t_font = typography::font_semibold(typography::SIZE_BODY - 0.3);
                let t_fit = ellipsize(ui.painter(), &pl.name, t_font.clone(), clip.width());
                let tp = ui.painter().with_clip_rect(clip);
                tp.text(
                    Pos2::new(clip.left(), clip.top() + 8.0),
                    egui::Align2::LEFT_CENTER,
                    t_fit,
                    t_font,
                    theme.text_primary,
                );
                tp.text(
                    Pos2::new(clip.left(), clip.top() + 26.0),
                    egui::Align2::LEFT_CENTER,
                    format!("{} şarkı", pl.track_count),
                    typography::font_regular(typography::SIZE_CAPTION + 0.5),
                    theme.text_secondary,
                );
                if resp.clicked() {
                    open_pl = Some(pl.id.clone());
                }
            }
        });
        ui.add_space(14.0);
    }

    if let Some(pid) = open_pl {
        app.navigate(Route::Playlist(pid), ctx);
    }
}

pub fn render_liked(app: &mut AetherApp, ui: &mut Ui, ctx: &egui::Context, theme: &Theme) {
    let s = i18n::strings(app.lang);
    let tracks = app.liked_tracks.clone();
    let art = tracks.first().and_then(|t| t.artwork_url.clone());
    render_collection_header(
        app,
        ui,
        ctx,
        theme,
        "KOLEKSİYON",
        s.nav_liked,
        &format!("{} şarkı", tracks.len()),
        art.as_deref(),
        &tracks,
        None,
    );
    if tracks.is_empty() {
        empty_state(ui, theme, Icon::Heart, "Beğenilen şarkı yok", "Beğendiğin şarkılar burada toplanır.");
    } else {
        render_track_list(app, ui, ctx, theme, &tracks, true);
    }
}

pub fn render_recent(app: &mut AetherApp, ui: &mut Ui, ctx: &egui::Context, theme: &Theme) {
    let s = i18n::strings(app.lang);
    let tracks = app.recent_tracks.clone();
    ui.horizontal(|ui| {
        ui.label(typography::hero(s.nav_recent, theme.text_primary));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if !tracks.is_empty()
                && button(ui, theme, s.play_all, Some(Icon::Play), ButtonVariant::Primary, HEIGHT_STANDARD).clicked()
            {
                app.play_queue(tracks.clone(), 0, ctx);
            }
        });
    });
    ui.add_space(LG);
    if tracks.is_empty() {
        empty_state(ui, theme, Icon::Clock, "Son çalınan şarkı yok", "Bir şarkı çaldığında burada listelenir.");
    } else {
        render_track_list(app, ui, ctx, theme, &tracks, true);
    }
}

pub fn render_local(app: &mut AetherApp, ui: &mut Ui, ctx: &egui::Context, theme: &Theme) {
    let s = i18n::strings(app.lang);
    ui.horizontal(|ui| {
        ui.label(typography::hero(s.nav_local, theme.text_primary));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if button(ui, theme, s.add_local_folder, Some(Icon::Folder), ButtonVariant::Secondary, HEIGHT_STANDARD).clicked() {
                app.import_local_audio_files(true);
            }
            if button(ui, theme, s.add_local_files, Some(Icon::Plus), ButtonVariant::Primary, HEIGHT_STANDARD).clicked() {
                app.import_local_audio_files(false);
            }
        });
    });
    ui.add_space(LG);
    let tracks = app.local_tracks.clone();
    if tracks.is_empty() {
        empty_state(
            ui,
            theme,
            Icon::Folder,
            "Yerel dosya eklenmedi",
            "MP3, FLAC, WAV, OGG veya M4A dosyalarını seçerek çevrimdışı dinleyebilirsin.",
        );
    } else {
        render_track_list(app, ui, ctx, theme, &tracks, true);
    }
}

pub fn render_album_detail(app: &mut AetherApp, ui: &mut Ui, ctx: &egui::Context, theme: &Theme) {
    let s = i18n::strings(app.lang);
    if app.album_loading {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(typography::body(s.loading, theme.text_secondary));
        });
        return;
    }
    let Some(detail) = app.album_detail.clone() else {
        empty_state(ui, theme, Icon::MusicNote, "Albüm yüklenemedi", "");
        return;
    };
    let tracks: Vec<Track> = detail.tracks.iter().map(song_to_track).collect();
    let sub = format!("{} • {} şarkı", detail.album.artist, tracks.len());
    render_collection_header(
        app,
        ui,
        ctx,
        theme,
        "ALBÜM / LİSTE",
        &detail.album.title,
        &sub,
        detail.album.artwork_url.as_deref(),
        &tracks,
        None,
    );
    render_track_list(app, ui, ctx, theme, &tracks, false);
}

pub fn render_artist_detail(app: &mut AetherApp, ui: &mut Ui, ctx: &egui::Context, theme: &Theme) {
    let s = i18n::strings(app.lang);
    if app.artist_loading {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(typography::body(s.loading, theme.text_secondary));
        });
        return;
    }
    let Some(detail) = app.artist_detail.clone() else {
        empty_state(ui, theme, Icon::User, "Sanatçı yüklenemedi", "");
        return;
    };
    let tracks: Vec<Track> = detail.tracks.iter().map(song_to_track).collect();
    let artist_meta = detail.bio.clone().unwrap_or_else(|| {
        if !detail.albums.is_empty() {
            format!("{} popüler parça  ·  {} albüm", tracks.len(), detail.albums.len())
        } else {
            format!("{} popüler parça", tracks.len())
        }
    });
    render_collection_header(
        app,
        ui,
        ctx,
        theme,
        "SANATÇI",
        &detail.artist.name,
        &artist_meta,
        detail.artist.artwork_url.as_deref(),
        &tracks,
        None,
    );
    if !tracks.is_empty() {
        ui.label(typography::section(s.songs, theme.text_primary));
        ui.add_space(SM);
        render_track_list(app, ui, ctx, theme, &tracks, true);
        ui.add_space(XL);
    }
    if !detail.albums.is_empty() {
        render_album_shelf(app, ui, ctx, theme, "artist_albums", s.albums, &detail.albums);
    }
}

pub fn render_genre_detail(app: &mut AetherApp, ui: &mut Ui, ctx: &egui::Context, theme: &Theme) {
    let s = i18n::strings(app.lang);
    if app.genre_loading {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(typography::body(s.loading, theme.text_secondary));
        });
        return;
    }
    let Some(detail) = app.genre_detail.clone() else {
        empty_state(ui, theme, Icon::Discover, "Tür yüklenemedi", "");
        return;
    };
    ui.label(typography::hero(&detail.genre.name, theme.text_primary));
    ui.add_space(LG);
    if !detail.albums.is_empty() {
        ui.label(typography::section(s.albums, theme.text_primary));
        ui.add_space(SM);
        render_album_grid(app, ui, ctx, theme, &detail.albums);
        ui.add_space(XL);
    }
    if !detail.tracks.is_empty() {
        ui.label(typography::section(s.songs, theme.text_primary));
        ui.add_space(SM);
        let tracks: Vec<Track> = detail.tracks.iter().map(song_to_track).collect();
        render_track_list(app, ui, ctx, theme, &tracks, true);
    }
}

pub fn render_playlist_detail(app: &mut AetherApp, ui: &mut Ui, ctx: &egui::Context, theme: &Theme) {
    let s = i18n::strings(app.lang);
    let Some(detail) = app.playlist_detail.clone() else {
        empty_state(ui, theme, Icon::Library, "Çalma listesi bulunamadı", "");
        return;
    };
    let pl = &detail.playlist;
    let total_secs: f64 = detail.tracks.iter().map(|t| t.duration).sum();
    let total_dur_txt = format_total_duration(total_secs);
    let is_owner = pl.role == "owner";
    let can_edit = pl.role == "owner" || pl.role == "editor";
    let role_lbl = match pl.role.as_str() {
        "owner" => "Sahibi",
        "editor" => "Düzenleyici",
        _ => "Katılımcı",
    };
    let art = pl
        .artwork_url
        .clone()
        .or_else(|| detail.tracks.first().and_then(|t| t.artwork_url.clone()));

    // Clean borderless hero (exact Image 2: 172px artwork + bottom-aligned monumental title!)
    ui.horizontal(|ui| {
        let art_sz = 172.0;
        let (art_rect, _) = ui.allocate_exact_size(Vec2::splat(art_sz), Sense::hover());
        ui.painter().rect_filled(
            art_rect.translate(Vec2::new(0.0, 5.0)),
            CornerRadius::same(14),
            Color32::from_rgba_unmultiplied(0, 0, 0, 95),
        );
        app.images
            .paint_artwork(ui, art_rect, art.as_deref(), 14, theme, app.rt.handle());
        ui.add_space(24.0);

        let info_w = (ui.available_width() - 8.0).max(200.0);
        ui.allocate_ui_with_layout(
            Vec2::new(info_w, art_sz),
            egui::Layout::bottom_up(Align::Min),
            |ui| {
                // Bottom row: visibility pill + role pill + track count & duration
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    hero_meta_pill(
                        ui,
                        Some(if pl.is_public { Icon::Globe } else { Icon::Lock }),
                        if pl.is_public { "Herkese Açık" } else { "Gizli" },
                        Color32::from_rgba_unmultiplied(255, 255, 255, 16),
                        theme.text_primary,
                    );
                    hero_meta_pill(
                        ui,
                        None,
                        role_lbl,
                        theme.accent_soft_bg,
                        theme.accent_hover,
                    );
                    ui.label(typography::secondary(
                        format!("·  {} şarkı  ·  {}", detail.tracks.len(), total_dur_txt),
                        theme.text_secondary,
                    ));
                });

                ui.add_space(10.0);

                // Monumental bold title (or inline rename)
                if app.playlist_editing && can_edit {
                    ui.horizontal(|ui| {
                        let r = text_input(
                            ui,
                            theme,
                            "pl_rename_inline",
                            &mut app.playlist_rename_buf,
                            "Liste adı...",
                            300.0,
                            false,
                        );
                        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if button(ui, theme, "Kaydet", Some(Icon::Check), ButtonVariant::Primary, 32.0).clicked()
                            || enter
                        {
                            let nm = app.playlist_rename_buf.clone();
                            app.playlist_editing = false;
                            app.rename_playlist(&pl.id, &nm);
                        }
                        if button(ui, theme, "İptal", None, ButtonVariant::Ghost, 32.0).clicked() {
                            app.playlist_editing = false;
                        }
                    });
                } else {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&pl.name)
                                .font(typography::font_extrabold(38.0))
                                .color(theme.text_primary),
                        )
                        .wrap(),
                    );
                }

                ui.add_space(4.0);
                ui.label(typography::caption_strong("ÇALMA LİSTESİ", theme.text_muted));
            },
        );
    });

    // Dedicated clean Action Row directly BELOW hero (exact Image 2!)
    ui.add_space(22.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        if !detail.tracks.is_empty() && hero_play_fab(ui, theme, s.play_all).clicked() {
            app.play_queue(detail.tracks.clone(), 0, ctx);
        }
        if can_edit
            && icon_button(ui, theme, Icon::Edit, 34.0, app.playlist_editing, false, "Adlandır")
                .clicked()
        {
            app.playlist_editing = !app.playlist_editing;
            app.playlist_rename_buf = pl.name.clone();
        }
        if is_owner
            && hero_outline_pill(
                ui,
                theme,
                if pl.is_public { Icon::Globe } else { Icon::Lock },
                if pl.is_public { "Herkese Açık" } else { "Gizli" },
                false,
            )
            .clicked()
        {
            app.toggle_playlist_visibility(&pl.id);
        }
        if (pl.invite_code.is_some() || is_owner)
            && hero_outline_pill(ui, theme, Icon::Users, "Katılımcılar", app.playlist_share_open)
                .clicked()
        {
            app.playlist_share_open = !app.playlist_share_open;
        }
        if is_owner
            && icon_button(ui, theme, Icon::Trash, 34.0, false, false, s.delete).clicked()
        {
            app.delete_local_playlist(&pl.id, ctx);
        }
    });

    // Collaborative Share & Invite Panel
    if app.playlist_share_open {
        ui.add_space(MD);
        egui::Frame::NONE
            .fill(theme.surface)
            .stroke(Stroke::new(1.0, theme.border_subtle))
            .corner_radius(CornerRadius::same(RADIUS_XL))
            .inner_margin(Margin::same(16))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(typography::body_strong("Davet Kodu & Ortak Çalışanlar", theme.text_primary));
                    if let Some(ref code) = pl.invite_code {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if is_owner
                                && icon_button(ui, theme, Icon::Refresh, 28.0, false, false, "Kodu Yenile").clicked()
                            {
                                app.regenerate_playlist_invite(&pl.id, ctx);
                            }
                            if button(ui, theme, code, Some(Icon::Copy), ButtonVariant::Secondary, 28.0).clicked() {
                                ctx.copy_text(code.clone());
                                app.toast("Davet kodu kopyalandı!", false);
                            }
                        });
                    }
                });
                if is_owner {
                    ui.add_space(SM);
                    ui.horizontal(|ui| {
                        text_input(
                            ui,
                            theme,
                            "collab_user_in",
                            &mut app.collab_invite_user,
                            "@kullanıcı adı davet et...",
                            220.0,
                            false,
                        );
                        if chip(ui, theme, "Düzenleyici", app.collab_invite_role == "editor").clicked() {
                            app.collab_invite_role = "editor".to_string();
                        }
                        if chip(ui, theme, "İzleyici", app.collab_invite_role == "viewer").clicked() {
                            app.collab_invite_role = "viewer".to_string();
                        }
                        if button(ui, theme, "Davet Et", Some(Icon::Plus), ButtonVariant::Primary, 32.0).clicked()
                            && !app.collab_invite_user.trim().is_empty()
                        {
                            let u = app.collab_invite_user.clone();
                            let r = app.collab_invite_role.clone();
                            app.invite_playlist_collaborator(&pl.id, &u, &r, ctx);
                        }
                    });
                }
            });
    }

    ui.add_space(LG);
    if detail.tracks.is_empty() {
        empty_state(
            ui,
            theme,
            Icon::MusicNote,
            "Liste boş",
            "Şarkı satırlarındaki + simgesiyle veya sağ tıklayarak buraya şarkı ekleyebilirsin.",
        );
    } else {
        render_track_list(app, ui, ctx, theme, &detail.tracks, true);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_collection_header(
    app: &mut AetherApp,
    ui: &mut Ui,
    ctx: &egui::Context,
    theme: &Theme,
    badge: &str,
    title: &str,
    subtitle: &str,
    artwork: Option<&str>,
    tracks: &[Track],
    deletable_playlist_id: Option<String>,
) {
    let s = i18n::strings(app.lang);
    let total_secs: f64 = tracks.iter().map(|t| t.duration).sum();
    let meta_line = if total_secs > 10.0 && !subtitle.contains("dk") && !subtitle.contains("sa") {
        format!("{subtitle}  ·  {}", format_total_duration(total_secs))
    } else {
        subtitle.to_string()
    };

    // Clean borderless open hero matching Image 2 (zero heavy card box!)
    ui.horizontal(|ui| {
        let art_sz = 172.0;
        let (art_rect, _) = ui.allocate_exact_size(Vec2::splat(art_sz), Sense::hover());
        ui.painter().rect_filled(
            art_rect.translate(Vec2::new(0.0, 5.0)),
            CornerRadius::same(14),
            Color32::from_rgba_unmultiplied(0, 0, 0, 95),
        );
        if artwork.is_none() && badge == "KOLEKSİYON" {
            crate::ui::theme::paint_rounded_diag_gradient(
                ui.painter(),
                art_rect,
                14.0,
                theme.accent,
                Color32::from_rgb(56, 40, 128),
            );
            paint_icon(ui.painter(), art_rect.center(), 58.0, Icon::HeartFilled, Color32::WHITE);
        } else {
            app.images.paint_artwork(ui, art_rect, artwork, 14, theme, app.rt.handle());
        }
        ui.add_space(24.0);

        let info_w = (ui.available_width() - 8.0).max(200.0);
        ui.allocate_ui_with_layout(
            Vec2::new(info_w, art_sz),
            egui::Layout::bottom_up(Align::Min),
            |ui| {
                ui.add_space(6.0);
                ui.add(
                    egui::Label::new(typography::secondary(&meta_line, theme.text_secondary))
                        .wrap(),
                );
                ui.add_space(8.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(title)
                            .font(typography::font_extrabold(38.0))
                            .color(theme.text_primary),
                    )
                    .wrap(),
                );
                ui.add_space(4.0);
                ui.label(typography::caption_strong(badge, theme.text_muted));
            },
        );
    });

    // Dedicated clean Action Row directly BELOW hero (exact Image 2!)
    ui.add_space(22.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        if !tracks.is_empty() {
            if hero_play_fab(ui, theme, s.play_all).clicked() {
                app.play_queue(tracks.to_vec(), 0, ctx);
            }
            if hero_outline_pill(ui, theme, Icon::Shuffle, s.shuffle, false).clicked() {
                app.shuffle = true;
                app.play_queue(tracks.to_vec(), 0, ctx);
            }
            if let Some(first) = tracks.first() {
                if hero_outline_pill(ui, theme, Icon::Radio, s.radio, false).clicked() {
                    app.start_radio(first, ctx);
                }
            }
        }
        if let Some(pid) = deletable_playlist_id {
            if icon_button(ui, theme, Icon::Trash, 34.0, false, false, s.delete).clicked() {
                app.delete_local_playlist(&pid, ctx);
            }
        }
    });
    ui.add_space(20.0);
}
