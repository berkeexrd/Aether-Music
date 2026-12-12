//! Home, Search, and Discover views — polished to match Aether Music's visual hierarchy.

use egui::{Color32, CornerRadius, CursorIcon, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::app::{song_to_track, AetherApp, HomeShortcutKind, ModalState, Route};
use crate::core::i18n;
use crate::core::innertube::{YtAlbumItem, GENRE_CATALOG};
use crate::core::models::Track;
use crate::ui::anim::{animate_bool, SPEED_FAST};
use crate::ui::components::{
    album_card, artist_card, button, chip, ellipsize, empty_state, quick_pick_tile, shortcut_tile,
    status_badge, track_card, track_row, track_table_header, ButtonVariant, ShortcutTileAction,
    TrackRowAction,
};
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::theme::{lerp_color, Theme, HEIGHT_COMPACT, LG, MD, RADIUS_LG, RADIUS_XL, SM, XL};
use crate::ui::typography;

fn time_greeting(s: &'static i18n::Strings) -> &'static str {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let hour = ((secs / 3600) + 3) % 24;
    match hour {
        5..=11 => s.greeting_morning,
        12..=17 => s.greeting_afternoon,
        18..=22 => s.greeting_evening,
        _ => s.greeting_night,
    }
}

pub fn render_home(app: &mut AetherApp, ui: &mut Ui, ctx: &egui::Context, theme: &Theme) {
    let s = i18n::strings(app.lang);

    ui.horizontal(|ui| {
        ui.label(typography::hero(time_greeting(s), theme.text_primary));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if button(ui, theme, s.refresh, Some(Icon::Refresh), ButtonVariant::Secondary, HEIGHT_COMPACT).clicked() {
                app.active_mood = None;
                app.mood_genre_data = None;
                app.innertube.invalidate_home_cache();
                app.rebuild_home_shortcuts();
                app.fetch_home(ctx);
                app.fetch_recommendations(ctx);
            }
        });
    });

    ui.add_space(MD);

    // Mood filter chips (exact HomePage.tsx genre IDs)
    let moods: [(&str, Option<&str>); 5] = match app.lang {
        i18n::Language::Tr => [
            ("Tümü", None),
            ("Türkçe", Some("turkish")),
            ("Rahatlatıcı", Some("chill")),
            ("Antrenman", Some("workout")),
            ("Odaklanma", Some("focus")),
        ],
        i18n::Language::En => [
            ("All", None),
            ("Turkish", Some("turkish")),
            ("Chill", Some("chill")),
            ("Workout", Some("workout")),
            ("Focus", Some("focus")),
        ],
    };
    let mut picked_mood: Option<Option<(&str, &str)>> = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(SM, SM);
        for (label, genre_id) in moods {
            let selected = match (&app.active_mood, genre_id) {
                (None, None) => true,
                (Some(a), Some(_)) => a == label,
                _ => false,
            };
            if chip(ui, theme, label, selected).clicked() {
                picked_mood = Some(genre_id.map(|g| (label, g)));
            }
        }
    });
    if let Some(m) = picked_mood {
        app.select_mood(m, ctx);
    }

    ui.add_space(LG);

    // Mood Mode (matches HomePage.tsx mood branch)
    if let Some(mood_lbl) = app.active_mood.clone() {
        if let Some(gp) = app.mood_genre_data.clone() {
            let mood_tracks: Vec<Track> = gp.tracks.iter().map(song_to_track).collect();
            if !mood_tracks.is_empty() {
                render_quick_grid(app, ui, ctx, theme, &mood_tracks);
                render_track_shelf(app, ui, ctx, theme, "mood_songs", s.songs, &mood_tracks);
            }
            if !gp.albums.is_empty() {
                render_album_shelf(app, ui, ctx, theme, "mood_albums", s.popular, &gp.albums);
            }
        } else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(typography::body(format!("{mood_lbl} yükleniyor..."), theme.text_secondary));
            });
        }
        return;
    }

    // 1. Spotify-Style Stable Shortcut Grid (Liked Songs, Playlists, Top Artists, Stations)
    // Symmetrical 2-row grid (8 tiles on 4-col, 6 on 3-col, 4 on 2-col) — never jumps on track skip!
    if !app.home_shortcuts.is_empty() {
        render_home_shortcuts(app, ui, ctx, theme);
    }

    // 2. Personalized Stations & Recommended Tracks (exact Image 1!)
    if let Some(recs) = app.home_recs.clone() {
        if !recs.stations.is_empty() {
            let title = if app.lang == i18n::Language::Tr {
                "Dinlediklerine göre önerilen istasyonlar"
            } else {
                "Stations based on your listening"
            };
            render_album_shelf(app, ui, ctx, theme, "shelf_stations", title, &recs.stations);
        }
        if !recs.tracks.is_empty() {
            let rec_tracks: Vec<Track> = recs.tracks.iter().map(song_to_track).collect();
            let title = if app.lang == i18n::Language::Tr {
                "Bunları da sevebilirsin"
            } else {
                "You might also like"
            };
            render_track_shelf(app, ui, ctx, theme, "shelf_rec_tracks", title, &rec_tracks);
        }
    }

    // 3. Recently Played Shelf
    if !app.recent_tracks.is_empty() {
        let rec: Vec<Track> = app.recent_tracks.iter().take(10).cloned().collect();
        render_track_shelf(app, ui, ctx, theme, "shelf_recent", s.nav_recent, &rec);
    }

    // 4. User Playlists Shelf
    if !app.playlists.is_empty() {
        let pls = app.playlists.clone();
        let heading = if app.lang == i18n::Language::Tr {
            "Çalma listelerin"
        } else {
            "Your playlists"
        };
        ui.label(typography::section(heading, theme.text_primary));
        ui.add_space(10.0);
        let mut open_pl: Option<String> = None;
        egui::ScrollArea::horizontal()
            .id_salt("shelf_home_playlists")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    for pl in &pls {
                        let card_w = 172.0;
                        let card_h = card_w + 54.0;
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
                        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                        let h = animate_bool(ui.ctx(), resp.id.with("hplc"), resp.hovered(), SPEED_FAST);
                        let bg = lerp_color(theme.surface, theme.surface_elevated, h);
                        ui.painter().rect_filled(rect, CornerRadius::same(RADIUS_XL), bg);
                        let art = Rect::from_min_size(
                            Pos2::new(rect.left() + 11.0, rect.top() + 11.0),
                            Vec2::splat(card_w - 22.0),
                        );
                        app.images.paint_artwork(ui, art, pl.artwork_url.as_deref(), 8, theme, app.rt.handle());
                        let tf = typography::font_semibold(typography::SIZE_BODY - 0.3);
                        let tfit = ellipsize(ui.painter(), &pl.name, tf.clone(), card_w - 22.0);
                        ui.painter().text(
                            Pos2::new(rect.left() + 11.0, art.bottom() + 17.0),
                            egui::Align2::LEFT_CENTER,
                            tfit,
                            tf,
                            theme.text_primary,
                        );
                        ui.painter().text(
                            Pos2::new(rect.left() + 11.0, art.bottom() + 35.0),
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
                ui.add_space(4.0);
            });
        if let Some(pid) = open_pl {
            app.navigate(Route::Playlist(pid), ctx);
        }
        ui.add_space(XL);
    }

    if app.home_loading && app.home.is_none() {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(typography::body(s.loading, theme.text_secondary));
        });
        return;
    }

    if let Some(err) = app.home_error.clone() {
        empty_state(ui, theme, Icon::Refresh, "Bağlantı Hatası", &err);
        ui.vertical_centered(|ui| {
            if button(ui, theme, s.refresh, Some(Icon::Refresh), ButtonVariant::Primary, 36.0).clicked() {
                app.fetch_home(ctx);
            }
        });
        return;
    }

    if let Some(home) = app.home.clone() {
        render_album_shelf(app, ui, ctx, theme, "shelf_new", s.new_releases, &home.new_releases);
        render_album_shelf(app, ui, ctx, theme, "shelf_trending", s.trending, &home.trending);
        render_album_shelf(app, ui, ctx, theme, "shelf_popular", s.popular, &home.popular);
        render_album_shelf(app, ui, ctx, theme, "shelf_rec", s.recommended, &home.recommended);
    }
}

fn render_home_shortcuts(
    app: &mut AetherApp,
    ui: &mut Ui,
    ctx: &egui::Context,
    theme: &Theme,
) {
    let avail = ui.available_width();
    let cols = if avail >= 820.0 {
        4
    } else if avail >= 580.0 {
        3
    } else {
        2
    };
    let target_count = cols * 2;
    let shortcuts: Vec<_> = app.home_shortcuts.iter().take(target_count).cloned().collect();
    if shortcuts.is_empty() {
        return;
    }

    let gap = 10.0;
    let tile_w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).max(180.0);
    let active_sc = app.active_shortcut_key.clone();
    let cur_track_id = app.current_track().map(|t| t.id.clone());
    let is_playing = app.audio.snapshot().playing;

    let mut open_sc: Option<crate::app::HomeShortcut> = None;
    let mut play_sc: Option<crate::app::HomeShortcut> = None;
    let mut ctx_open: Option<(Pos2, Track)> = None;

    for row in shortcuts.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for sc in row {
                let is_active = active_sc.as_deref() == Some(sc.key.as_str())
                    || match &sc.kind {
                        HomeShortcutKind::Track(tr) => cur_track_id.as_deref() == Some(tr.id.as_str()),
                        _ => false,
                    };
                let is_liked = matches!(sc.kind, HomeShortcutKind::LikedSongs);
                match shortcut_tile(
                    ui,
                    theme,
                    &mut app.images,
                    app.rt.handle(),
                    &sc.key,
                    &sc.title,
                    sc.artwork_url.as_deref(),
                    is_liked,
                    is_active,
                    is_playing,
                    tile_w,
                ) {
                    ShortcutTileAction::None => {}
                    ShortcutTileAction::Open => open_sc = Some(sc.clone()),
                    ShortcutTileAction::PlayToggle => play_sc = Some(sc.clone()),
                    ShortcutTileAction::ContextMenu(pos) => {
                        if let HomeShortcutKind::Track(ref tr) = sc.kind {
                            ctx_open = Some((pos, tr.clone()));
                        }
                    }
                }
            }
        });
        ui.add_space(10.0);
    }

    if let Some(sc) = play_sc {
        app.play_home_shortcut(&sc, ctx);
    } else if let Some(sc) = open_sc {
        app.open_home_shortcut(&sc, ctx);
    }
    if let Some(cm) = ctx_open {
        app.context_menu = Some(cm);
    }
    ui.add_space(XL);
}

fn render_quick_grid(
    app: &mut AetherApp,
    ui: &mut Ui,
    ctx: &egui::Context,
    theme: &Theme,
    queue: &[Track],
) {
    let quick_picks: Vec<Track> = queue.iter().take(6).cloned().collect();
    let avail = ui.available_width();
    let cols = if avail >= 820.0 {
        4
    } else if avail >= 580.0 {
        3
    } else {
        2
    };
    let gap = 10.0;
    let tile_w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).max(180.0);
    let active_id = app.current_track().map(|t| t.id.clone());
    let is_playing = app.audio.snapshot().playing;
    let mut play_idx: Option<usize> = None;
    let mut toggle_cur = false;
    let mut ctx_open: Option<(Pos2, Track)> = None;

    for row in quick_picks.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (c, tr) in row.iter().enumerate() {
                let is_active = active_id.as_deref() == Some(tr.id.as_str());
                let resp = quick_pick_tile(
                    ui,
                    theme,
                    &mut app.images,
                    app.rt.handle(),
                    tr,
                    is_active,
                    is_playing,
                    tile_w,
                );
                if resp.clicked() {
                    if is_active {
                        toggle_cur = true;
                    } else {
                        let global_idx = queue.iter().position(|x| x.id == tr.id).unwrap_or(c);
                        play_idx = Some(global_idx);
                    }
                }
                if resp.secondary_clicked() {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        ctx_open = Some((pos, tr.clone()));
                    }
                }
            }
        });
        ui.add_space(10.0);
    }
    if toggle_cur {
        app.toggle_play_pause(ctx);
    } else if let Some(idx) = play_idx {
        app.play_queue(queue.to_vec(), idx, ctx);
    }
    if let Some(cm) = ctx_open {
        app.context_menu = Some(cm);
    }
    ui.add_space(XL);
}

pub fn render_track_shelf(
    app: &mut AetherApp,
    ui: &mut Ui,
    ctx: &egui::Context,
    theme: &Theme,
    id_salt: &str,
    heading: &str,
    tracks: &[Track],
) {
    if tracks.is_empty() {
        return;
    }
    ui.label(typography::section(heading, theme.text_primary));
    ui.add_space(10.0);

    let mut play_idx: Option<usize> = None;
    let mut ctx_open: Option<(Pos2, Track)> = None;
    egui::ScrollArea::horizontal()
        .id_salt(Id::new(id_salt))
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                for (i, tr) in tracks.iter().take(12).enumerate() {
                    let resp = track_card(ui, theme, &mut app.images, app.rt.handle(), tr, 172.0);
                    if resp.clicked() {
                        play_idx = Some(i);
                    }
                    if resp.secondary_clicked() {
                        if let Some(pos) = resp.interact_pointer_pos() {
                            ctx_open = Some((pos, tr.clone()));
                        }
                    }
                }
            });
            ui.add_space(4.0);
        });

    if let Some(idx) = play_idx {
        app.play_queue(tracks.to_vec(), idx, ctx);
    }
    if let Some(cm) = ctx_open {
        app.context_menu = Some(cm);
    }
    ui.add_space(XL);
}

pub fn render_album_shelf(
    app: &mut AetherApp,
    ui: &mut Ui,
    ctx: &egui::Context,
    theme: &Theme,
    id_salt: &str,
    heading: &str,
    albums: &[YtAlbumItem],
) {
    if albums.is_empty() {
        return;
    }
    ui.label(typography::section(heading, theme.text_primary));
    ui.add_space(10.0);

    let mut open_album: Option<String> = None;
    egui::ScrollArea::horizontal()
        .id_salt(Id::new(id_salt))
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                for alb in albums {
                    if album_card(ui, theme, &mut app.images, app.rt.handle(), alb, 174.0).clicked() {
                        open_album = Some(alb.id.clone());
                    }
                }
            });
            ui.add_space(4.0);
        });

    if let Some(id) = open_album {
        app.navigate(Route::Album(id), ctx);
    }
    ui.add_space(XL);
}

pub fn render_search(app: &mut AetherApp, ui: &mut Ui, ctx: &egui::Context, theme: &Theme) {
    let s = i18n::strings(app.lang);

    if app.search_loading {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(typography::body(s.loading, theme.text_secondary));
        });
        ui.add_space(MD);
    }

    if let Some(res) = app.search_results.clone() {
        let tracks: Vec<Track> = res.tracks.iter().map(song_to_track).collect();

        // Spotify / Aether 2-column Hero: Top Result (Left) + Top 4 Songs (Right)
        if let Some(top) = tracks.first().cloned() {
            let avail = ui.available_width();
            let top_w = (avail * 0.36).clamp(290.0, 390.0);
            let mut play_top = false;
            let mut play_right_idx: Option<usize> = None;
            let mut like_tr: Option<Track> = None;
            let mut radio_tr: Option<Track> = None;
            let mut add_tr: Option<Track> = None;

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 20.0;

                // Left: Top Result Card
                ui.vertical(|ui| {
                    ui.set_width(top_w);
                    ui.label(typography::section("En İyi Sonuç", theme.text_primary));
                    ui.add_space(10.0);

                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(top_w, 224.0), Sense::click());
                    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                    let h = animate_bool(ui.ctx(), resp.id.with("topres"), resp.hovered(), SPEED_FAST);
                    let bg = lerp_color(theme.surface, theme.surface_elevated, h);
                    ui.painter().rect(
                        rect,
                        CornerRadius::same(RADIUS_XL),
                        bg,
                        Stroke::new(1.0, lerp_color(theme.border_subtle, theme.border_hover, h)),
                        StrokeKind::Inside,
                    );

                    let art = Rect::from_min_size(Pos2::new(rect.left() + 18.0, rect.top() + 18.0), Vec2::splat(92.0));
                    app.images.paint_artwork(ui, art, top.artwork_url.as_deref(), RADIUS_LG, theme, app.rt.handle());

                    let title_clip = Rect::from_min_max(
                        Pos2::new(rect.left() + 18.0, art.bottom() + 14.0),
                        Pos2::new(rect.right() - 72.0, rect.bottom() - 42.0),
                    );
                    let top_title_font = typography::font_bold(20.0);
                    let top_sub_font = typography::font_regular(typography::SIZE_BODY);
                    let top_title_fit = ellipsize(ui.painter(), &top.title, top_title_font.clone(), title_clip.width());
                    let top_artist_fit = ellipsize(ui.painter(), &top.artist, top_sub_font.clone(), title_clip.width());
                    ui.painter().with_clip_rect(title_clip).text(
                        Pos2::new(title_clip.left(), title_clip.top() + 14.0),
                        egui::Align2::LEFT_CENTER,
                        top_title_fit,
                        top_title_font,
                        theme.text_primary,
                    );
                    let art_link_rect = Rect::from_min_size(
                        Pos2::new(title_clip.left(), title_clip.top() + 28.0),
                        Vec2::new(title_clip.width().min(200.0), 20.0),
                    );
                    let art_link_resp = ui
                        .interact(art_link_rect, ui.id().with("topres_artist"), Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand);
                    let sub_col = if art_link_resp.hovered() {
                        theme.text_primary
                    } else {
                        theme.text_secondary
                    };
                    let art_g = ui.painter().with_clip_rect(title_clip).text(
                        Pos2::new(title_clip.left(), title_clip.top() + 38.0),
                        egui::Align2::LEFT_CENTER,
                        top_artist_fit,
                        top_sub_font,
                        sub_col,
                    );
                    if art_link_resp.hovered() {
                        ui.painter().line_segment(
                            [
                                Pos2::new(art_g.left(), art_g.bottom() + 1.0),
                                Pos2::new(art_g.right().min(title_clip.right()), art_g.bottom() + 1.0),
                            ],
                            Stroke::new(1.0, sub_col),
                        );
                    }

                    // Badge at bottom left
                    let badge_pos = Pos2::new(rect.left() + 18.0, rect.bottom() - 32.0);
                    ui.allocate_new_ui(
                        egui::UiBuilder::new().max_rect(Rect::from_min_size(badge_pos, Vec2::new(100.0, 24.0))),
                        |ui| status_badge(ui, "Şarkı", theme.accent),
                    );

                    // Big Play FAB bottom right
                    let play_c = Pos2::new(rect.right() - 36.0, rect.bottom() - 36.0);
                    ui.painter().circle_filled(play_c, 22.0, lerp_color(theme.accent, theme.accent_hover, h));
                    paint_icon(ui.painter(), play_c, 16.0, Icon::Play, Color32::WHITE);

                    if art_link_resp.clicked() {
                        if let Some(ref aid) = top.artist_id {
                            app.navigate(Route::Artist(aid.clone()), ctx);
                        } else {
                            app.trigger_search(top.artist.clone(), ctx);
                        }
                    } else if resp.clicked() {
                        play_top = true;
                    }
                });

                // Right: Top 4 Songs
                ui.vertical(|ui| {
                    let right_w = (avail - top_w - 20.0).max(260.0);
                    ui.set_width(right_w);
                    ui.label(typography::section(s.songs, theme.text_primary));
                    ui.add_space(10.0);

                    let active_id = app.current_track().map(|t| t.id.clone());
                    let is_playing = app.audio.snapshot().playing;
                    for (idx, tr) in tracks.iter().take(4).enumerate() {
                        let is_act = active_id.as_deref() == Some(tr.id.as_str());
                        let is_lk = app.liked_ids.contains(&tr.id);
                        match track_row(ui, theme, &mut app.images, app.rt.handle(), idx, tr, is_act, is_playing, is_lk, false) {
                            TrackRowAction::None => {}
                            TrackRowAction::Play => play_right_idx = Some(idx),
                            TrackRowAction::ToggleLike => like_tr = Some(tr.clone()),
                            TrackRowAction::StartRadio => radio_tr = Some(tr.clone()),
                            TrackRowAction::AddToPlaylist => add_tr = Some(tr.clone()),
                            TrackRowAction::OpenArtist => {
                                if let Some(ref aid) = tr.artist_id {
                                    app.navigate(Route::Artist(aid.clone()), ctx);
                                } else {
                                    app.trigger_search(tr.artist.clone(), ctx);
                                }
                            }
                            TrackRowAction::OpenAlbum => {
                                if let Some(ref aid) = tr.album_id {
                                    app.navigate(Route::Album(aid.clone()), ctx);
                                }
                            }
                            TrackRowAction::ContextMenu(pos) => {
                                app.context_menu = Some((pos, tr.clone()));
                            }
                        }
                    }
                });
            });

            if play_top {
                app.play_queue(tracks.clone(), 0, ctx);
            } else if let Some(i) = play_right_idx {
                app.play_queue(tracks.clone(), i, ctx);
            }
            if let Some(t) = like_tr {
                app.toggle_like(&t);
            }
            if let Some(t) = radio_tr {
                app.start_radio(&t, ctx);
            }
            if let Some(t) = add_tr {
                app.modal = ModalState::AddToPlaylist { track: t };
            }

            ui.add_space(XL);
        }

        if !res.albums.is_empty() {
            render_album_shelf(app, ui, ctx, theme, "search_albums", s.albums, &res.albums);
        }

        if !res.artists.is_empty() {
            ui.label(typography::section(s.artists, theme.text_primary));
            ui.add_space(10.0);
            let mut open_artist: Option<String> = None;
            egui::ScrollArea::horizontal().id_salt("search_artists").show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    for art in &res.artists {
                        if artist_card(ui, theme, &mut app.images, app.rt.handle(), art, 152.0).clicked() {
                            open_artist = Some(art.id.clone());
                        }
                    }
                });
            });
            if let Some(aid) = open_artist {
                app.navigate(Route::Artist(aid), ctx);
            }
            ui.add_space(XL);
        }

        if tracks.len() > 4 {
            ui.label(typography::section("Tüm Şarkı Sonuçları", theme.text_primary));
            ui.add_space(SM);
            render_track_list(app, ui, ctx, theme, &tracks, true);
            ui.add_space(XL);
        }

        if res.tracks.is_empty() && res.albums.is_empty() && res.artists.is_empty() {
            empty_state(ui, theme, Icon::Search, "Sonuç bulunamadı", &res.query);
        }
        return;
    }

    if !app.search_history.is_empty() {
        let mut clear_all = false;
        ui.horizontal(|ui| {
            ui.label(typography::section("Son Aramalar", theme.text_primary));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if button(ui, theme, "Tümünü Temizle", Some(Icon::Trash), ButtonVariant::Ghost, 26.0).clicked() {
                    clear_all = true;
                }
            });
        });
        ui.add_space(SM);
        let hist = app.search_history.clone();
        let mut clicked_q: Option<String> = None;
        let mut delete_q: Option<String> = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(SM, SM);
            for q in &hist {
                let font = typography::font_semibold(typography::SIZE_SECONDARY);
                let text_w = ui
                    .painter()
                    .layout_no_wrap(q.clone(), font.clone(), theme.text_primary)
                    .size()
                    .x
                    .min(220.0);
                let pill_w = 14.0 + 14.0 + 6.0 + text_w + 8.0 + 20.0 + 8.0;
                let (rect, _) = ui.allocate_exact_size(Vec2::new(pill_w, 32.0), Sense::hover());

                let close_rect = Rect::from_center_size(
                    Pos2::new(rect.right() - 16.0, rect.center().y),
                    Vec2::splat(20.0),
                );
                let main_rect = Rect::from_min_max(rect.min, Pos2::new(close_rect.left() - 2.0, rect.bottom()));

                let main_resp = ui
                    .interact(main_rect, ui.id().with(("sh_open", q)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                let close_resp = ui
                    .interact(close_rect, ui.id().with(("sh_del", q)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text("Aramayı sil");

                let hov = main_resp.hovered() || close_resp.hovered();
                let h = animate_bool(ui.ctx(), main_resp.id.with("h"), hov, SPEED_FAST);
                let bg = lerp_color(theme.surface, theme.surface_elevated, h);
                let bd = lerp_color(theme.border_subtle, theme.border_hover, h);
                ui.painter().rect(
                    rect,
                    CornerRadius::same(16),
                    bg,
                    Stroke::new(1.0, bd),
                    StrokeKind::Inside,
                );
                paint_icon(
                    ui.painter(),
                    Pos2::new(rect.left() + 15.0, rect.center().y),
                    12.0,
                    Icon::Clock,
                    lerp_color(theme.text_muted, theme.text_secondary, h),
                );
                let fit = ellipsize(ui.painter(), q, font.clone(), text_w + 2.0);
                ui.painter().text(
                    Pos2::new(rect.left() + 28.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    fit,
                    font,
                    lerp_color(theme.text_secondary, theme.text_primary, h),
                );
                if close_resp.hovered() {
                    ui.painter().circle_filled(close_rect.center(), 9.0, Color32::from_rgba_unmultiplied(255, 255, 255, 22));
                }
                paint_icon(
                    ui.painter(),
                    close_rect.center(),
                    10.0,
                    Icon::Close,
                    if close_resp.hovered() { theme.error } else { theme.text_muted },
                );

                if close_resp.clicked() {
                    delete_q = Some(q.clone());
                } else if main_resp.clicked() {
                    clicked_q = Some(q.clone());
                }
            }
        });
        if clear_all {
            app.clear_search_history();
        } else if let Some(dq) = delete_q {
            app.remove_search_history(&dq);
        } else if let Some(q) = clicked_q {
            app.trigger_search(q, ctx);
        }
        ui.add_space(XL);
    }

    ui.horizontal(|ui| {
        ui.label(typography::section(s.genres, theme.text_primary));
        ui.add_space(8.0);
        ui.label(typography::caption("Ruh haline veya tarza göre keşfet", theme.text_muted));
    });
    ui.add_space(MD);
    let avail = ui.available_width();
    let cols = ((avail / 245.0).floor() as usize).clamp(2, 4);
    let gap = 14.0;
    let card_w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).max(185.0);
    let card_h = 116.0;
    let mut open_genre: Option<String> = None;

    for row in GENRE_CATALOG.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for g in row {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                let h = animate_bool(ui.ctx(), resp.id.with("gc"), resp.hovered(), SPEED_FAST);
                let col1 = parse_hex_color(g.color);
                let col2 = parse_hex_color(g.color2);

                // Rich dark-luxe dual-tone card gradient (restrained, never neon)
                let c_tl = lerp_color(Color32::from_rgb(26, 26, 36), col1, 0.44 + h * 0.14);
                let c_br = lerp_color(Color32::from_rgb(14, 14, 21), col2, 0.34 + h * 0.10);
                let painter = ui.painter().with_clip_rect(rect);

                crate::ui::theme::paint_rounded_diag_gradient(&painter, rect, RADIUS_XL as f32, c_tl, c_br);

                // Subtle bottom-right vinyl disc & glowing harmonic rings motif (clipped neatly inside card)
                let disc_center = Pos2::new(rect.right() - 22.0, rect.bottom() - 10.0 - h * 4.0);
                painter.circle_filled(
                    disc_center,
                    48.0,
                    Color32::from_rgba_unmultiplied(col1.r(), col1.g(), col1.b(), (24.0 + h * 20.0) as u8),
                );
                painter.circle_stroke(
                    disc_center,
                    44.0,
                    Stroke::new(1.2, Color32::from_rgba_unmultiplied(255, 255, 255, (18.0 + h * 18.0) as u8)),
                );
                painter.circle_filled(
                    disc_center,
                    31.0,
                    Color32::from_rgba_unmultiplied(10, 10, 16, 130),
                );
                painter.circle_stroke(
                    disc_center,
                    22.0,
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 20)),
                );
                painter.circle_filled(
                    disc_center,
                    12.0,
                    Color32::from_rgba_unmultiplied(col1.r(), col1.g(), col1.b(), (155.0 + h * 50.0) as u8),
                );
                painter.circle_filled(disc_center, 3.5, Color32::from_rgb(14, 14, 20));

                // Category icon badge on the vinyl center-left accent
                let genre_icon = match g.id {
                    "turkish" | "pop" => Icon::Sparkles,
                    "turkish-rap" | "hip-hop" => Icon::Lyrics,
                    "arabesk" | "nostalji" => Icon::HeartFilled,
                    "turkish-rock" | "rnb" => Icon::Disc,
                    "chill" | "focus" => Icon::Headphones,
                    "workout" | "electronic" => Icon::Radio,
                    _ => Icon::MusicNote,
                };
                let badge_rect = Rect::from_min_size(Pos2::new(rect.left() + 16.0, rect.top() + 14.0), Vec2::splat(26.0));
                painter.rect_filled(
                    badge_rect,
                    CornerRadius::same(8),
                    Color32::from_rgba_unmultiplied(255, 255, 255, (22.0 + h * 16.0) as u8),
                );
                paint_icon(&painter, badge_rect.center(), 13.5, genre_icon, Color32::WHITE);

                // Crisp left-aligned title + artist/vibe subtitle with safe width away from disc
                let max_tw = (card_w - 86.0).max(90.0);
                let tf = typography::font_bold(16.5);
                let tfit = ellipsize(&painter, g.name, tf.clone(), max_tw);
                painter.text(
                    Pos2::new(rect.left() + 16.0, rect.top() + 61.0),
                    egui::Align2::LEFT_CENTER,
                    tfit,
                    tf,
                    Color32::WHITE,
                );
                let sf = typography::font_regular(11.5);
                let sfit = ellipsize(&painter, g.subtitle, sf.clone(), max_tw);
                painter.text(
                    Pos2::new(rect.left() + 16.0, rect.top() + 83.0),
                    egui::Align2::LEFT_CENTER,
                    sfit,
                    sf,
                    Color32::from_rgba_unmultiplied(240, 242, 252, (175.0 + h * 40.0) as u8),
                );

                // Crisp outer border highlight on hover
                ui.painter().rect_stroke(
                    rect,
                    CornerRadius::same(RADIUS_XL),
                    Stroke::new(
                        1.0,
                        Color32::from_rgba_unmultiplied(255, 255, 255, (18.0 + h * 34.0) as u8),
                    ),
                    StrokeKind::Inside,
                );
                if resp.clicked() {
                    open_genre = Some(g.id.to_string());
                }
            }
        });
        ui.add_space(gap);
    }
    if let Some(gid) = open_genre {
        app.navigate(Route::Genre(gid), ctx);
    }
}

pub fn render_discover(app: &mut AetherApp, ui: &mut Ui, ctx: &egui::Context, theme: &Theme) {
    let s = i18n::strings(app.lang);
    ui.horizontal(|ui| {
        ui.label(typography::hero(s.nav_discover, theme.text_primary));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            for (code, label) in [("title", "A–Z"), ("newest", "Yeni"), ("popular", "Popüler")] {
                if chip(ui, theme, label, app.discover_sort == code).clicked() {
                    app.discover_sort = code.to_string();
                    app.fetch_discover(ctx);
                }
            }
        });
    });
    ui.add_space(MD);

    let mut genre_changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(SM, SM);
        if chip(ui, theme, "Tümü", app.discover_genre.is_none()).clicked() {
            app.discover_genre = None;
            genre_changed = true;
        }
        for g in GENRE_CATALOG {
            let sel = app.discover_genre.as_deref() == Some(g.id);
            if chip(ui, theme, g.name, sel).clicked() {
                app.discover_genre = Some(g.id.to_string());
                genre_changed = true;
            }
        }
    });
    if genre_changed {
        app.fetch_discover(ctx);
    }

    ui.add_space(LG);

    if app.discover_loading {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(typography::body(s.loading, theme.text_secondary));
        });
        return;
    }

    if let Some(data) = app.discover_data.clone() {
        render_album_grid(app, ui, ctx, theme, &data.albums);
    }
}

pub fn render_album_grid(
    app: &mut AetherApp,
    ui: &mut Ui,
    ctx: &egui::Context,
    theme: &Theme,
    albums: &[YtAlbumItem],
) {
    let avail = ui.available_width();
    let cols = ((avail / 188.0).floor() as usize).clamp(2, 6);
    let gap = 14.0;
    let card_w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).clamp(146.0, 210.0);
    let mut open_album: Option<String> = None;

    for row in albums.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for alb in row {
                if album_card(ui, theme, &mut app.images, app.rt.handle(), alb, card_w).clicked() {
                    open_album = Some(alb.id.clone());
                }
            }
        });
        ui.add_space(gap);
    }
    if let Some(id) = open_album {
        app.navigate(Route::Album(id), ctx);
    }
}

pub fn render_track_list(
    app: &mut AetherApp,
    ui: &mut Ui,
    ctx: &egui::Context,
    theme: &Theme,
    tracks: &[Track],
    show_album: bool,
) {
    track_table_header(ui, theme, show_album);
    let active_id = app.current_track().map(|t| t.id.clone());
    let is_playing = app.audio.snapshot().playing;
    let mut play_idx: Option<usize> = None;
    let mut toggle_like_tr: Option<Track> = None;
    let mut radio_tr: Option<Track> = None;
    let mut add_pl_tr: Option<Track> = None;

    for (idx, tr) in tracks.iter().enumerate() {
        let is_active = active_id.as_deref() == Some(tr.id.as_str());
        let is_liked = app.liked_ids.contains(&tr.id);
        match track_row(
            ui,
            theme,
            &mut app.images,
            app.rt.handle(),
            idx,
            tr,
            is_active,
            is_playing,
            is_liked,
            show_album,
        ) {
            TrackRowAction::None => {}
            TrackRowAction::Play => play_idx = Some(idx),
            TrackRowAction::ToggleLike => toggle_like_tr = Some(tr.clone()),
            TrackRowAction::StartRadio => radio_tr = Some(tr.clone()),
            TrackRowAction::AddToPlaylist => add_pl_tr = Some(tr.clone()),
            TrackRowAction::OpenArtist => {
                if let Some(ref aid) = tr.artist_id {
                    app.navigate(Route::Artist(aid.clone()), ctx);
                } else {
                    app.trigger_search(tr.artist.clone(), ctx);
                }
            }
            TrackRowAction::OpenAlbum => {
                if let Some(ref aid) = tr.album_id {
                    app.navigate(Route::Album(aid.clone()), ctx);
                }
            }
            TrackRowAction::ContextMenu(pos) => {
                app.context_menu = Some((pos, tr.clone()));
            }
        }
    }

    if let Some(i) = play_idx {
        app.play_queue(tracks.to_vec(), i, ctx);
    }
    if let Some(t) = toggle_like_tr {
        app.toggle_like(&t);
    }
    if let Some(t) = radio_tr {
        app.start_radio(&t, ctx);
    }
    if let Some(t) = add_pl_tr {
        app.modal = ModalState::AddToPlaylist { track: t };
    }
}

pub fn parse_hex_color(hex: &str) -> Color32 {
    let clean = hex.trim_start_matches('#');
    if clean.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&clean[0..2], 16),
            u8::from_str_radix(&clean[2..4], 16),
            u8::from_str_radix(&clean[4..6], 16),
        ) {
            return Color32::from_rgb(r, g, b);
        }
    }
    Color32::from_rgb(124, 92, 255)
}
