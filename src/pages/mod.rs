//! Frameless custom window shell matching Aether Music's desktop layout:
//! Integrated draggable TopBar + custom Min/Max/Close + 8-way resize edges,
//! Obsidian Sidebar, Ambient-Glow Content Area, Contextual Drawer, PlayerBar.

pub mod home_search;
pub mod library_detail;
pub mod profile_settings;

use std::time::Instant;

use egui::{
    Align, Color32, CornerRadius, CursorIcon, Layout, Margin, Pos2, Rect, ResizeDirection, Sense,
    Stroke, StrokeKind, Vec2, ViewportCommand,
};

use crate::app::{AetherApp, ModalState, RepeatMode, Route, SideDrawer, SidebarMenuTarget};
use crate::core::audio_devices::list_audio_outputs;
use crate::core::i18n::{self, Language};
use crate::ui::anim::{animate_float, SPEED_NORMAL};
use crate::ui::components::{
    button, custom_slider, ellipsize, format_time, icon_button, sidebar_item,
    sidebar_playlist_item, window_control_button, ButtonVariant,
};
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::theme::{paint_ambient_glow_slice, Theme, HEIGHT_COMPACT, RADIUS_MD, SM};
use crate::ui::typography;

pub fn render_app_shell(app: &mut AetherApp, ctx: &egui::Context) {
    let theme = app.theme();
    let s = i18n::strings(app.lang);

    handle_window_edge_resize(ctx);

    // 1. Bottom Player Bar (88px — exact Aether WebView height & chrome)
    egui::TopBottomPanel::bottom("player_bar")
        .exact_height(88.0)
        .frame(
            egui::Frame::NONE
                .fill(Color32::from_rgb(13, 13, 19))
                .stroke(Stroke::new(1.0, theme.border_subtle))
                .inner_margin(Margin::symmetric(18, 10)),
        )
        .show(ctx, |ui| {
            render_player_bar(app, ui, ctx, &theme);
        });

    // 1b. Spotify Connect Live Remote Bar (appears automatically when phone / another device is actively playing,
    // and stays latched if you remotely pause it so you can resume with one click!)
    let latch_key = egui::Id::new("connect_latched_remote_id");
    let local_playing = app.audio.snapshot().playing;
    let active_remote_dev = if local_playing {
        ctx.data_mut(|d| d.remove::<String>(latch_key));
        None
    } else {
        let playing_dev = app
            .connect_devices
            .iter()
            .find(|d| d.device_id != app.device_id && d.playing && d.track.is_some())
            .cloned();
        if let Some(ref pd) = playing_dev {
            ctx.data_mut(|d| d.insert_temp(latch_key, pd.device_id.clone()));
            playing_dev
        } else {
            let latched_id: Option<String> = ctx.data(|d| d.get_temp(latch_key));
            latched_id.and_then(|id| {
                app.connect_devices
                    .iter()
                    .find(|d| d.device_id == id && d.track.is_some())
                    .cloned()
            })
        }
    };
    if let Some(rdev) = active_remote_dev {
        let mut remote_action: Option<&'static str> = None;
        let mut do_takeover = false;
        egui::TopBottomPanel::bottom("connect_live_strip")
            .exact_height(34.0)
            .frame(
                egui::Frame::NONE
                    .fill(Color32::from_rgb(20, 34, 28))
                    .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(63, 185, 132, 80)))
                    .inner_margin(Margin::symmetric(18, 4)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let is_mob = rdev.kind.eq_ignore_ascii_case("mobile")
                        || rdev.kind.eq_ignore_ascii_case("android");
                    let (dr, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    ui.painter().circle_filled(
                        dr.center(),
                        4.0,
                        if rdev.playing { theme.success } else { theme.text_muted },
                    );
                    let (ir, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                    paint_icon(
                        ui.painter(),
                        ir.center(),
                        14.0,
                        if is_mob { Icon::Smartphone } else { Icon::Laptop },
                        theme.success,
                    );
                    let song_txt = rdev
                        .track
                        .as_ref()
                        .map(|t| format!("{} — {}", t.title, t.artist))
                        .unwrap_or_default();
                    let status_txt = if rdev.playing {
                        format!("{} üzerinde çalıyor", rdev.name)
                    } else {
                        format!("{} · Duraklatıldı", rdev.name)
                    };
                    let label = format!("{}  •  {}", status_txt, song_txt);
                    let max_lw = (ui.available_width() - 230.0).max(120.0);
                    let lf = typography::font_semibold(12.2);
                    ui.label(
                        egui::RichText::new(ellipsize(ui.painter(), &label, lf.clone(), max_lw))
                            .font(lf)
                            .color(Color32::from_rgb(220, 248, 234)),
                    );

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if button(ui, &theme, "Burada Çal", Some(Icon::Play), ButtonVariant::Primary, 24.0).clicked() {
                            do_takeover = true;
                        }
                        if icon_button(ui, &theme, Icon::Next, 24.0, false, false, "Sonraki (Uzak)").clicked() {
                            remote_action = Some("next");
                        }
                        if icon_button(
                            ui,
                            &theme,
                            if rdev.playing { Icon::Pause } else { Icon::Play },
                            24.0,
                            false,
                            false,
                            "Duraklat / Devam (Uzak)",
                        )
                        .clicked()
                        {
                            remote_action = Some("toggle_play");
                        }
                        if icon_button(ui, &theme, Icon::Prev, 24.0, false, false, "Önceki (Uzak)").clicked() {
                            remote_action = Some("prev");
                        }
                    });
                });
            });
        if do_takeover {
            app.take_over_from_device(&rdev, ctx);
        } else if let Some(act) = remote_action {
            app.send_remote_control(&rdev.device_id, act, 0.0);
        }
    }

    // 2. Left Collapsible Spotify-style Sidebar (smoothly glides 248px <-> 72px)
    let sb_target_w = if app.sidebar_collapsed { 72.0 } else { 248.0 };
    let sb_width = animate_float(ctx, egui::Id::new("sidebar_width_anim"), sb_target_w, SPEED_NORMAL);
    let sb_compact = sb_width < 132.0;

    egui::SidePanel::left("sidebar")
        .exact_width(sb_width)
        .resizable(false)
        .frame(
            egui::Frame::NONE
                .fill(theme.shell)
                .stroke(Stroke::new(1.0, theme.border_subtle))
                .inner_margin(Margin::symmetric(if sb_compact { 8 } else { 12 }, 16)),
        )
        .show(ctx, |ui| {
            // Draggable Brand Header + Spotify Collapse / Expand Toggle
            if sb_compact {
                ui.vertical_centered(|ui| {
                    if icon_button(
                        ui,
                        &theme,
                        Icon::PanelLeftOpen,
                        36.0,
                        false,
                        false,
                        "Kenar çubuğunu genişlet",
                    )
                    .clicked()
                    {
                        app.sidebar_collapsed = false;
                    }
                });
            } else {
                ui.horizontal(|ui| {
                    ui.set_min_height(34.0);
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new("Aether")
                            .font(typography::font_extrabold(21.0))
                            .color(theme.text_primary),
                    );
                    let drag_w = (ui.available_width() - 34.0).max(8.0);
                    let (drag_rect, drag) = ui.allocate_exact_size(
                        Vec2::new(drag_w, 32.0),
                        Sense::click_and_drag(),
                    );
                    let _ = drag_rect;
                    if drag.drag_started_by(egui::PointerButton::Primary) {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(
                            ui,
                            &theme,
                            Icon::PanelLeftClose,
                            28.0,
                            false,
                            false,
                            "Kenar çubuğunu daralt",
                        )
                        .clicked()
                        {
                            app.sidebar_collapsed = true;
                        }
                    });
                });
            }

            ui.add_space(12.0);

            if sidebar_item(ui, &theme, Icon::Home, s.nav_home, app.route == Route::Home, sb_compact).clicked() {
                app.navigate(Route::Home, ctx);
            }
            if sidebar_item(ui, &theme, Icon::Search, s.nav_search, app.route == Route::Search, sb_compact).clicked() {
                app.navigate(Route::Search, ctx);
            }
            if sidebar_item(ui, &theme, Icon::Discover, s.nav_discover, app.route == Route::Discover, sb_compact).clicked() {
                app.navigate(Route::Discover, ctx);
            }
            if sidebar_item(ui, &theme, Icon::Library, s.nav_library, app.route == Route::Library, sb_compact).clicked() {
                app.navigate(Route::Library, ctx);
            }
            if sidebar_item(ui, &theme, Icon::Settings, s.nav_settings, app.route == Route::Settings, sb_compact).clicked() {
                app.navigate(Route::Settings, ctx);
            }

            if sb_compact {
                ui.add_space(8.0);
                let (div_r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), Sense::hover());
                ui.painter().line_segment(
                    [
                        Pos2::new(div_r.center().x - 16.0, div_r.center().y),
                        Pos2::new(div_r.center().x + 16.0, div_r.center().y),
                    ],
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 22)),
                );
                ui.add_space(6.0);
            } else {
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    ui.label(typography::caption_strong("KİTAPLIK", theme.text_muted));
                });
                ui.add_space(4.0);
            }

            let liked_sel = app.route == Route::Liked;
            let liked_resp = sidebar_item(
                ui,
                &theme,
                if liked_sel { Icon::HeartFilled } else { Icon::Heart },
                s.nav_liked,
                liked_sel,
                sb_compact,
            );
            if liked_resp.clicked() {
                app.navigate(Route::Liked, ctx);
            }
            if liked_resp.secondary_clicked() {
                if let Some(pos) = liked_resp.interact_pointer_pos() {
                    app.sidebar_menu = Some((pos, SidebarMenuTarget::Library("liked")));
                }
            }

            let rec_resp = sidebar_item(ui, &theme, Icon::Sparkles, s.nav_recent, app.route == Route::Recent, sb_compact);
            if rec_resp.clicked() {
                app.navigate(Route::Recent, ctx);
            }
            if rec_resp.secondary_clicked() {
                if let Some(pos) = rec_resp.interact_pointer_pos() {
                    app.sidebar_menu = Some((pos, SidebarMenuTarget::Library("recent")));
                }
            }

            let loc_resp = sidebar_item(ui, &theme, Icon::Disc, s.nav_local, app.route == Route::Local, sb_compact);
            if loc_resp.clicked() {
                app.navigate(Route::Local, ctx);
            }
            if loc_resp.secondary_clicked() {
                if let Some(pos) = loc_resp.interact_pointer_pos() {
                    app.sidebar_menu = Some((pos, SidebarMenuTarget::Library("local")));
                }
            }

            if sb_compact {
                ui.add_space(8.0);
                let (div_r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), Sense::hover());
                ui.painter().line_segment(
                    [
                        Pos2::new(div_r.center().x - 16.0, div_r.center().y),
                        Pos2::new(div_r.center().x + 16.0, div_r.center().y),
                    ],
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 22)),
                );
                ui.add_space(4.0);
                ui.vertical_centered(|ui| {
                    if icon_button(ui, &theme, Icon::Plus, 34.0, false, false, s.create_playlist).clicked() {
                        app.modal = ModalState::CreatePlaylist { name: String::new() };
                    }
                });
                ui.add_space(6.0);
            } else {
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    ui.label(typography::caption_strong(s.nav_playlists, theme.text_muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, &theme, Icon::Plus, 24.0, false, false, s.create_playlist).clicked() {
                            app.modal = ModalState::CreatePlaylist { name: String::new() };
                        }
                    });
                });
                ui.add_space(6.0);
            }

            if app.playlists.is_empty() {
                if !sb_compact {
                    ui.horizontal(|ui| {
                        ui.add_space(10.0);
                        ui.add(
                            egui::Label::new(typography::caption(
                                "Henüz çalma listen yok. Başlamak için bir tane oluştur.",
                                theme.text_muted,
                            ))
                            .wrap(),
                        );
                    });
                }
            } else {
                let playlists: Vec<(crate::core::models::Playlist, Option<String>)> = app
                    .playlists
                    .iter()
                    .map(|pl| {
                        let art = pl.artwork_url.clone().or_else(|| {
                            app.cloud_playlist_tracks
                                .get(&pl.id)
                                .and_then(|v| v.first())
                                .and_then(|t| t.artwork_url.clone())
                        });
                        (pl.clone(), art)
                    })
                    .collect();
                let mut open_pl: Option<String> = None;
                let mut commit_rename: Option<(String, String)> = None;
                let mut cancel_rename = false;
                let mut open_pl_menu: Option<(Pos2, crate::core::models::Playlist)> = None;

                egui::ScrollArea::vertical()
                    .id_salt("sidebar_playlists")
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                    .show(ui, |ui| {
                        for (pl, art_url) in &playlists {
                            if !sb_compact && app.renaming_playlist_id.as_deref() == Some(pl.id.as_str()) {
                                let ed = egui::TextEdit::singleline(&mut app.rename_playlist_buf)
                                    .desired_width(ui.available_width() - 8.0);
                                let r = ui.add(ed);
                                if !r.has_focus() {
                                    r.request_focus();
                                }
                                if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                    commit_rename = Some((pl.id.clone(), app.rename_playlist_buf.clone()));
                                } else if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                    cancel_rename = true;
                                }
                            } else {
                                let sel = app.route == Route::Playlist(pl.id.clone());
                                let resp = sidebar_playlist_item(
                                    ui,
                                    &theme,
                                    &mut app.images,
                                    app.rt.handle(),
                                    &pl.name,
                                    pl.track_count,
                                    art_url.as_deref(),
                                    sel,
                                    sb_compact,
                                );
                                if resp.clicked() {
                                    open_pl = Some(pl.id.clone());
                                }
                                if resp.secondary_clicked() {
                                    if let Some(pos) = resp.interact_pointer_pos() {
                                        open_pl_menu = Some((pos, pl.clone()));
                                    }
                                }
                            }
                            ui.add_space(2.0);
                        }
                    });
                if let Some((pid, new_name)) = commit_rename {
                    app.renaming_playlist_id = None;
                    app.rename_playlist(&pid, &new_name);
                } else if cancel_rename {
                    app.renaming_playlist_id = None;
                }
                if let Some((pos, pl)) = open_pl_menu {
                    app.sidebar_menu = Some((pos, SidebarMenuTarget::Playlist(pl)));
                }
                if let Some(pid) = open_pl {
                    app.navigate(Route::Playlist(pid), ctx);
                }
            }
        });

    // 3. Optional Right Contextual Drawer
    if app.drawer != SideDrawer::None {
        egui::SidePanel::right("right_drawer")
            .exact_width(336.0)
            .resizable(false)
            .frame(
                egui::Frame::NONE
                    .fill(theme.shell)
                    .stroke(Stroke::new(1.0, theme.border_subtle))
                    .inner_margin(Margin::same(16)),
            )
            .show(ctx, |ui| {
                profile_settings::render_side_drawer(app, ui, ctx, &theme);
            });
    }

    // 4. Custom Frameless Top Bar (62px — continuous single-curve ambient glow into Content Area!)
    let glow_origin_y = ctx.screen_rect().top();
    egui::TopBottomPanel::top("top_bar")
        .exact_height(62.0)
        .frame(
            egui::Frame::NONE
                .fill(theme.bg_void)
                .inner_margin(Margin::symmetric(20, 12)),
        )
        .show(ctx, |ui| {
            let tb_rect = ui.max_rect().expand2(Vec2::new(20.0, 12.0));
            paint_ambient_glow_slice(ui.painter(), tb_rect, theme.accent, theme.bg_void, glow_origin_y, 340.0, 0.07);
            ui.horizontal(|ui| {
                if icon_button(ui, &theme, Icon::ChevronLeft, 30.0, false, false, "Geri").clicked() {
                    app.go_back(ctx);
                }
                if icon_button(ui, &theme, Icon::ChevronRight, 30.0, false, false, "İleri").clicked() {
                    app.go_forward(ctx);
                }
                ui.add_space(SM);

                // Pill Search Bar with Live Debounced Search + Clear Button
                let search_id = ui.make_persistent_id("global_search_input");
                let search_focused = ui.memory(|m| m.has_focus(search_id));
                let search_w = (ui.available_width() - 370.0).clamp(180.0, 390.0);
                let mut submit_now = false;
                let mut clear_now = false;

                egui::Frame::NONE
                    .fill(theme.surface)
                    .stroke(Stroke::new(
                        if search_focused { 1.3 } else { 1.0 },
                        if search_focused { theme.accent } else { theme.border_subtle },
                    ))
                    .corner_radius(CornerRadius::same(19))
                    .inner_margin(Margin::symmetric(13, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                            paint_icon(
                                ui.painter(),
                                ic_r.center(),
                                13.5,
                                Icon::Search,
                                if search_focused { theme.accent_hover } else { theme.text_muted },
                            );
                            let has_text = !app.search_query.is_empty();
                            let input_w = (search_w - if has_text { 58.0 } else { 38.0 }).max(80.0);
                            let resp = ui.add_sized(
                                [input_w, 22.0],
                                egui::TextEdit::singleline(&mut app.search_query)
                                    .id(search_id)
                                    .frame(false)
                                    .hint_text(egui::RichText::new(s.search_placeholder).color(theme.text_muted)),
                            );
                            if app.focus_search {
                                resp.request_focus();
                                app.focus_search = false;
                            }
                            if resp.changed() {
                                if app.search_query.trim().is_empty() {
                                    app.search_dirty_at = None;
                                    app.search_results = None;
                                } else {
                                    app.search_dirty_at = Some(Instant::now());
                                }
                            }
                            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                submit_now = true;
                            }
                            if has_text
                                && icon_button(ui, &theme, Icon::Close, 20.0, false, false, "Temizle").clicked()
                            {
                                clear_now = true;
                            }
                        });
                    });

                if clear_now {
                    app.search_query.clear();
                    app.search_dirty_at = None;
                    app.search_results = None;
                } else if submit_now {
                    app.search_dirty_at = None;
                    let q = app.search_query.clone();
                    app.trigger_search(q, ctx);
                }

                // Draggable empty spacer in the middle of the top bar
                let right_controls_est = 345.0;
                let drag_w = (ui.available_width() - right_controls_est).max(12.0);
                let (_drag_rect, drag_resp) =
                    ui.allocate_exact_size(Vec2::new(drag_w, 34.0), Sense::click_and_drag());
                if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
                if drag_resp.double_clicked() {
                    let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_max));
                }

                // Right cluster matching Image 1: Grouped Window Controls | Account Pill | Lang Pill | Friends Icon
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;

                    // Grouped rounded Window Controls pill (— □ ×) matching Image 1
                    egui::Frame::NONE
                        .fill(theme.surface)
                        .stroke(Stroke::new(1.0, theme.border_subtle))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(3, 2))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            if window_control_button(ui, &theme, Icon::Close, true).clicked() {
                                ctx.send_viewport_cmd(ViewportCommand::Close);
                            }
                            if window_control_button(ui, &theme, Icon::Maximize, false).clicked() {
                                let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                                ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_max));
                            }
                            if window_control_button(ui, &theme, Icon::Minimize, false).clicked() {
                                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                            }
                        });

                    // Account Pill (Real circular avatar + SemiBold display_name)
                    if let Some(sess) = app.cloud_session.clone() {
                        let name_font = typography::font_semibold(typography::SIZE_SECONDARY);
                        let name_fit = ellipsize(ui.painter(), &sess.display_name, name_font.clone(), 110.0);
                        let name_w = ui
                            .painter()
                            .layout_no_wrap(name_fit.clone(), name_font.clone(), Color32::WHITE)
                            .size()
                            .x;
                        let pill_w = 24.0 + 8.0 + name_w + 14.0;
                        let (pill_rect, pill_resp) =
                            ui.allocate_exact_size(Vec2::new(pill_w, 32.0), Sense::click());
                        let pill_resp = pill_resp.on_hover_cursor(CursorIcon::PointingHand);
                        let bg = if pill_resp.hovered() || app.route == Route::Profile {
                            theme.surface_elevated
                        } else {
                            theme.surface
                        };
                        let bd = if app.route == Route::Profile {
                            theme.accent_soft_border
                        } else {
                            theme.border_subtle
                        };
                        ui.painter().rect(
                            pill_rect,
                            CornerRadius::same(16),
                            bg,
                            Stroke::new(1.0, bd),
                            StrokeKind::Inside,
                        );
                        let av_rect = Rect::from_min_size(
                            Pos2::new(pill_rect.left() + 4.0, pill_rect.center().y - 12.0),
                            Vec2::splat(24.0),
                        );
                        app.images.paint_avatar(
                            ui,
                            av_rect,
                            sess.avatar_url.as_deref(),
                            &sess.display_name,
                            &sess.avatar_color,
                            app.rt.handle(),
                        );
                        ui.painter().text(
                            Pos2::new(av_rect.right() + 7.0, pill_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            name_fit,
                            name_font,
                            theme.text_primary,
                        );
                        if pill_resp.clicked() {
                            app.navigate(Route::Profile, ctx);
                        }
                    } else if button(ui, &theme, s.sign_in, Some(Icon::User), ButtonVariant::Secondary, HEIGHT_COMPACT).clicked() {
                        app.auth_is_signup = false;
                        app.auth_message = None;
                        app.modal = ModalState::Auth;
                    }

                    // Bordered Language Pill (Icon::Languages + TR/EN) matching Image 1
                    let lang_lbl = if app.lang == Language::Tr { "TR" } else { "EN" };
                    let (lr, lresp) = ui.allocate_exact_size(Vec2::new(56.0, 32.0), Sense::click());
                    let lresp = lresp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Dil");
                    ui.painter().rect(
                        lr,
                        CornerRadius::same(16),
                        if lresp.hovered() { theme.surface_elevated } else { theme.surface },
                        Stroke::new(1.0, theme.border_subtle),
                        StrokeKind::Inside,
                    );
                    paint_icon(ui.painter(), Pos2::new(lr.left() + 17.0, lr.center().y), 13.0, Icon::Languages, theme.text_secondary);
                    ui.painter().text(
                        Pos2::new(lr.left() + 30.0, lr.center().y),
                        egui::Align2::LEFT_CENTER,
                        lang_lbl,
                        typography::font_semibold(12.0),
                        theme.text_primary,
                    );
                    if lresp.clicked() {
                        app.lang = if app.lang == Language::Tr { Language::En } else { Language::Tr };
                    }

                    // Friend Activity Toggle Button (Users icon) matching Image 1
                    if icon_button(
                        ui,
                        &theme,
                        Icon::Users,
                        32.0,
                        app.drawer == SideDrawer::Friends,
                        false,
                        "Arkadaş Aktivitesi",
                    )
                    .clicked()
                    {
                        if app.drawer == SideDrawer::Friends {
                            app.drawer = SideDrawer::None;
                        } else {
                            app.drawer = SideDrawer::Friends;
                            app.fetch_friends(ctx);
                        }
                    }
                });
            });
        });

    // 5. Main Scrollable Page Content continuing the exact same ambient glow curve (zero seam!)
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(theme.bg_void))
        .show(ctx, |ui| {
            let panel_rect = ui.max_rect();
            paint_ambient_glow_slice(ui.painter(), panel_rect, theme.accent, theme.bg_void, glow_origin_y, 340.0, 0.07);

            // Smooth 160ms page transition subtle glide on navigation
            let elapsed = app.route_changed_at.elapsed().as_secs_f32();
            let trans_t = (elapsed / 0.16).clamp(0.0, 1.0);
            if trans_t < 1.0 {
                ctx.request_repaint();
            }
            let slide_y = ((1.0 - trans_t) * (1.0 - trans_t) * 6.0).round() as i8;

            egui::ScrollArea::vertical()
                .id_salt("main_page_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::Frame::NONE
                        .inner_margin(Margin {
                            left: 28,
                            right: 28,
                            top: 22 + slide_y,
                            bottom: 22,
                        })
                        .show(ui, |ui| match app.route.clone() {
                            Route::Home => home_search::render_home(app, ui, ctx, &theme),
                            Route::Search => home_search::render_search(app, ui, ctx, &theme),
                            Route::Discover => home_search::render_discover(app, ui, ctx, &theme),
                            Route::Library => library_detail::render_library(app, ui, ctx, &theme),
                            Route::Liked => library_detail::render_liked(app, ui, ctx, &theme),
                            Route::Recent => library_detail::render_recent(app, ui, ctx, &theme),
                            Route::Local => library_detail::render_local(app, ui, ctx, &theme),
                            Route::Album(_) => library_detail::render_album_detail(app, ui, ctx, &theme),
                            Route::Artist(_) => library_detail::render_artist_detail(app, ui, ctx, &theme),
                            Route::Genre(_) => library_detail::render_genre_detail(app, ui, ctx, &theme),
                            Route::Playlist(_) => library_detail::render_playlist_detail(app, ui, ctx, &theme),
                            Route::Profile => profile_settings::render_profile(app, ui, ctx, &theme),
                            Route::Settings => profile_settings::render_settings(app, ui, ctx, &theme),
                        });
                });
        });

    // 6. Refined Subtle Outer Window Rim & Top Accent Sheen (clean glass-edge highlight)
    let screen = ctx.screen_rect();
    let wp = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("win_border")));
    // Clean 1px soft-white glass rim around entire window
    wp.rect_stroke(
        screen,
        CornerRadius::ZERO,
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 26)),
        StrokeKind::Inside,
    );
    // Ultra-subtle inner top accent sheen fading symmetrically to edges (clean, never garish)
    let sheen_l = screen.left() + screen.width() * 0.12;
    let sheen_r = screen.right() - screen.width() * 0.12;
    let sheen_mid = (sheen_l + sheen_r) * 0.5;
    let mut sheen = egui::Mesh::default();
    let c_edge = Color32::from_rgba_unmultiplied(theme.accent_hover.r(), theme.accent_hover.g(), theme.accent_hover.b(), 0);
    let c_mid = Color32::from_rgba_unmultiplied(theme.accent_hover.r(), theme.accent_hover.g(), theme.accent_hover.b(), 115);
    let y0 = screen.top();
    let y1 = screen.top() + 1.5;
    for (x0, x1, cl, cr) in [(sheen_l, sheen_mid, c_edge, c_mid), (sheen_mid, sheen_r, c_mid, c_edge)] {
        let base = sheen.vertices.len() as u32;
        sheen.colored_vertex(Pos2::new(x0, y0), cl);
        sheen.colored_vertex(Pos2::new(x1, y0), cr);
        sheen.colored_vertex(Pos2::new(x1, y1), cr);
        sheen.colored_vertex(Pos2::new(x0, y1), cl);
        sheen.add_triangle(base, base + 1, base + 2);
        sheen.add_triangle(base, base + 2, base + 3);
    }
    wp.add(egui::Shape::mesh(sheen));

    // 7. Context Menus, Modals & Toasts
    profile_settings::render_context_menu(app, ctx, &theme);
    profile_settings::render_sidebar_menu(app, ctx, &theme);
    profile_settings::render_modals(app, ctx, &theme);
    profile_settings::render_toasts(app, ctx, &theme);
}

/// Enables smooth 8-direction native OS resize dragging on the 6px border of the frameless window.
fn handle_window_edge_resize(ctx: &egui::Context) {
    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    if maximized {
        return;
    }
    let screen = ctx.screen_rect();
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let margin = 6.0;
    let left = pos.x <= screen.left() + margin;
    let right = pos.x >= screen.right() - margin;
    let top = pos.y <= screen.top() + margin;
    let bottom = pos.y >= screen.bottom() - margin;

    let dir = match (left, right, top, bottom) {
        (true, _, true, _) => Some((ResizeDirection::NorthWest, CursorIcon::ResizeNwSe)),
        (_, true, true, _) => Some((ResizeDirection::NorthEast, CursorIcon::ResizeNeSw)),
        (true, _, _, true) => Some((ResizeDirection::SouthWest, CursorIcon::ResizeNeSw)),
        (_, true, _, true) => Some((ResizeDirection::SouthEast, CursorIcon::ResizeNwSe)),
        (true, _, _, _) => Some((ResizeDirection::West, CursorIcon::ResizeHorizontal)),
        (_, true, _, _) => Some((ResizeDirection::East, CursorIcon::ResizeHorizontal)),
        (_, _, true, _) => Some((ResizeDirection::North, CursorIcon::ResizeVertical)),
        (_, _, _, true) => Some((ResizeDirection::South, CursorIcon::ResizeVertical)),
        _ => None,
    };

    if let Some((resize_dir, cursor)) = dir {
        ctx.set_cursor_icon(cursor);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(resize_dir));
        }
    }
}

fn render_player_bar(app: &mut AetherApp, ui: &mut egui::Ui, ctx: &egui::Context, theme: &Theme) {
    let s = i18n::strings(app.lang);
    let full = ui.max_rect();
    let total_w = full.width();
    let snap = app.audio.snapshot();
    let cur_track = app.current_track().cloned();

    let side_w = (total_w * 0.27).clamp(220.0, 320.0);
    let gap = 16.0;
    let left_rect = Rect::from_min_max(full.min, Pos2::new(full.left() + side_w, full.bottom()));
    let right_rect = Rect::from_min_max(Pos2::new(full.right() - side_w, full.top()), full.max);
    let center_rect = Rect::from_min_max(
        Pos2::new(left_rect.right() + gap, full.top()),
        Pos2::new((right_rect.left() - gap).max(left_rect.right() + gap + 220.0), full.bottom()),
    );

    // 1. LEFT: Artwork (click -> Canvas) + Title/Artist + Animated EQ + Heart + Radio
    ui.scope_builder(egui::UiBuilder::new().max_rect(left_rect), |ui| {
        let cy = left_rect.center().y;
        if app.radio_ad_playing {
            let art_rect = Rect::from_min_size(Pos2::new(left_rect.left(), cy - 26.0), Vec2::splat(52.0));
            ui.painter().rect(
                art_rect,
                CornerRadius::same(RADIUS_MD),
                theme.accent_soft_bg,
                Stroke::new(1.0, theme.accent_soft_border),
                StrokeKind::Inside,
            );
            paint_icon(ui.painter(), art_rect.center(), 22.0, Icon::Radio, theme.accent_hover);
            let text_left = art_rect.right() + 12.0;
            ui.painter().text(
                Pos2::new(text_left, cy - 9.0),
                egui::Align2::LEFT_CENTER,
                "Aether FM  ·  Özel Anons",
                typography::font_semibold(typography::SIZE_BODY),
                theme.accent_hover,
            );
            ui.painter().text(
                Pos2::new(text_left, cy + 9.0),
                egui::Align2::LEFT_CENTER,
                "Berke abinizden küçük bir hediye",
                typography::font_regular(typography::SIZE_CAPTION + 0.5),
                theme.text_secondary,
            );
        } else if let Some(ref tr) = cur_track {
            let art_rect = Rect::from_min_size(Pos2::new(left_rect.left(), cy - 26.0), Vec2::splat(52.0));
            app.images.paint_artwork(
                ui,
                art_rect,
                tr.artwork_url.as_deref(),
                RADIUS_MD,
                theme,
                app.rt.handle(),
            );
            let art_resp = ui
                .interact(art_rect, ui.id().with("pb_art_canvas"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("Şimdi Çalıyor / Canvas");
            if art_resp.clicked() {
                app.drawer = if app.drawer == SideDrawer::Canvas {
                    SideDrawer::None
                } else {
                    SideDrawer::Canvas
                };
            }

            let title_font = typography::font_semibold(typography::SIZE_BODY);
            let sub_font = typography::font_regular(typography::SIZE_CAPTION + 0.5);
            let eq_extra = if snap.playing { 24.0 } else { 0.0 };
            let radio_extra = if tr.source == "youtube" { 30.0 } else { 0.0 };
            let max_text_w = (left_rect.width() - 52.0 - 12.0 - eq_extra - 32.0 - radio_extra - 8.0).max(50.0);

            let title_fit = ellipsize(ui.painter(), &tr.title, title_font.clone(), max_text_w);
            let artist_fit = ellipsize(ui.painter(), &tr.artist, sub_font.clone(), max_text_w);
            let actual_tw = ui
                .painter()
                .layout_no_wrap(title_fit.clone(), title_font.clone(), Color32::WHITE)
                .size()
                .x
                .max(
                    ui.painter()
                        .layout_no_wrap(artist_fit.clone(), sub_font.clone(), Color32::WHITE)
                        .size()
                        .x,
                )
                .min(max_text_w);

            let text_left = art_rect.right() + 12.0;
            let text_clip = Rect::from_min_max(
                Pos2::new(text_left, left_rect.top()),
                Pos2::new(text_left + actual_tw + 2.0, left_rect.bottom()),
            );

            // Clickable Title -> Album (if album_id exists), Clickable Artist -> Artist page!
            let title_hit = Rect::from_min_max(
                Pos2::new(text_left, cy - 18.0),
                Pos2::new(text_left + actual_tw + 2.0, cy),
            );
            let artist_hit = Rect::from_min_max(
                Pos2::new(text_left, cy),
                Pos2::new(text_left + actual_tw + 2.0, cy + 18.0),
            );
            let title_resp = ui
                .interact(title_hit, ui.id().with("pb_title_lnk"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let artist_resp = ui
                .interact(artist_hit, ui.id().with("pb_artist_lnk"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);

            let tp = ui.painter().with_clip_rect(text_clip);
            tp.text(
                Pos2::new(text_left, cy - 9.0),
                egui::Align2::LEFT_CENTER,
                title_fit,
                title_font,
                theme.text_primary,
            );
            if title_resp.hovered() {
                tp.line_segment(
                    [Pos2::new(text_left, cy - 2.0), Pos2::new(text_left + actual_tw, cy - 2.0)],
                    Stroke::new(1.0, theme.text_primary),
                );
            }
            let art_col = if artist_resp.hovered() { theme.text_primary } else { theme.text_secondary };
            tp.text(
                Pos2::new(text_left, cy + 9.0),
                egui::Align2::LEFT_CENTER,
                artist_fit,
                sub_font,
                art_col,
            );
            if artist_resp.hovered() {
                tp.line_segment(
                    [Pos2::new(text_left, cy + 16.0), Pos2::new(text_left + actual_tw, cy + 16.0)],
                    Stroke::new(1.0, theme.text_primary),
                );
            }
            if title_resp.clicked() {
                if let Some(ref aid) = tr.album_id {
                    app.navigate(Route::Album(aid.clone()), ctx);
                } else {
                    app.trigger_search(format!("{} {}", tr.artist, tr.title), ctx);
                }
            }
            if artist_resp.clicked() {
                if let Some(ref arid) = tr.artist_id {
                    app.navigate(Route::Artist(arid.clone()), ctx);
                } else {
                    app.trigger_search(tr.artist.clone(), ctx);
                }
            }

            // Animated 4-bar equalizer + Heart + Radio tightly beside track title (exact Image 1!)
            let mut cursor_x = text_left + actual_tw + 12.0;
            if snap.playing {
                let t = ui.input(|i| i.time) as f32;
                for b in 0..4 {
                    let phase = (t * 7.2 + b as f32 * 1.65).sin() * 0.5 + 0.5;
                    let bh = 3.0 + phase * 10.0;
                    let bx = cursor_x + b as f32 * 4.0;
                    let bar = Rect::from_min_max(
                        Pos2::new(bx, cy + 6.0 - bh),
                        Pos2::new(bx + 2.3, cy + 6.0),
                    );
                    ui.painter().rect_filled(bar, CornerRadius::same(1), theme.accent_hover);
                }
                cursor_x += 22.0;
            }

            let heart_rect = Rect::from_center_size(Pos2::new(cursor_x + 14.0, cy), Vec2::splat(28.0));
            let liked = app.liked_ids.contains(&tr.id);
            let h_resp = ui
                .interact(heart_rect, ui.id().with("pb_heart"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("Beğen");
            if h_resp.hovered() {
                ui.painter().rect_filled(heart_rect, CornerRadius::same(RADIUS_MD), theme.surface_hover);
            }
            paint_icon(
                ui.painter(),
                heart_rect.center(),
                15.0,
                if liked { Icon::HeartFilled } else { Icon::Heart },
                if liked { theme.accent_hover } else { theme.text_secondary },
            );
            if h_resp.clicked() {
                app.toggle_like(tr);
            }
            cursor_x += 30.0;

            if tr.source == "youtube" {
                let rad_rect = Rect::from_center_size(Pos2::new(cursor_x + 14.0, cy), Vec2::splat(28.0));
                let r_resp = ui
                    .interact(rad_rect, ui.id().with("pb_radio"), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text("Şarkı Radyosu Başlat");
                if r_resp.hovered() {
                    ui.painter().rect_filled(rad_rect, CornerRadius::same(RADIUS_MD), theme.surface_hover);
                }
                paint_icon(
                    ui.painter(),
                    rad_rect.center(),
                    14.5,
                    Icon::Radio,
                    if r_resp.hovered() { theme.text_primary } else { theme.text_secondary },
                );
                if r_resp.clicked() {
                    app.start_radio(tr, ctx);
                }
            }
        } else {
            ui.painter().text(
                Pos2::new(left_rect.left() + 4.0, cy),
                egui::Align2::LEFT_CENTER,
                s.nothing_playing,
                typography::font_regular(typography::SIZE_SECONDARY),
                theme.text_muted,
            );
        }
    });

    // 2. CENTER: Transport Controls + Sleek Scrubber Bar
    ui.scope_builder(egui::UiBuilder::new().max_rect(center_rect), |ui| {
        let cw = center_rect.width();
        let top_row = Rect::from_min_max(
            center_rect.min,
            Pos2::new(center_rect.right(), center_rect.top() + 40.0),
        );
        let bot_row = Rect::from_min_max(
            Pos2::new(center_rect.left(), center_rect.top() + 42.0),
            center_rect.max,
        );

        ui.scope_builder(egui::UiBuilder::new().max_rect(top_row), |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let btns_w = 30.0 + 32.0 + 38.0 + 32.0 + 30.0 + 4.0 * 10.0;
                let pad = ((cw - btns_w) * 0.5).max(0.0);
                ui.add_space(pad);

                if icon_button(ui, theme, Icon::Shuffle, 30.0, app.shuffle, false, s.shuffle).clicked() {
                    app.shuffle = !app.shuffle;
                }
                if icon_button(ui, theme, Icon::Prev, 32.0, false, false, "Önceki").clicked() {
                    app.skip_prev(ctx);
                }

                if app.loading_audio {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 19.0, theme.accent_soft_bg);
                    ui.put(r.shrink(9.0), egui::Spinner::new().color(theme.accent));
                } else if icon_button(
                    ui,
                    theme,
                    if snap.playing { Icon::Pause } else { Icon::Play },
                    38.0,
                    false,
                    true,
                    "Çal / Duraklat",
                )
                .clicked()
                {
                    app.toggle_play_pause(ctx);
                }

                if icon_button(ui, theme, Icon::Next, 32.0, false, false, "Sonraki").clicked() {
                    app.skip_next(false, ctx);
                }
                let rep_icon = if app.repeat == RepeatMode::One {
                    Icon::RepeatOne
                } else {
                    Icon::Repeat
                };
                if icon_button(ui, theme, rep_icon, 30.0, app.repeat != RepeatMode::Off, false, "Tekrarla").clicked() {
                    app.repeat = match app.repeat {
                        RepeatMode::Off => RepeatMode::All,
                        RepeatMode::All => RepeatMode::One,
                        RepeatMode::One => RepeatMode::Off,
                    };
                }
            });
        });

        let dur = if snap.duration_secs > 0.0 {
            snap.duration_secs
        } else {
            cur_track.as_ref().map(|t| t.duration).unwrap_or(0.0)
        };
        let display_pos = if app.has_loaded_audio_this_session {
            snap.position_secs
        } else {
            app.restored_position_secs
        };
        let mut pos_f32 = display_pos as f32;
        let max_f32 = (dur as f32).max(1.0);
        let time_w = 38.0;
        let slider_rect = Rect::from_min_max(
            Pos2::new(bot_row.left() + time_w + 6.0, bot_row.center().y - 9.0),
            Pos2::new((bot_row.right() - time_w - 6.0).max(bot_row.left() + time_w + 46.0), bot_row.center().y + 9.0),
        );
        ui.painter().text(
            Pos2::new(bot_row.left() + time_w, bot_row.center().y),
            egui::Align2::RIGHT_CENTER,
            format_time(display_pos),
            typography::font_regular(typography::SIZE_CAPTION),
            theme.text_muted,
        );
        ui.painter().text(
            Pos2::new(bot_row.right() - time_w, bot_row.center().y),
            egui::Align2::LEFT_CENTER,
            format_time(dur),
            typography::font_regular(typography::SIZE_CAPTION),
            theme.text_muted,
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(slider_rect), |ui| {
            let seek_resp = custom_slider(ui, theme, "seek_bar", &mut pos_f32, 0.0..=max_f32, slider_rect.width());
            if seek_resp.changed() && dur > 0.0 {
                if app.has_loaded_audio_this_session {
                    app.audio.seek(pos_f32 as f64);
                } else {
                    app.restored_position_secs = pos_f32 as f64;
                }
            }
            if (seek_resp.drag_stopped() || seek_resp.clicked()) && dur > 0.0 {
                app.push_connect_presence();
            }
        });
    });

    // 3. RIGHT: Full 7-Icon Control Strip + Sleek Volume Slider (exact Image 1!)
    ui.scope_builder(egui::UiBuilder::new().max_rect(right_rect), |ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let mut vol = if app.audio.is_muted() { 0.0 } else { app.audio.volume() };
            let vol_w = (right_rect.width() - 218.0).clamp(58.0, 96.0);
            if custom_slider(ui, theme, "vol_bar", &mut vol, 0.0..=1.0, vol_w).changed() {
                if app.audio.is_muted() && vol > 0.0 {
                    app.audio.set_muted(false);
                }
                app.audio.set_volume(vol);
            }
            if icon_button(
                ui,
                theme,
                if app.audio.is_muted() || vol <= 0.001 { Icon::Mute } else { Icon::Volume },
                27.0,
                false,
                false,
                "Ses",
            )
            .clicked()
            {
                let next = !app.audio.is_muted();
                app.audio.set_muted(next);
            }

            if icon_button(ui, theme, Icon::Speaker, 27.0, app.drawer == SideDrawer::Outputs, false, s.audio_outputs).clicked() {
                if app.drawer == SideDrawer::Outputs {
                    app.drawer = SideDrawer::None;
                } else {
                    app.audio_outputs = list_audio_outputs().unwrap_or_default();
                    app.drawer = SideDrawer::Outputs;
                }
            }
            if icon_button(ui, theme, Icon::Playlist, 27.0, app.drawer == SideDrawer::Queue, false, s.queue).clicked() {
                app.drawer = if app.drawer == SideDrawer::Queue { SideDrawer::None } else { SideDrawer::Queue };
            }
            if icon_button(ui, theme, Icon::Lyrics, 27.0, app.drawer == SideDrawer::Lyrics, false, s.lyrics).clicked() {
                if app.drawer == SideDrawer::Lyrics {
                    app.drawer = SideDrawer::None;
                } else {
                    app.drawer = SideDrawer::Lyrics;
                    if let Some(tr) = cur_track.as_ref() {
                        app.fetch_lyrics_for(tr, ctx);
                    }
                }
            }
            if icon_button(ui, theme, Icon::Canvas, 27.0, app.drawer == SideDrawer::Canvas, false, "Şimdi Çalıyor / Canvas").clicked() {
                app.drawer = if app.drawer == SideDrawer::Canvas { SideDrawer::None } else { SideDrawer::Canvas };
            }
            if icon_button(ui, theme, Icon::Equalizer, 27.0, app.drawer == SideDrawer::Equalizer || app.eq.enabled, false, s.equalizer).clicked() {
                app.drawer = if app.drawer == SideDrawer::Equalizer { SideDrawer::None } else { SideDrawer::Equalizer };
            }
            if app.queue.len() > 1 {
                if icon_button(
                    ui,
                    theme,
                    Icon::Blend,
                    27.0,
                    snap.is_mixing,
                    false,
                    if snap.is_mixing { "Karıştırılıyor..." } else { "Sonraki Şarkıya Mix (Crossfade)" },
                )
                .clicked()
                {
                    app.mix_to_next(ctx);
                }
            }
            if snap.is_mixing {
                let pulse = ((ui.input(|i| i.time) as f32 * 4.5).sin() * 0.5 + 0.5) * 0.35 + 0.65;
                let (pr, _) = ui.allocate_exact_size(Vec2::new(42.0, 20.0), Sense::hover());
                let bg = Color32::from_rgba_unmultiplied(
                    theme.accent.r(),
                    theme.accent.g(),
                    theme.accent.b(),
                    (36.0 * pulse) as u8,
                );
                let bd = Color32::from_rgba_unmultiplied(
                    theme.accent.r(),
                    theme.accent.g(),
                    theme.accent.b(),
                    (110.0 * pulse) as u8,
                );
                ui.painter().rect(
                    pr,
                    CornerRadius::same(10),
                    bg,
                    Stroke::new(1.0, bd),
                    StrokeKind::Inside,
                );
                ui.painter().text(
                    pr.center(),
                    egui::Align2::CENTER_CENTER,
                    "Mix",
                    typography::font_semibold(10.5),
                    theme.accent_hover,
                );
            }
        });
    });
}
