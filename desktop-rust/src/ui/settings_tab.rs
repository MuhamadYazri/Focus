use std::time::Duration;

use gpui::{
    div, img, prelude::FluentBuilder as _, px, App, AppContext as _, Entity, ImageSource,
    InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement,
    Styled, Window,
};
use gpui_base::{h_flex, input::InputState, spring, v_flex, Input, Spring};

use crate::data::cloud_sync::CloudSyncStatus;
use crate::ui::components::{
    apple_switch, disabled_pill_button, mix_rgb, pill_button, ButtonSize, ButtonVariant,
};
use crate::ui::model::FocusModel;
use crate::ui::state::{
    daily_goal_matches, format_hours_compact, ActiveModal, ConfirmAction, ToastKind,
    DAILY_GOAL_PRESETS, DURATION_PRESETS, LONG_BREAK_INTERVAL_PRESETS, LONG_BREAK_PRESETS,
    SHORT_BREAK_PRESETS, SOUNDSCAPE_OPTIONS,
};
use crate::ui::theme::{with_alpha, FocusPalette};

pub struct SettingsInputs {
    pub cloud_url: Entity<InputState>,
    pub cloud_token: Entity<InputState>,
}

impl SettingsInputs {
    pub fn new(
        initial_url: Option<&str>,
        initial_token: Option<&str>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let url_str = initial_url.unwrap_or("").to_string();
        let tok_str = initial_token.unwrap_or("").to_string();
        Self {
            cloud_url: cx.new(|cx| {
                let mut st = InputState::new(window, cx).placeholder("https://focus.example.com");
                if !url_str.is_empty() {
                    st = st.default_value(url_str);
                }
                st
            }),
            cloud_token: cx.new(|cx| {
                let mut st = InputState::new(window, cx)
                    .placeholder("Bearer API token")
                    .masked(true);
                if !tok_str.is_empty() {
                    st = st.default_value(tok_str);
                }
                st
            }),
        }
    }
}

pub fn render_settings_tab(
    model: Entity<FocusModel>,
    inputs: &SettingsInputs,
    palette: FocusPalette,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let ws_size = model.read(cx).last_workspace_size;
    let viewport = if ws_size.width >= px(200.) {
        ws_size
    } else {
        window.viewport_size()
    };
    let vw: f32 = viewport.width.into();
    let vh: f32 = viewport.height.into();
    let stack_vertical = vw < 860.0;
    let compact_h = vh < 560.0;
    let _gap = if vh < 620.0 { 12.0_f32 } else { 16.0_f32 };
    let card_pad = if vh < 620.0 { 16.0_f32 } else { 20.0_f32 };

    let (
        settings,
        sync_state,
        qr_img,
        cloud_qr_img,
        cloud_status,
        cloud_show_qr,
        cloud_lan_expanded,
        cloud_show_token,
        pairing_token,
        lan_ip,
        pending_count,
        is_listening,
        sse_connected,
        last_error,
        custom_work,
        custom_short,
        custom_long,
        custom_interval,
        custom_goal,
    ) = model.update(cx, |m, _| {
        let qr = m.get_or_build_qr();
        let cloud_qr = m.get_or_build_cloud_qr();
        let c_status = m.cloud_sync.status_snapshot();
        let pending = m
            .sync_server_state
            .pending_review_snapshot()
            .map(|s| s.diffs.len())
            .unwrap_or(0);
        let listening = m.sync_server_state.is_listening();
        let sse = m.sync_server_state.has_connected_sse_client();
        let err = m.sync_server_state.last_error();
        (
            m.cached_settings.clone(),
            m.cached_sync_state.clone(),
            qr,
            cloud_qr,
            c_status,
            m.cloud_show_qr,
            m.cloud_lan_expanded,
            m.cloud_show_token,
            m.sync_server_state.pairing_token.clone(),
            crate::data::sync_server::SyncServerState::get_lan_ip(),
            pending,
            listening,
            sse,
            err,
            m.custom_work_open,
            m.custom_short_break_open,
            m.custom_long_break_open,
            m.custom_long_break_interval_open,
            m.custom_daily_goal_open,
        )
    });

    // =========================================================================
    // Card 1 (Top-Left): Timer durations (SP2 5x5 matrix + SP6 dividers)
    // =========================================================================
    let is_goal_custom = custom_goal
        || !DAILY_GOAL_PRESETS
            .iter()
            .any(|p| daily_goal_matches(*p, settings.daily_goal_hours));
    let any_custom_open = custom_work
        || custom_short
        || custom_long
        || custom_interval
        || is_goal_custom
        || !DURATION_PRESETS.contains(&settings.work_duration)
        || !SHORT_BREAK_PRESETS.contains(&settings.short_break_duration)
        || !LONG_BREAK_PRESETS.contains(&settings.long_break_duration)
        || !LONG_BREAK_INTERVAL_PRESETS.contains(&settings.long_break_interval);
    let fill_bento =
        !stack_vertical && !any_custom_open && !cloud_show_qr && !cloud_lan_expanded && vh >= 740.0;

    let mut goal_pills = h_flex().gap(px(5.)).flex_wrap();
    for &p in &DAILY_GOAL_PRESETS {
        let active = !custom_goal && daily_goal_matches(p, settings.daily_goal_hours);
        let m_g = model.clone();
        goal_pills = goal_pills.child(
            pill_button(
                SharedString::from(format!("set-goal-{}", p as i32)),
                SharedString::from(format!("{}h", p as i32)),
                if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                },
                ButtonSize::Sm,
                palette,
                move |_, _, cx| {
                    m_g.update(cx, |m, cx| {
                        m.close_all_custom_steppers();
                        m.apply_settings_change(false, true, move |s| s.daily_goal_hours = p, cx);
                    });
                },
            )
            .w(px(46.))
            .px(px(0.)),
        );
    }
    let m_gc = model.clone();
    goal_pills = goal_pills.child(
        pill_button(
            "set-goal-custom",
            "Custom",
            if is_goal_custom {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            },
            ButtonSize::Sm,
            palette,
            move |_, _, cx| {
                m_gc.update(cx, |m, cx| {
                    let next_open = !m.custom_daily_goal_open;
                    m.close_all_custom_steppers();
                    m.custom_daily_goal_open = next_open;
                    cx.notify();
                });
            },
        )
        .w(px(64.))
        .px(px(0.)),
    );

    let goal_mins_total = (settings.daily_goal_hours * 60.0).round() as i32;
    let goal_at_min = settings.daily_goal_hours <= 0.51;
    let goal_at_max = settings.daily_goal_hours >= 15.99;
    let goal_cust_target = if is_goal_custom { 1.0_f32 } else { 0.0_f32 };
    let goal_cust_t = spring(
        "set-goal-custom-open",
        goal_cust_target,
        Spring::new(Duration::from_millis(200)).with_damping(0.88),
        window,
        cx,
    )
    .clamp(0.0, 1.0);
    if (goal_cust_t - goal_cust_target).abs() > 0.005 {
        window.request_animation_frame();
    }
    let daily_goal_row = v_flex()
        .w_full()
        .py(px(if compact_h { 3. } else { 5. }))
        .gap(px(6.))
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(palette.fg_primary)
                        .child("Daily goal"),
                )
                .child(goal_pills),
        )
        .when(goal_cust_t > 0.01, |col| {
            let m_dec = model.clone();
            let m_inc = model.clone();
            col.child(
                div()
                    .w_full()
                    .h(px(40.0 * goal_cust_t))
                    .when(goal_cust_t < 0.999, |d| d.opacity(goal_cust_t))
                    .overflow_hidden()
                    .child(
                        h_flex()
                            .w_full()
                            .pt(px(6.))
                            .border_t_1()
                            .border_color(palette.border)
                            .justify_end()
                            .gap(px(8.))
                            .items_center()
                            .child(if goal_at_min {
                                disabled_pill_button(
                                    "set-goal-dec-dis",
                                    "−",
                                    ButtonSize::Sm,
                                    palette,
                                )
                                .into_any_element()
                            } else {
                                pill_button(
                                    "set-goal-dec",
                                    "−",
                                    ButtonVariant::Secondary,
                                    ButtonSize::Sm,
                                    palette,
                                    move |_, _, cx| {
                                        m_dec.update(cx, |m, cx| {
                                            m.apply_settings_change(
                                                false,
                                                true,
                                                |s| {
                                                    s.daily_goal_hours =
                                                        (s.daily_goal_hours - 0.5).max(0.5)
                                                },
                                                cx,
                                            );
                                        });
                                    },
                                )
                                .into_any_element()
                            })
                            .child(
                                div()
                                    .min_w(px(48.))
                                    .flex()
                                    .justify_center()
                                    .text_size(px(13.))
                                    .text_color(palette.fg_primary)
                                    .child(format_hours_compact(goal_mins_total)),
                            )
                            .child(if goal_at_max {
                                disabled_pill_button(
                                    "set-goal-inc-dis",
                                    "+",
                                    ButtonSize::Sm,
                                    palette,
                                )
                                .into_any_element()
                            } else {
                                pill_button(
                                    "set-goal-inc",
                                    "+",
                                    ButtonVariant::Secondary,
                                    ButtonSize::Sm,
                                    palette,
                                    move |_, _, cx| {
                                        m_inc.update(cx, |m, cx| {
                                            m.apply_settings_change(
                                                false,
                                                true,
                                                |s| {
                                                    s.daily_goal_hours =
                                                        (s.daily_goal_hours + 0.5).min(16.0)
                                                },
                                                cx,
                                            );
                                        });
                                    },
                                )
                                .into_any_element()
                            }),
                    ),
            )
        });

    let timer_card = v_flex()
        .when(!stack_vertical, |c| c.flex_grow(0.56).flex_basis(px(0.)))
        .when(stack_vertical, |c| c.w_full())
        .min_w(px(0.))
        .p(px(card_pad))
        .rounded(px(14.))
        .bg(palette.bg_card)
        .border_1()
        .border_color(palette.border)
        .gap(px(if compact_h { 10. } else { 14. }))
        .child(
            div()
                .text_size(px(15.))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(palette.fg_primary)
                .child("Timer durations"),
        )
        .child(
            v_flex()
                .w_full()
                .flex_1()
                .when(fill_bento, |b| b.justify_between())
                .child(render_int_preset_row(
                    "set-work",
                    "Focus duration",
                    settings.work_duration,
                    &DURATION_PRESETS,
                    "m",
                    custom_work,
                    true,
                    compact_h,
                    palette,
                    model.clone(),
                    |m, open| m.custom_work_open = open,
                    |s, v| s.work_duration = v,
                    1,
                    180,
                    5,
                    window,
                    cx,
                ))
                .child(render_int_preset_row(
                    "set-short",
                    "Short break",
                    settings.short_break_duration,
                    &SHORT_BREAK_PRESETS,
                    "m",
                    custom_short,
                    true,
                    compact_h,
                    palette,
                    model.clone(),
                    |m, open| m.custom_short_break_open = open,
                    |s, v| s.short_break_duration = v,
                    1,
                    60,
                    1,
                    window,
                    cx,
                ))
                .child(render_int_preset_row(
                    "set-long",
                    "Long break",
                    settings.long_break_duration,
                    &LONG_BREAK_PRESETS,
                    "m",
                    custom_long,
                    true,
                    compact_h,
                    palette,
                    model.clone(),
                    |m, open| m.custom_long_break_open = open,
                    |s, v| s.long_break_duration = v,
                    1,
                    90,
                    5,
                    window,
                    cx,
                ))
                .child(render_int_preset_row(
                    "set-interval",
                    "Long break after",
                    settings.long_break_interval,
                    &LONG_BREAK_INTERVAL_PRESETS,
                    "x",
                    custom_interval,
                    true,
                    compact_h,
                    palette,
                    model.clone(),
                    |m, open| m.custom_long_break_interval_open = open,
                    |s, v| s.long_break_interval = v,
                    1,
                    12,
                    1,
                    window,
                    cx,
                ))
                .child(daily_goal_row),
        );

    // =========================================================================
    // Card 3 (Top-Right): Device sync (Cloud Server Sync + Optional LAN P2P)
    // =========================================================================
    let m_resync = model.clone();
    let m_review = model.clone();
    let m_unpair = model.clone();
    let m_cloud_toggle = model.clone();
    let m_cloud_save = model.clone();
    let m_cloud_now = model.clone();
    let m_cloud_qr = model.clone();
    let m_cloud_tok_vis = model.clone();
    let m_lan_toggle = model.clone();

    let url_input_ent = inputs.cloud_url.clone();
    let tok_input_ent = inputs.cloud_token.clone();
    let url_input_sw = inputs.cloud_url.clone();
    let tok_input_sw = inputs.cloud_token.clone();
    let tok_input_vis = inputs.cloud_token.clone();

    let paired_name = sync_state.paired_device_name.clone();
    let cloud_enabled = sync_state.cloud_sync_enabled;
    let cloud_has_cfg = sync_state
        .cloud_server_url
        .as_deref()
        .is_some_and(|u| !u.trim().is_empty())
        && sync_state
            .cloud_api_token
            .as_deref()
            .is_some_and(|t| !t.trim().is_empty());

    let (status_text, status_color) = if cloud_enabled {
        match cloud_status {
            CloudSyncStatus::Synced => ("Synced · Cloud", palette.emerald),
            CloudSyncStatus::Syncing => ("Syncing…", palette.fg_secondary),
            CloudSyncStatus::OfflineQueued => ("Offline · Queued", palette.fg_secondary),
            CloudSyncStatus::AuthError => ("Auth error (401)", palette.destructive),
            CloudSyncStatus::Disabled => ("Not configured", palette.fg_muted),
        }
    } else if !is_listening || last_error.is_some() {
        ("Sync port 54321 unavailable", palette.destructive)
    } else if paired_name.is_some() {
        if sse_connected {
            ("Connected · Live on LAN", palette.emerald)
        } else {
            ("Paired · Standby on LAN", palette.fg_secondary)
        }
    } else {
        ("Not configured", palette.fg_muted)
    };

    let cloud_last_sync_label = sync_state
        .cloud_last_sync_time
        .filter(|&t| t > 0)
        .and_then(|t| {
            chrono::DateTime::from_timestamp_millis(t).map(|dt| {
                format!(
                    "Cloud synced {}",
                    dt.with_timezone(&chrono::Local).format("%b %d, %H:%M")
                )
            })
        });

    let last_sync_label = sync_state.last_sync_time.filter(|&t| t > 0).and_then(|t| {
        chrono::DateTime::from_timestamp_millis(t).map(|dt| {
            format!(
                "Last LAN sync {}",
                dt.with_timezone(&chrono::Local).format("%b %d, %H:%M")
            )
        })
    });

    let sync_card =
        v_flex()
            .when(!stack_vertical, |c| c.flex_grow(0.44).flex_basis(px(0.)))
            .when(stack_vertical, |c| c.w_full())
            .min_w(px(0.))
            .p(px(card_pad))
            .rounded(px(14.))
            .bg(palette.bg_card)
            .border_1()
            .border_color(palette.border)
            .gap(px(if compact_h { 8. } else { 10. }))
            .child(
                h_flex()
                    .w_full()
                    .items_baseline()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(palette.fg_primary)
                            .child("Device sync"),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(11.5))
                            .text_color(status_color)
                            .child(status_text),
                    ),
            )
            // Primary: Cloud Server Sync
            .child(
                v_flex()
                    .w_full()
                    .gap(px(7.))
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                v_flex()
                                    .gap(px(1.))
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(palette.fg_primary)
                                            .child("Cloud server sync"),
                                    )
                                    .when_some(cloud_last_sync_label, |col, ts| {
                                        col.child(
                                            div()
                                                .text_size(px(10.5))
                                                .text_color(palette.fg_muted)
                                                .child(ts),
                                        )
                                    }),
                            )
                            .child(apple_switch(
                                "cloud-sync-enable-sw",
                                cloud_enabled,
                                palette,
                                window,
                                cx,
                                move |_, _, _, cx| {
                                    let typed_u = url_input_sw.read(cx).value().trim().to_string();
                                    let typed_t = tok_input_sw.read(cx).value().trim().to_string();
                                    m_cloud_toggle.update(cx, |m, cx| {
                                        let next = !m.cached_sync_state.cloud_sync_enabled;
                                        if next {
                                            let saved_ok = m
                                                .cached_sync_state
                                                .cloud_server_url
                                                .as_deref()
                                                .is_some_and(|u| !u.trim().is_empty())
                                                && m.cached_sync_state
                                                    .cloud_api_token
                                                    .as_deref()
                                                    .is_some_and(|t| !t.trim().is_empty());
                                            if !saved_ok && (typed_u.is_empty() || typed_t.is_empty()) {
                                                m.show_toast(
                                                    "Enter Server URL and API token first.",
                                                    ToastKind::Warning,
                                                    None,
                                                );
                                                cx.notify();
                                                return;
                                            }
                                            if !saved_ok {
                                                m.save_cloud_config(typed_u, typed_t, true, cx);
                                                return;
                                            }
                                        }
                                        m.toggle_cloud_sync(next, cx);
                                    });
                                },
                            )),
                    )
                    .child(
                        v_flex()
                            .w_full()
                            .min_w(px(0.))
                            .gap(px(3.))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(palette.fg_muted)
                                    .child("Server URL"),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .min_w(px(0.))
                                    .overflow_hidden()
                                    .h(px(30.))
                                    .px(px(8.))
                                    .rounded(px(7.))
                                    .bg(palette.bg_background)
                                    .border_1()
                                    .border_color(palette.border)
                                    .flex()
                                    .items_center()
                                    .text_size(px(12.))
                                    .text_color(palette.fg_primary)
                                    .child(Input::new(&inputs.cloud_url)),
                            ),
                    )
                    .child(
                        v_flex()
                            .w_full()
                            .min_w(px(0.))
                            .gap(px(3.))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(palette.fg_muted)
                                    .child("API token"),
                            )
                            .child(
                                h_flex()
                                    .w_full()
                                    .min_w(px(0.))
                                    .gap(px(6.))
                                    .items_center()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.))
                                            .overflow_hidden()
                                            .h(px(30.))
                                            .px(px(8.))
                                            .rounded(px(7.))
                                            .bg(palette.bg_background)
                                            .border_1()
                                            .border_color(palette.border)
                                            .flex()
                                            .items_center()
                                            .text_size(px(12.))
                                            .text_color(palette.fg_primary)
                                            .child(Input::new(&inputs.cloud_token)),
                                    )
                                    .child(
                                        div()
                                            .id("cloud-tok-vis-btn")
                                            .h(px(30.))
                                            .px(px(10.))
                                            .rounded(px(7.))
                                            .flex_shrink_0()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .bg(palette.bg_background)
                                            .border_1()
                                            .border_color(palette.border)
                                            .cursor_pointer()
                                            .text_size(px(11.5))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(palette.fg_secondary)
                                            .hover(|s| s.bg(palette.bg_muted))
                                            .active(|s| s.opacity(0.78))
                                            .on_click(move |_, window, cx| {
                                                let next_show =
                                                    !m_cloud_tok_vis.read(cx).cloud_show_token;
                                                m_cloud_tok_vis.update(cx, |m, cx| {
                                                    m.cloud_show_token = next_show;
                                                    cx.notify();
                                                });
                                                tok_input_vis.update(cx, |st, cx| {
                                                    st.set_masked(!next_show, window, cx);
                                                });
                                            })
                                            .child(if cloud_show_token { "Hide" } else { "Show" }),
                                    ),
                            ),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .justify_between()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                h_flex()
                                    .gap(px(6.))
                                    .child(pill_button(
                                        "cloud-save-btn",
                                        "Save & Sync",
                                        ButtonVariant::Primary,
                                        ButtonSize::Sm,
                                        palette,
                                        move |_, _, cx| {
                                            let u = url_input_ent.read(cx).value().to_string();
                                            let t = tok_input_ent.read(cx).value().to_string();
                                            m_cloud_save.update(cx, |m, cx| {
                                                m.save_cloud_config(u, t, true, cx);
                                            });
                                        },
                                    ))
                                    .when(cloud_enabled && cloud_has_cfg, |row| {
                                        row.child(pill_button(
                                            "cloud-sync-now-btn",
                                            "Sync Now",
                                            ButtonVariant::Secondary,
                                            ButtonSize::Sm,
                                            palette,
                                            move |_, _, cx| {
                                                m_cloud_now.update(cx, |m, cx| {
                                                    m.sync_cloud_now(cx);
                                                });
                                            },
                                        ))
                                    }),
                            )
                            .when(cloud_qr_img.is_some(), |row| {
                                row.child(pill_button(
                                    "cloud-qr-toggle-btn",
                                    if cloud_show_qr { "Hide QR" } else { "Phone QR" },
                                    ButtonVariant::Secondary,
                                    ButtonSize::Sm,
                                    palette,
                                    move |_, _, cx| {
                                        m_cloud_qr.update(cx, |m, cx| {
                                            m.cloud_show_qr = !m.cloud_show_qr;
                                            cx.notify();
                                        });
                                    },
                                ))
                            }),
                    )
                    .when(cloud_show_qr, |col| {
                        col.when_some(cloud_qr_img, |inner, img_arc| {
                            let qr_px = (i32::from(img_arc.size(0).width) as f32).min(112.0);
                            inner.child(
                                h_flex()
                                    .w_full()
                                    .pt(px(2.))
                                    .gap(px(12.))
                                    .items_center()
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .w(px(qr_px))
                                            .h(px(qr_px))
                                            .rounded(px(8.))
                                            .border_1()
                                            .border_color(palette.border)
                                            .overflow_hidden()
                                            .bg(gpui::rgb(0xffffff))
                                            .child(
                                                img(ImageSource::Render(img_arc)).w_full().h_full(),
                                            ),
                                    )
                                    .child(
                                        v_flex()
                                            .flex_1()
                                            .min_w(px(0.))
                                            .gap(px(2.))
                                            .child(
                                                div()
                                                    .text_size(px(12.))
                                                    .font_weight(gpui::FontWeight::MEDIUM)
                                                    .text_color(palette.fg_primary)
                                                    .child("Scan on Focus Android"),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.))
                                                    .text_color(palette.fg_muted)
                                                    .child("Settings → Cloud Sync → Scan Cloud QR"),
                                            ),
                                    ),
                            )
                        })
                    }),
            )
            // Secondary: Optional LAN P2P (Offline)
            .child(
                v_flex()
                    .w_full()
                    .pt(px(6.))
                    .border_t_1()
                    .border_color(palette.border)
                    .gap(px(8.))
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(palette.fg_secondary)
                                    .child("LAN P2P (Offline)"),
                            )
                            .child(pill_button(
                                "lan-p2p-toggle-btn",
                                if cloud_lan_expanded { "Hide" } else { "Show" },
                                ButtonVariant::Ghost,
                                ButtonSize::Sm,
                                palette,
                                move |_, _, cx| {
                                    m_lan_toggle.update(cx, |m, cx| {
                                        m.cloud_lan_expanded = !m.cloud_lan_expanded;
                                        cx.notify();
                                    });
                                },
                            )),
                    )
                    .when(cloud_lan_expanded, |lan_col| {
                        lan_col
                            .child(
                                h_flex()
                                    .w_full()
                                    .gap(px(12.))
                                    .items_center()
                                    .when_some(qr_img, |row, img_arc| {
                                        let qr_px =
                                            (i32::from(img_arc.size(0).width) as f32).min(96.0);
                                        row.child(
                                            div()
                                                .flex_shrink_0()
                                                .w(px(qr_px))
                                                .h(px(qr_px))
                                                .rounded(px(8.))
                                                .border_1()
                                                .border_color(palette.border)
                                                .overflow_hidden()
                                                .bg(gpui::rgb(0xffffff))
                                                .child(
                                                    img(ImageSource::Render(img_arc))
                                                        .w_full()
                                                        .h_full(),
                                                ),
                                        )
                                    })
                                    .child(
                                        v_flex()
                                            .flex_1()
                                            .min_w(px(0.))
                                            .gap(px(2.))
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(px(12.5))
                                                    .font_weight(gpui::FontWeight::MEDIUM)
                                                    .text_color(palette.fg_primary)
                                                    .child(paired_name.clone().unwrap_or_else(
                                                        || "Pair Focus Android".to_string(),
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(px(11.5))
                                                    .text_color(palette.fg_secondary)
                                                    .child(format!("LAN {}:54321", lan_ip)),
                                            )
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(px(11.))
                                                    .text_color(palette.fg_muted)
                                                    .child(format!("Token: {}", pairing_token)),
                                            )
                                            .when_some(last_sync_label, |col, ts| {
                                                col.child(
                                                    div()
                                                        .truncate()
                                                        .text_size(px(10.5))
                                                        .text_color(palette.fg_muted)
                                                        .child(ts),
                                                )
                                            }),
                                    ),
                            )
                            .when(paired_name.is_some(), |inner| {
                                inner.child(
                                    h_flex()
                                        .w_full()
                                        .justify_end()
                                        .gap(px(6.))
                                        .when(pending_count > 0, |r| {
                                            r.child(pill_button(
                                                "sync-review-btn",
                                                SharedString::from(format!(
                                                    "Review & Apply ({})",
                                                    pending_count
                                                )),
                                                ButtonVariant::Primary,
                                                ButtonSize::Sm,
                                                palette,
                                                move |_, _, cx| {
                                                    m_review.update(cx, |m, cx| {
                                                        m.active_modal =
                                                            Some(ActiveModal::SyncReview);
                                                        cx.notify();
                                                    });
                                                },
                                            ))
                                        })
                                        .child(pill_button(
                                            "sync-resync-btn",
                                            "Resync",
                                            ButtonVariant::Secondary,
                                            ButtonSize::Sm,
                                            palette,
                                            move |_, _, cx| {
                                                m_resync.update(cx, |m, cx| {
                                                    if m.sync_server_state.request_desktop_resync()
                                                    {
                                                        m.show_toast(
                                                            "Resync requested.",
                                                            ToastKind::Info,
                                                            None,
                                                        );
                                                    } else {
                                                        m.show_toast(
                                                            "Phone not connected.",
                                                            ToastKind::Warning,
                                                            None,
                                                        );
                                                    }
                                                    cx.notify();
                                                });
                                            },
                                        ))
                                        .child(pill_button(
                                            "sync-unpair-btn",
                                            "Unpair",
                                            ButtonVariant::Destructive,
                                            ButtonSize::Sm,
                                            palette,
                                            move |_, _, cx| {
                                                m_unpair.update(cx, |m, cx| {
                                                    m.active_modal = Some(ActiveModal::Confirmation {
                                                        title: "Unpair LAN device?".to_string(),
                                                        message: "You will need to scan the LAN QR code again."
                                                            .to_string(),
                                                        confirm_label: "Unpair".to_string(),
                                                        destructive: true,
                                                        action: ConfirmAction::UnpairDevice,
                                                    });
                                                    cx.notify();
                                                });
                                            },
                                        )),
                                )
                            })
                    }),
            );

    // =========================================================================
    // Card 2 (Bottom-Left): Audio & shortcuts (SP5 10-step quantized Volume)
    // =========================================================================
    let active_sound = if SOUNDSCAPE_OPTIONS
        .iter()
        .any(|(id, _)| *id == settings.soundscape)
    {
        settings.soundscape.as_str()
    } else {
        "none"
    };
    let mut sound_pills = h_flex().gap(px(4.)).flex_wrap();
    for (id_str, lbl) in SOUNDSCAPE_OPTIONS {
        let active = active_sound == id_str;
        let m_s = model.clone();
        sound_pills = sound_pills.child(pill_button(
            SharedString::from(format!("set-snd-{}", id_str)),
            lbl,
            if active {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            },
            ButtonSize::Sm,
            palette,
            move |_, _, cx| {
                let snd = id_str.to_string();
                m_s.update(cx, |m, cx| {
                    let vol = m.cached_settings.sound_volume;
                    if snd == "none" {
                        m.audio_engine.stop();
                    } else {
                        m.audio_engine.play(&snd, vol);
                    }
                    m.apply_settings_change(false, true, move |s| s.soundscape = snd.clone(), cx);
                });
            },
        ));
    }

    let vol_pct = (settings.sound_volume * 100.0).round() as i32;
    let vol_at_min = vol_pct <= 0;
    let vol_at_max = vol_pct >= 100;
    let m_vdec = model.clone();
    let m_vinc = model.clone();

    let mut vol_segments = h_flex().w(px(136.)).h(px(14.)).items_center().gap(px(3.));
    for seg_idx in 1..=10 {
        let target_vol = (seg_idx as f32) * 0.1;
        let filled = settings.sound_volume + 0.01 >= target_vol;
        let seg_target = if filled { 1.0_f32 } else { 0.0_f32 };
        let seg_t = spring(
            gpui::ElementId::named_usize("set-vol-seg-sp", seg_idx),
            seg_target,
            Spring::new(Duration::from_millis(180)).with_damping(0.88),
            window,
            cx,
        )
        .clamp(0.0, 1.0);
        if (seg_t - seg_target).abs() > 0.005 {
            window.request_animation_frame();
        }
        let seg_bg = mix_rgb(palette.fill_secondary, palette.primary, seg_t);
        let m_seg = model.clone();
        vol_segments = vol_segments.child(
            div()
                .id(gpui::ElementId::named_usize("set-vol-seg", seg_idx))
                .flex_1()
                .h(px(6.))
                .rounded_full()
                .cursor_pointer()
                .bg(seg_bg)
                .hover(|s| s.opacity(0.84))
                .active(|s| s.opacity(0.68))
                .on_click(move |_, _, cx| {
                    m_seg.update(cx, |m, cx| {
                        m.audio_engine.refresh_playing_volume(target_vol);
                        m.apply_settings_change(
                            false,
                            true,
                            move |s| s.sound_volume = target_vol,
                            cx,
                        );
                    });
                }),
        );
    }

    let shortcuts = [
        ("Space", "Start / Pause"),
        ("R", "Reset"),
        ("1–4", "Tabs"),
        ("[ / ]", "Period nav"),
        ("Ctrl+M", "Mini"),
        ("Esc", "Back"),
    ];
    let mut keycap_row = h_flex().w_full().flex_wrap().gap(px(10.));
    for (key_lbl, desc_lbl) in shortcuts {
        keycap_row = keycap_row.child(
            h_flex()
                .items_center()
                .gap(px(5.))
                .child(
                    div()
                        .px(px(6.))
                        .py(px(2.))
                        .rounded(px(5.))
                        .bg(palette.bg_background)
                        .border_1()
                        .border_color(palette.border)
                        .text_size(px(11.))
                        .text_color(palette.fg_primary)
                        .child(key_lbl),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(palette.fg_muted)
                        .child(desc_lbl),
                ),
        );
    }

    let audio_shortcuts_card = v_flex()
        .when(!stack_vertical, |c| c.flex_grow(0.56).flex_basis(px(0.)))
        .when(stack_vertical, |c| c.w_full())
        .min_w(px(0.))
        .p(px(card_pad))
        .rounded(px(14.))
        .bg(palette.bg_card)
        .border_1()
        .border_color(palette.border)
        .gap(px(if compact_h { 10. } else { 14. }))
        .child(
            div()
                .text_size(px(15.))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(palette.fg_primary)
                .child("Audio & shortcuts"),
        )
        .child(
            v_flex()
                .w_full()
                .flex_1()
                .when(fill_bento, |b| b.justify_between())
                .gap(px(8.))
                .child(
                    h_flex()
                        .w_full()
                        .pb(px(8.))
                        .border_b_1()
                        .border_color(with_alpha(palette.border, 0.45))
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(palette.fg_primary)
                                .child("Ambient sound"),
                        )
                        .child(sound_pills),
                )
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(palette.fg_primary)
                                .child("Volume"),
                        )
                        .child(
                            h_flex()
                                .gap(px(8.))
                                .items_center()
                                .child(if vol_at_min {
                                    disabled_pill_button(
                                        "set-vol-dec-dis",
                                        "−",
                                        ButtonSize::Sm,
                                        palette,
                                    )
                                    .into_any_element()
                                } else {
                                    pill_button(
                                        "set-vol-dec",
                                        "−",
                                        ButtonVariant::Secondary,
                                        ButtonSize::Sm,
                                        palette,
                                        move |_, _, cx| {
                                            m_vdec.update(cx, |m, cx| {
                                                let cur_step =
                                                    (m.cached_settings.sound_volume * 10.0).round()
                                                        as i32;
                                                let next_v =
                                                    ((cur_step - 1).clamp(0, 10) as f32) * 0.1;
                                                m.audio_engine.refresh_playing_volume(next_v);
                                                m.apply_settings_change(
                                                    false,
                                                    true,
                                                    move |s| s.sound_volume = next_v,
                                                    cx,
                                                );
                                            });
                                        },
                                    )
                                    .into_any_element()
                                })
                                .child(vol_segments)
                                .child(if vol_at_max {
                                    disabled_pill_button(
                                        "set-vol-inc-dis",
                                        "+",
                                        ButtonSize::Sm,
                                        palette,
                                    )
                                    .into_any_element()
                                } else {
                                    pill_button(
                                        "set-vol-inc",
                                        "+",
                                        ButtonVariant::Secondary,
                                        ButtonSize::Sm,
                                        palette,
                                        move |_, _, cx| {
                                            m_vinc.update(cx, |m, cx| {
                                                let cur_step =
                                                    (m.cached_settings.sound_volume * 10.0).round()
                                                        as i32;
                                                let next_v =
                                                    ((cur_step + 1).clamp(0, 10) as f32) * 0.1;
                                                m.audio_engine.refresh_playing_volume(next_v);
                                                m.apply_settings_change(
                                                    false,
                                                    true,
                                                    move |s| s.sound_volume = next_v,
                                                    cx,
                                                );
                                            });
                                        },
                                    )
                                    .into_any_element()
                                })
                                .child(
                                    div()
                                        .w(px(36.))
                                        .flex()
                                        .justify_end()
                                        .text_size(px(12.5))
                                        .text_color(palette.fg_secondary)
                                        .child(format!("{}%", vol_pct)),
                                ),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .pt(px(10.))
                        .border_t_1()
                        .border_color(palette.border)
                        .child(keycap_row),
                ),
        );

    // =========================================================================
    // Card 4 (Bottom-Right): Automation & appearance (SP6 dividers)
    // =========================================================================
    let m_sw1 = model.clone();
    let m_sw2 = model.clone();
    let m_sw3 = model.clone();
    let m_sw4 = model.clone();
    let m_sw5 = model.clone();

    let automation_card = v_flex()
        .when(!stack_vertical, |c| c.flex_grow(0.44).flex_basis(px(0.)))
        .when(stack_vertical, |c| c.w_full())
        .min_w(px(0.))
        .p(px(card_pad))
        .rounded(px(14.))
        .bg(palette.bg_card)
        .border_1()
        .border_color(palette.border)
        .gap(px(if compact_h { 10. } else { 14. }))
        .child(
            div()
                .text_size(px(15.))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(palette.fg_primary)
                .child("Automation & appearance"),
        )
        .child(
            v_flex()
                .w_full()
                .flex_1()
                .when(fill_bento, |b| b.justify_between())
                .child(render_switch_row(
                    "sw-auto-breaks",
                    "Auto-start breaks",
                    settings.auto_start_breaks,
                    true,
                    compact_h,
                    palette,
                    window,
                    cx,
                    move |next, _, _, cx| {
                        m_sw1.update(cx, |m, cx| {
                            m.apply_settings_change(
                                false,
                                true,
                                move |s| s.auto_start_breaks = next,
                                cx,
                            );
                        });
                    },
                ))
                .child(render_switch_row(
                    "sw-auto-pomos",
                    "Auto-start pomodoros",
                    settings.auto_start_pomodoros,
                    true,
                    compact_h,
                    palette,
                    window,
                    cx,
                    move |next, _, _, cx| {
                        m_sw2.update(cx, |m, cx| {
                            m.apply_settings_change(
                                false,
                                true,
                                move |s| s.auto_start_pomodoros = next,
                                cx,
                            );
                        });
                    },
                ))
                .child(render_switch_row(
                    "sw-strict",
                    "Strict mode (hide tabs while running)",
                    settings.strict_mode,
                    true,
                    compact_h,
                    palette,
                    window,
                    cx,
                    move |next, _, _, cx| {
                        m_sw3.update(cx, |m, cx| {
                            m.apply_settings_change(false, true, move |s| s.strict_mode = next, cx);
                        });
                    },
                ))
                .child(render_switch_row(
                    "sw-always-on-top",
                    "Always on top",
                    settings.always_on_top,
                    true,
                    compact_h,
                    palette,
                    window,
                    cx,
                    move |next, _, win, cx| {
                        crate::ui::app::set_x11_window_always_on_top(win, next);
                        m_sw4.update(cx, |m, cx| {
                            m.apply_settings_change(
                                false,
                                false,
                                move |s| s.always_on_top = next,
                                cx,
                            );
                        });
                    },
                ))
                .child(render_switch_row(
                    "sw-dark",
                    "Dark mode",
                    settings.is_dark_theme,
                    true,
                    compact_h,
                    palette,
                    window,
                    cx,
                    move |next, _, _, cx| {
                        m_sw5.update(cx, |m, cx| {
                            m.apply_settings_change(
                                false,
                                false,
                                move |s| s.is_dark_theme = next,
                                cx,
                            );
                        });
                    },
                ))
                .child({
                    use crate::data::update_checker::{
                        current_app_version, open_url_in_browser, UpdateCheckState,
                    };
                    let update_state = model.read(cx).update_state.clone();
                    let m_chk = model.clone();
                    let installed_ver = format!("v{}", current_app_version());
                    let (upd_status_txt, upd_status_col, download_url_opt, is_checking) =
                        match &update_state {
                            UpdateCheckState::Idle => {
                                ("Ready to check".to_string(), palette.fg_muted, None, false)
                            }
                            UpdateCheckState::Checking => {
                                ("Checking…".to_string(), palette.fg_secondary, None, true)
                            }
                            UpdateCheckState::UpToDate { .. } => {
                                ("Up to date".to_string(), palette.emerald, None, false)
                            }
                            UpdateCheckState::UpdateAvailable(info) => (
                                format!("Update available: v{}", info.version_name),
                                palette.emerald,
                                Some(info.download_url.clone()),
                                false,
                            ),
                            UpdateCheckState::Error(err) => {
                                (err.clone(), palette.destructive, None, false)
                            }
                        };
                    h_flex()
                        .w_full()
                        .pt(px(if compact_h { 6. } else { 8. }))
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w(px(0.))
                                .gap(px(2.))
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap(px(6.))
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .text_color(palette.fg_primary)
                                                .child("App updates"),
                                        )
                                        .child(
                                            div()
                                                .px(px(6.))
                                                .py(px(1.))
                                                .rounded(px(5.))
                                                .bg(palette.bg_background)
                                                .border_1()
                                                .border_color(palette.border)
                                                .text_size(px(10.5))
                                                .font_weight(gpui::FontWeight::MEDIUM)
                                                .text_color(palette.fg_secondary)
                                                .child(installed_ver),
                                        ),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(11.))
                                        .text_color(upd_status_col)
                                        .child(upd_status_txt),
                                ),
                        )
                        .child(
                            h_flex()
                                .items_center()
                                .gap(px(6.))
                                .flex_shrink_0()
                                .when_some(download_url_opt, |row, url| {
                                    row.child(pill_button(
                                        "app-update-download-btn",
                                        "Download",
                                        ButtonVariant::Primary,
                                        ButtonSize::Sm,
                                        palette,
                                        move |_, _, _| {
                                            open_url_in_browser(&url);
                                        },
                                    ))
                                })
                                .child(if is_checking {
                                    disabled_pill_button(
                                        "app-update-check-disabled",
                                        "Checking",
                                        ButtonSize::Sm,
                                        palette,
                                    )
                                    .into_any_element()
                                } else {
                                    pill_button(
                                        "app-update-check-btn",
                                        "Check",
                                        ButtonVariant::Secondary,
                                        ButtonSize::Sm,
                                        palette,
                                        move |_, _, cx| {
                                            m_chk.update(cx, |m, cx| {
                                                m.check_for_updates(false, cx);
                                            });
                                        },
                                    )
                                    .into_any_element()
                                }),
                        )
                })
                .child({
                    let m_exp = model.clone();
                    let m_imp = model.clone();
                    let m_rst = model.clone();
                    h_flex()
                        .w_full()
                        .pt(px(if compact_h { 6. } else { 8. }))
                        .mt(px(if compact_h { 4. } else { 6. }))
                        .border_t_1()
                        .border_color(palette.border)
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w(px(0.))
                                .gap(px(1.))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .text_color(palette.fg_primary)
                                        .child("Data management"),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(11.))
                                        .text_color(palette.fg_muted)
                                        .child("Backup v1 JSON or reset local data"),
                                ),
                        )
                        .child(
                            h_flex()
                                .items_center()
                                .gap(px(5.))
                                .flex_shrink_0()
                                .child(pill_button(
                                    "data-export-btn",
                                    "Export",
                                    ButtonVariant::Secondary,
                                    ButtonSize::Sm,
                                    palette,
                                    move |_, _, cx| {
                                        m_exp.update(cx, |m, cx| m.prompt_export_backup(cx));
                                    },
                                ))
                                .child(pill_button(
                                    "data-import-btn",
                                    "Import",
                                    ButtonVariant::Secondary,
                                    ButtonSize::Sm,
                                    palette,
                                    move |_, _, cx| {
                                        m_imp.update(cx, |m, cx| m.prompt_import_backup(cx));
                                    },
                                ))
                                .child(pill_button(
                                    "data-reset-btn",
                                    "Reset",
                                    ButtonVariant::Destructive,
                                    ButtonSize::Sm,
                                    palette,
                                    move |_, _, cx| {
                                        m_rst.update(cx, |m, cx| {
                                            m.active_modal = Some(ActiveModal::Confirmation {
                                                title: "Reset local data".to_string(),
                                                message: "This will permanently wipe all local tasks, categories, and focus sessions.".to_string(),
                                                confirm_label: "Reset".to_string(),
                                                destructive: true,
                                                action: ConfirmAction::ResetAllData,
                                            });
                                            cx.notify();
                                        });
                                    },
                                )),
                        )
                }),
        );

    // =========================================================================
    // Tauri-parity 240px Left Category Sidebar + Focused Right Detail Pane
    // =========================================================================
    let section_state =
        window.use_keyed_state("settings-active-section", cx, |_, _| 0usize);
    let active_section = *section_state.read(cx);

    let sections = [
        (0usize, "Timer", "Durations & daily goal"),
        (1usize, "Sync", "Cloud & LAN device sync"),
        (2usize, "Sound & keys", "Soundscapes & shortcuts"),
        (3usize, "Data & system", "Automation, backup & updates"),
    ];

    let active_card = match active_section {
        1 => sync_card.into_any_element(),
        2 => audio_shortcuts_card.into_any_element(),
        3 => automation_card.into_any_element(),
        _ => timer_card.into_any_element(),
    };

    if stack_vertical {
        let mut pills = h_flex().w_full().gap(px(6.)).flex_wrap();
        for (idx, title, _) in sections {
            let selected = active_section == idx;
            let st = section_state.clone();
            pills = pills.child(
                div()
                    .id(gpui::ElementId::named_usize("settings-nav-pill", idx))
                    .h(px(34.))
                    .px(px(14.))
                    .rounded(px(10.))
                    .border_1()
                    .flex()
                    .items_center()
                    .text_size(px(13.))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .cursor_pointer()
                    .when(selected, |d| {
                        d.bg(palette.primary)
                            .border_color(palette.primary)
                            .text_color(palette.primary_fg)
                    })
                    .when(!selected, |d| {
                        d.bg(palette.bg_card)
                            .border_color(palette.border)
                            .text_color(palette.fg_secondary)
                            .hover(|s| s.text_color(palette.fg_primary))
                    })
                    .on_click(move |_, _, cx| {
                        st.update(cx, |v, cx| {
                            *v = idx;
                            cx.notify();
                        });
                    })
                    .child(title),
            );
        }

        v_flex()
            .id("settings-scroll")
            .w_full()
            .max_w(px(1160.))
            .mx_auto()
            .flex_1()
            .pb(px(16.))
            .gap(px(14.))
            .overflow_y_scroll()
            .child(pills)
            .child(active_card)
            .into_any_element()
    } else {
        let mut sidebar = v_flex()
            .w(px(240.))
            .flex_shrink_0()
            .p(px(12.))
            .gap(px(4.))
            .rounded(px(16.))
            .bg(palette.bg_card)
            .border_1()
            .border_color(palette.border);

        for (idx, title, subtitle) in sections {
            let selected = active_section == idx;
            let st = section_state.clone();
            sidebar = sidebar.child(
                v_flex()
                    .id(gpui::ElementId::named_usize("settings-nav-item", idx))
                    .w_full()
                    .px(px(12.))
                    .py(px(10.))
                    .gap(px(2.))
                    .rounded(px(10.))
                    .cursor_pointer()
                    .when(selected, |d| d.bg(palette.primary))
                    .when(!selected, |d| d.hover(|s| s.bg(palette.bg_muted)))
                    .on_click(move |_, _, cx| {
                        st.update(cx, |v, cx| {
                            *v = idx;
                            cx.notify();
                        });
                    })
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(if selected {
                                palette.primary_fg
                            } else {
                                palette.fg_primary
                            })
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(if selected {
                                with_alpha(palette.primary_fg, 0.72)
                            } else {
                                palette.fg_secondary
                            })
                            .child(subtitle),
                    ),
            );
        }

        h_flex()
            .w_full()
            .max_w(px(1060.))
            .mx_auto()
            .flex_1()
            .items_start()
            .gap(px(24.))
            .overflow_hidden()
            .child(sidebar)
            .child(
                v_flex()
                    .id("settings-scroll")
                    .flex_1()
                    .min_w(px(0.))
                    .max_w(px(760.))
                    .h_full()
                    .pb(px(16.))
                    .overflow_y_scroll()
                    .child(active_card),
            )
            .into_any_element()
    }
}

#[allow(clippy::too_many_arguments)]
fn render_int_preset_row(
    id_prefix: &'static str,
    label: &'static str,
    current_val: i32,
    presets: &[i32],
    suffix: &'static str,
    custom_open: bool,
    show_divider: bool,
    compact_h: bool,
    palette: FocusPalette,
    model: Entity<FocusModel>,
    set_custom: fn(&mut FocusModel, bool),
    mutate_setting: fn(&mut crate::data::models::DesktopSettings, i32),
    min_v: i32,
    max_v: i32,
    step: i32,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let is_custom = custom_open || !presets.contains(&current_val);
    let cust_target = if is_custom { 1.0_f32 } else { 0.0_f32 };
    let cust_t = spring(
        SharedString::from(format!("{}-custom-open", id_prefix)),
        cust_target,
        Spring::new(Duration::from_millis(200)).with_damping(0.88),
        window,
        cx,
    )
    .clamp(0.0, 1.0);
    if (cust_t - cust_target).abs() > 0.005 {
        window.request_animation_frame();
    }
    let mut pills = h_flex().gap(px(5.)).flex_wrap();
    for &p in presets {
        let active = !custom_open && current_val == p;
        let m_p = model.clone();
        pills = pills.child(
            pill_button(
                SharedString::from(format!("{}-{}", id_prefix, p)),
                SharedString::from(format!("{}{}", p, suffix)),
                if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                },
                ButtonSize::Sm,
                palette,
                move |_, _, cx| {
                    m_p.update(cx, |m, cx| {
                        m.close_all_custom_steppers();
                        m.apply_settings_change(true, true, move |s| mutate_setting(s, p), cx);
                    });
                },
            )
            .w(px(46.))
            .px(px(0.)),
        );
    }
    let m_c = model.clone();
    pills = pills.child(
        pill_button(
            SharedString::from(format!("{}-custom", id_prefix)),
            "Custom",
            if is_custom {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            },
            ButtonSize::Sm,
            palette,
            move |_, _, cx| {
                m_c.update(cx, |m, cx| {
                    let next_open = !custom_open;
                    m.close_all_custom_steppers();
                    set_custom(m, next_open);
                    cx.notify();
                });
            },
        )
        .w(px(64.))
        .px(px(0.)),
    );

    let at_min = current_val <= min_v;
    let at_max = current_val >= max_v;
    let m_dec = model.clone();
    let m_inc = model;

    v_flex()
        .w_full()
        .py(px(if compact_h { 3. } else { 5. }))
        .when(show_divider, |el| {
            el.border_b_1()
                .border_color(with_alpha(palette.border, 0.45))
        })
        .gap(px(6.))
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(palette.fg_primary)
                        .child(label),
                )
                .child(pills),
        )
        .when(cust_t > 0.01, |col| {
            col.child(
                div()
                    .w_full()
                    .h(px(40.0 * cust_t))
                    .when(cust_t < 0.999, |d| d.opacity(cust_t))
                    .overflow_hidden()
                    .child(
                        h_flex()
                            .w_full()
                            .pt(px(6.))
                            .border_t_1()
                            .border_color(palette.border)
                            .justify_end()
                            .gap(px(8.))
                            .items_center()
                            .child(if at_min {
                                disabled_pill_button(
                                    SharedString::from(format!("{}-dec-dis", id_prefix)),
                                    "−",
                                    ButtonSize::Sm,
                                    palette,
                                )
                                .into_any_element()
                            } else {
                                pill_button(
                                    SharedString::from(format!("{}-dec", id_prefix)),
                                    "−",
                                    ButtonVariant::Secondary,
                                    ButtonSize::Sm,
                                    palette,
                                    move |_, _, cx| {
                                        m_dec.update(cx, |m, cx| {
                                            let next = (current_val - step).max(min_v);
                                            m.apply_settings_change(
                                                true,
                                                true,
                                                move |s| mutate_setting(s, next),
                                                cx,
                                            );
                                        });
                                    },
                                )
                                .into_any_element()
                            })
                            .child(
                                div()
                                    .min_w(px(48.))
                                    .flex()
                                    .justify_center()
                                    .text_size(px(13.))
                                    .text_color(palette.fg_primary)
                                    .child(format!("{}{}", current_val, suffix)),
                            )
                            .child(if at_max {
                                disabled_pill_button(
                                    SharedString::from(format!("{}-inc-dis", id_prefix)),
                                    "+",
                                    ButtonSize::Sm,
                                    palette,
                                )
                                .into_any_element()
                            } else {
                                pill_button(
                                    SharedString::from(format!("{}-inc", id_prefix)),
                                    "+",
                                    ButtonVariant::Secondary,
                                    ButtonSize::Sm,
                                    palette,
                                    move |_, _, cx| {
                                        m_inc.update(cx, |m, cx| {
                                            let next = (current_val + step).min(max_v);
                                            m.apply_settings_change(
                                                true,
                                                true,
                                                move |s| mutate_setting(s, next),
                                                cx,
                                            );
                                        });
                                    },
                                )
                                .into_any_element()
                            }),
                    ),
            )
        })
}

#[allow(clippy::too_many_arguments)]
fn render_switch_row(
    id: &'static str,
    label: &'static str,
    checked: bool,
    show_divider: bool,
    compact_h: bool,
    palette: FocusPalette,
    window: &mut Window,
    cx: &mut App,
    on_change: impl Fn(bool, &gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let on_change = std::rc::Rc::new(on_change);
    let on_row_click = on_change.clone();
    let on_sw_click = on_change;
    h_flex()
        .id(SharedString::from(format!("{}-row", id)))
        .w_full()
        .py(px(if compact_h { 4. } else { 6. }))
        .when(show_divider, |el| {
            el.border_b_1()
                .border_color(with_alpha(palette.border, 0.45))
        })
        .items_center()
        .justify_between()
        .gap(px(8.))
        .cursor_pointer()
        .active(|s| s.opacity(0.84))
        .on_click(move |ev, win, cx| on_row_click(!checked, ev, win, cx))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .text_size(px(13.))
                .font_weight(gpui::FontWeight::NORMAL)
                .text_color(palette.fg_primary)
                .child(label),
        )
        .child(apple_switch(
            id,
            checked,
            palette,
            window,
            cx,
            move |next, ev, win, cx| {
                on_sw_click(next, ev, win, cx);
            },
        ))
}
