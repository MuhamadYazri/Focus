use std::sync::OnceLock;
use std::time::Duration;

fn heatmap_cell_id(w_idx: usize, d_idx: usize) -> SharedString {
    static IDS: OnceLock<Vec<Vec<SharedString>>> = OnceLock::new();
    let grid = IDS.get_or_init(|| {
        (0..16)
            .map(|w| {
                (0..7)
                    .map(|d| SharedString::from(format!("heat-cell-{}-{}", w, d)))
                    .collect()
            })
            .collect()
    });
    if let Some(id) = grid.get(w_idx).and_then(|row| row.get(d_idx)) {
        id.clone()
    } else {
        SharedString::from(format!("heat-cell-{}-{}", w_idx, d_idx))
    }
}

use chrono::Datelike;
use gpui::{
    div, linear_color_stop, linear_gradient, prelude::FluentBuilder as _, px, App, Entity,
    InteractiveElement, IntoElement, MouseMoveEvent, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window,
};
use gpui_base::{h_flex, spring, v_flex, Spring};

use crate::ui::components::{
    disabled_pill_button, liquid_glass_card, mix_rgb, pill_button, segmented_pills,
    with_scroll_fade_masks, ButtonSize, ButtonVariant,
};
use crate::ui::model::FocusModel;
use crate::ui::state::{
    compute_chart_card_height, ensure_contrast_hex, format_hours_compact,
    largest_remainder_percentages, stack_segment_heights_clamped, ReportPeriod, OTHER_CATEGORY_HEX,
};
use crate::ui::theme::{parse_hex_color, rgba_u8, with_alpha, FocusPalette};

const BAR_LABEL_H: f32 = 16.0;
const BAR_LABEL_GAP: f32 = 6.0;
const AXIS_LABEL_H: f32 = 16.0;
const AXIS_GUTTER_W: f32 = 48.0;

fn parse_cursor_follow_tip(tip: &str) -> (String, String) {
    let parts: Vec<&str> = tip
        .split(" · ")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    match parts.as_slice() {
        [] => (String::new(), String::new()),
        [only] => ((*only).to_string(), String::new()),
        [ctx, val] => ((*val).to_string(), (*ctx).to_string()),
        [ctx, val, rest @ ..] => (
            (*val).to_string(),
            format!("{} · {}", ctx, rest.join(" · ")),
        ),
    }
}

pub fn render_reports_tab(
    model: Entity<FocusModel>,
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
    let stack_vertical = vw < 900.0;
    let compact_w = vw < 960.0;
    let wrap_nav_row = vw < 860.0;
    let gap = if vh < 680.0 {
        10.0_f32
    } else if compact_w {
        12.0_f32
    } else {
        14.0_f32
    };
    let card_pad = if vh < 680.0 {
        14.0_f32
    } else if compact_w {
        16.0_f32
    } else {
        18.0_f32
    };

    // E8: Arc<CachedReportView> avoids deep-cloning 10k+ session aggregates on render/hover.
    let (
        report,
        period,
        offset,
        report_anim_started_at,
        daily_goal_hours,
        hover_bar,
        hover_cell,
        hover_color,
        cursor_pos,
        follow_pos,
        last_hover,
        ws_origin,
        other_open,
        scroll_handle,
    ) = model.update(cx, |m, _| {
        let report = m.get_or_build_report_view();
        (
            report,
            m.report_period,
            m.report_offset,
            m.report_anim_started_at,
            m.cached_settings.daily_goal_hours,
            m.report_hover_bar.clone(),
            m.report_hover_cell.clone(),
            m.report_hover_color.clone(),
            m.report_cursor_pos,
            m.report_follow_pos,
            m.report_last_hover.clone(),
            m.last_workspace_origin,
            m.report_other_open,
            m.report_scroll.clone(),
        )
    });

    let period_idx = match period {
        ReportPeriod::Daily => 0,
        ReportPeriod::Weekly => 1,
        ReportPeriod::Monthly => 2,
        ReportPeriod::All => 3,
    };

    let bars_grow = match report_anim_started_at {
        Some(started) => {
            let raw = (started.elapsed().as_secs_f32() / 0.36).clamp(0.0, 1.0);
            if raw < 1.0 {
                window.request_animation_frame();
            }
            1.0 - (1.0 - raw).powi(3)
        }
        None => 1.0_f32,
    };

    let m_prev = model.clone();
    let m_next = model.clone();
    let m_reset = model.clone();
    let m_period = model.clone();

    let other_hex = if palette.is_dark {
        "#7C8EA1"
    } else {
        OTHER_CATEGORY_HEX
    };
    let card_bg_rgb = if palette.is_dark {
        (28_u8, 26_u8, 24_u8)
    } else {
        (245_u8, 242_u8, 236_u8)
    };
    let resolve_cat_color = |hex: &str| {
        let base_hex = if hex.eq_ignore_ascii_case(OTHER_CATEGORY_HEX) {
            other_hex
        } else {
            hex
        };
        let guarded = ensure_contrast_hex(base_hex, card_bg_rgb, 3.0, palette.is_dark);
        parse_hex_color(&guarded)
    };

    let goal_str = format_hours_compact((daily_goal_hours * 60.0).round() as i32);
    let focus_sub = report.prev_period_summary.clone().unwrap_or_else(|| {
        if period == ReportPeriod::All {
            "Lifetime total".to_string()
        } else {
            "First period".to_string()
        }
    });

    let (kpi2_lbl, kpi2_val, kpi2_sub) = match period {
        ReportPeriod::Daily => (
            "Daily goal",
            report.daily_goal_pct_text.clone(),
            report.daily_goal_sub_text.clone(),
        ),
        ReportPeriod::All => (
            "Active day avg",
            report.avg_daily_text.clone(),
            "Per active day".to_string(),
        ),
        ReportPeriod::Weekly | ReportPeriod::Monthly => (
            "Daily average",
            report.avg_daily_text.clone(),
            format!("{} goal", goal_str),
        ),
    };

    let sessions_sub = if report.sessions_count > 0 {
        format!("Avg {} / session", report.avg_per_session_text)
    } else {
        "No sessions yet".to_string()
    };

    let kpis = [
        (
            "Focus time",
            report.focus_hours_text.clone(),
            focus_sub,
            true,
        ),
        (kpi2_lbl, kpi2_val, kpi2_sub, false),
        (
            "Sessions",
            report.sessions_count_text.clone(),
            sessions_sub,
            false,
        ),
        (
            "Current streak",
            report.streak_text.clone(),
            report.best_streak_text.clone(),
            false,
        ),
    ];

    // =========================================================================
    // 1. Laptop Viewport Height Budget (zero clipping at 576px..768px+)
    // =========================================================================
    let kpi_h = if stack_vertical {
        88.0_f32
    } else if vh < 680.0 {
        76.0_f32
    } else {
        88.0_f32
    };
    let bottom_card_h = if vh < 680.0 {
        148.0_f32
    } else if vh < 820.0 {
        172.0_f32
    } else {
        196.0_f32
    };
    let nav_h = if wrap_nav_row { 76.0_f32 } else { 42.0_f32 };
    let all_time_extra = if report.all_time_range_text.is_some() {
        20.0_f32
    } else {
        0.0_f32
    };
    let chrome_h = 104.0 + nav_h + kpi_h + bottom_card_h + gap * 3.0 + all_time_extra;
    let avail_chart_row_h = if stack_vertical {
        250.0_f32
    } else {
        (vh - chrome_h).clamp(156.0, 290.0)
    };
    let chart_overhead_h =
        card_pad * 2.0 + 28.0 + 16.0 + BAR_LABEL_H + BAR_LABEL_GAP * 2.0 + AXIS_LABEL_H;
    let (chart_card_h, max_bar_h) =
        compute_chart_card_height(avail_chart_row_h, chart_overhead_h, 52.0, 200.0);

    let bar_w = match period {
        ReportPeriod::Daily => {
            if compact_w {
                16.0_f32
            } else {
                22.0_f32
            }
        }
        _ => {
            if compact_w {
                24.0_f32
            } else {
                32.0_f32
            }
        }
    };
    let chart_max = report.chart_max_mins.max(1) as f32;
    let show_goal_line = period == ReportPeriod::Weekly
        && report.goal_mins > 0
        && (report.goal_mins as f32) <= chart_max;
    let goal_bottom_y = if show_goal_line {
        ((report.goal_mins as f32 / chart_max) * max_bar_h).clamp(4.0, max_bar_h - 4.0)
    } else {
        0.0
    };

    // =========================================================================
    // 3. Trackless Stacked Bar Chart on Quiet Horizontal Gridlines
    // =========================================================================
    let track_total_h = max_bar_h + BAR_LABEL_H + 4.0;
    let mut bars_row = h_flex().w_full().flex_1().items_end().justify_around();
    for (s_idx, slot) in report.slots.iter().enumerate() {
        let has_data = slot.total_mins > 0;
        let scaled_h = (slot.total_mins as f32 / chart_max) * max_bar_h * bars_grow;
        let visible_bar_h = if has_data {
            (scaled_h.max(4.0)).min(max_bar_h)
        } else {
            0.0
        };
        let seg_count = slot.segments.len();
        let total_gap = if seg_count > 1 {
            (seg_count - 1) as f32 * 2.0
        } else {
            0.0
        };
        let avail_h = (visible_bar_h - total_gap).max(0.0);
        let seg_heights = stack_segment_heights_clamped(&slot.segments, avail_h, 2.0);
        let is_hovered = hover_bar.as_deref() == Some(slot.tooltip_text.as_str());
        let any_hovered = hover_bar.is_some();
        let bar_hov_t = spring(
            SharedString::from(format!("rep-bar-hov-sp-{}", s_idx)),
            if is_hovered { 1.0_f32 } else { 0.0_f32 },
            Spring::new(Duration::from_millis(160)).with_damping(0.88),
            window,
            cx,
        )
        .clamp(0.0, 1.0);
        let bar_dim_t = spring(
            SharedString::from(format!("rep-bar-dim-sp-{}", s_idx)),
            if any_hovered && !is_hovered {
                1.0_f32
            } else {
                0.0_f32
            },
            Spring::new(Duration::from_millis(160)).with_damping(0.88),
            window,
            cx,
        )
        .clamp(0.0, 1.0);

        let mut stack_col = v_flex()
            .w(px(bar_w))
            .h(px(max_bar_h))
            .rounded(px(6.))
            .bg(with_alpha(palette.fg_primary, 0.06 * bar_hov_t))
            .justify_end()
            .gap(px(2.));

        if has_data {
            let visible_segs: Vec<_> = slot
                .segments
                .iter()
                .zip(seg_heights.iter())
                .filter(|(_, h)| **h > 0.5)
                .collect();
            let v_len = visible_segs.len();
            for (idx, (seg, h)) in visible_segs.into_iter().enumerate() {
                let is_cap = idx == 0 || idx + 1 == v_len;
                stack_col = stack_col.child(
                    div()
                        .w_full()
                        .h(px(*h))
                        .rounded(px(if is_cap { 5. } else { 2. }))
                        .bg(resolve_cat_color(&seg.hex_color)),
                );
            }
        }

        let m_hover = model.clone();
        let tip = slot.tooltip_text.clone();
        let slot_top_hex = slot
            .segments
            .iter()
            .max_by_key(|a| a.mins)
            .map(|s| s.hex_color.clone());
        let show_top_lbl = has_data
            && (period != ReportPeriod::Daily || !compact_w || slot.is_current || is_hovered);
        let label_bottom = (visible_bar_h + 4.0).min(max_bar_h + 4.0);

        let m_click = model.clone();
        let drill_target = slot.drill_down_target;
        bars_row = bars_row.child(
            v_flex()
                .id(SharedString::from(format!("rep-bar-{}", s_idx)))
                .items_center()
                .gap(px(BAR_LABEL_GAP))
                .when(bar_dim_t > 0.005, |d| d.opacity(1.0 - 0.18 * bar_dim_t))
                .when_some(drill_target, |el, (target_period, target_offset)| {
                    el.cursor_pointer()
                        .active(|s| s.opacity(0.76))
                        .on_click(move |_, _, cx| {
                            m_click.update(cx, |m, cx| {
                                m.jump_to_report_period(target_period, target_offset, cx);
                            });
                        })
                })
                .on_hover(move |hovered, _, cx| {
                    let tip_val = if *hovered { Some(tip.clone()) } else { None };
                    let col_val = if *hovered { slot_top_hex.clone() } else { None };
                    m_hover.update(cx, |m, cx| {
                        m.set_report_bar_hover_with_color(tip_val, col_val, cx)
                    });
                })
                .child(
                    div()
                        .relative()
                        .w(px(bar_w.max(36.0)))
                        .h(px(track_total_h))
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_end()
                        .child(stack_col)
                        .when(show_top_lbl, |wrap| {
                            wrap.child(
                                div()
                                    .absolute()
                                    .left(px(-6.))
                                    .right(px(-6.))
                                    .bottom(px(label_bottom))
                                    .h(px(BAR_LABEL_H))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(10.5))
                                    .font_weight(if slot.is_current {
                                        gpui::FontWeight::MEDIUM
                                    } else {
                                        gpui::FontWeight::NORMAL
                                    })
                                    .text_color(if slot.is_current {
                                        palette.fg_primary
                                    } else {
                                        palette.fg_secondary
                                    })
                                    .child(slot.hours_label.clone()),
                            )
                        }),
                )
                .child(
                    div()
                        .h(px(AXIS_LABEL_H))
                        .px(px(5.))
                        .rounded(px(4.))
                        .when(slot.is_current, |d| {
                            d.bg(if palette.is_dark {
                                rgba_u8(214, 122, 46, 36)
                            } else {
                                rgba_u8(200, 109, 30, 26)
                            })
                        })
                        .flex()
                        .items_center()
                        .text_size(px(11.5))
                        .font_weight(if slot.is_current {
                            gpui::FontWeight::MEDIUM
                        } else {
                            gpui::FontWeight::NORMAL
                        })
                        .text_color(if slot.is_current {
                            if palette.is_dark {
                                rgba_u8(242, 162, 92, 255)
                            } else {
                                rgba_u8(172, 88, 16, 255)
                            }
                        } else {
                            palette.fg_muted
                        })
                        .child(slot.label.clone()),
                ),
        );
    }

    let total_cat_mins = report.total_cat_mins.max(0);
    let all_cat_mins: Vec<i32> = report.cat_stats.iter().map(|(_, _, m)| *m).collect();
    let all_cat_pcts = largest_remainder_percentages(&all_cat_mins);

    let legend_cats: Vec<&(String, String, i32)> = if report.cat_stats.len() > 4 {
        report.cat_stats[..3].iter().collect()
    } else {
        report.cat_stats.iter().collect()
    };
    let mut legend_row = h_flex().items_center().gap(px(10.)).flex_wrap();
    for (cname, chex, _) in legend_cats {
        legend_row = legend_row.child(
            h_flex()
                .items_center()
                .gap(px(5.))
                .child(
                    div()
                        .w(px(8.))
                        .h(px(8.))
                        .rounded_full()
                        .bg(resolve_cat_color(chex)),
                )
                .child(
                    div()
                        .max_w(px(72.))
                        .truncate()
                        .text_size(px(11.))
                        .text_color(palette.fg_secondary)
                        .child(cname.clone()),
                ),
        );
    }
    let extra_cat_count = report.cat_stats.len().saturating_sub(3);
    let other_pop_t = spring(
        "reports-other-popover-open",
        if other_open && report.cat_stats.len() > 4 {
            1.0_f32
        } else {
            0.0_f32
        },
        Spring::new(Duration::from_millis(200)).with_damping(0.88),
        window,
        cx,
    )
    .clamp(0.0, 1.0);
    if report.cat_stats.len() > 4 {
        let m_other = model.clone();
        let other_pill_bg = mix_rgb(palette.bg_background, palette.primary, other_pop_t);
        let other_pill_border = mix_rgb(palette.border, palette.primary, other_pop_t);
        let other_pill_fg = mix_rgb(palette.fg_secondary, palette.primary_fg, other_pop_t);
        legend_row = legend_row.child(
            div()
                .id("reports-other-legend-pill")
                .px(px(6.))
                .py(px(2.))
                .rounded(px(5.))
                .bg(other_pill_bg)
                .border_1()
                .border_color(other_pill_border)
                .cursor_pointer()
                .text_size(px(11.))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(other_pill_fg)
                .when(!other_open, |d| d.hover(|s| s.bg(palette.bg_muted)))
                .active(|s| s.opacity(0.78))
                .on_mouse_down(gpui::MouseButton::Left, move |_, _, cx| {
                    cx.stop_propagation();
                    m_other.update(cx, |m, cx| {
                        m.report_other_open = !m.report_other_open;
                        cx.notify();
                    });
                })
                .child(format!("+{} Other", extra_cat_count)),
        );
    }

    let other_popover = if other_pop_t > 0.01 && report.cat_stats.len() > 4 {
        let mut pop_list = v_flex()
            .id("reports-other-popover-list")
            .w_full()
            .max_h(px(136.))
            .overflow_y_scroll()
            .gap(px(5.));
        for ((name, hex, mins), pct) in report.cat_stats.iter().zip(all_cat_pcts.iter()).skip(3) {
            pop_list = pop_list.child(
                h_flex()
                    .w_full()
                    .flex_shrink_0()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(6.))
                            .items_center()
                            .child(
                                div()
                                    .w(px(7.))
                                    .h(px(7.))
                                    .flex_shrink_0()
                                    .rounded_full()
                                    .bg(resolve_cat_color(hex)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .truncate()
                                    .text_size(px(11.5))
                                    .text_color(palette.fg_primary)
                                    .child(name.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(11.5))
                            .text_color(palette.fg_secondary)
                            .child(format!("{} · {}%", format_hours_compact(*mins), pct)),
                    ),
            );
        }
        Some(
            liquid_glass_card(palette, 10.0)
                .occlude()
                .absolute()
                .top(px(42.0 - 6.0 * (1.0 - other_pop_t)))
                .right(px(card_pad))
                .w(px(230.))
                .p(px(10.))
                .gap(px(6.))
                .when(other_pop_t < 0.999, |d| d.opacity(other_pop_t))
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(11.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(palette.fg_muted)
                        .child("Other categories"),
                )
                .child(pop_list),
        )
    } else {
        None
    };

    // =========================================================================
    // HeatmapCard ("Activity"): GitHub-style 16-week x 7-day horizontal grid
    // =========================================================================
    let heat_shades = if palette.is_dark {
        [
            rgba_u8(38, 35, 32, 255),
            rgba_u8(60, 56, 50, 255),
            rgba_u8(94, 88, 79, 255),
            rgba_u8(152, 146, 134, 255),
            palette.fg_primary,
        ]
    } else {
        [
            palette.bg_background,
            rgba_u8(213, 207, 196, 255),
            rgba_u8(166, 159, 148, 255),
            rgba_u8(94, 88, 79, 255),
            palette.fg_primary,
        ]
    };
    let h_gap = if compact_w { 3.0_f32 } else { 4.0_f32 };
    let gutter_w = 28.0_f32;
    let heat_card_w = if stack_vertical {
        (vw - 48.0).max(260.0)
    } else {
        ((vw - 48.0 - gap) * 0.38).max(240.0)
    };
    let wrap_heat_legend = heat_card_w < 260.0;
    let heat_card_h = if stack_vertical {
        240.0_f32
    } else {
        chart_card_h
    };

    let mut heat_month_row = h_flex().w_full().gap(px(h_gap)).pl(px(gutter_w + h_gap));
    for (m_idx, marker_opt) in report.heat_month_markers.iter().enumerate() {
        let lbl = marker_opt.as_deref().unwrap_or("");
        let month_is_sel = period != ReportPeriod::All
            && report
                .heatmap_rows
                .get(m_idx)
                .is_some_and(|col| col.iter().any(|c| c.is_selected));
        heat_month_row = heat_month_row.child(
            div()
                .flex_1()
                .min_w(px(0.))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_size(px(10.5))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(if month_is_sel {
                    palette.fg_primary
                } else {
                    palette.fg_muted
                })
                .child(lbl.to_string()),
        );
    }

    let wd_col_labels = ["Mon", "", "Wed", "", "Fri", "", "Sun"];
    let mut weekday_gutter = v_flex()
        .w(px(gutter_w))
        .h_full()
        .gap(px(h_gap))
        .flex_shrink_0();
    for wd in wd_col_labels {
        weekday_gutter = weekday_gutter.child(
            div()
                .w_full()
                .flex_1()
                .min_h(px(8.))
                .flex()
                .items_center()
                .text_size(px(10.))
                .text_color(palette.fg_muted)
                .child(wd),
        );
    }

    let mut heat_cols = h_flex()
        .w_full()
        .flex_1()
        .min_h(px(0.))
        .gap(px(h_gap))
        .child(weekday_gutter);

    for (w_idx, week_col) in report.heatmap_rows.iter().enumerate() {
        let mut col_flex = v_flex().flex_1().min_w(px(0.)).h_full().gap(px(h_gap));
        for (d_idx, cell) in week_col.iter().enumerate() {
            let shade_idx = if cell.cell_mins <= 0 {
                0
            } else if cell.intensity <= 0.25 {
                1
            } else if cell.intensity <= 0.55 {
                2
            } else if cell.intensity <= 0.85 {
                3
            } else {
                4
            };
            let is_hovered = hover_cell.as_deref() == Some(cell.tooltip_text.as_str());
            let m_cell_hover = model.clone();
            let cell_tip = cell.tooltip_text.clone();
            let is_sel = period != ReportPeriod::All && cell.is_selected;
            let dim_unselected = period != ReportPeriod::All && !cell.is_selected;

            let base_cell = div()
                .id(heatmap_cell_id(w_idx, d_idx))
                .w_full()
                .flex_1()
                .min_h(px(8.))
                .rounded(px(3.))
                .when(dim_unselected, |c| c.opacity(0.42));

            let styled_cell = if cell.is_future {
                base_cell
                    .bg(palette.bg_card)
                    .border_1()
                    .border_color(with_alpha(
                        palette.border,
                        if is_hovered { 0.85 } else { 0.35 },
                    ))
            } else if is_sel {
                base_cell
                    .bg(heat_shades[shade_idx])
                    .border_1()
                    .border_color(if is_hovered || period == ReportPeriod::Daily {
                        palette.primary
                    } else if cell.is_today {
                        palette.fg_primary
                    } else {
                        with_alpha(palette.primary, 0.78)
                    })
            } else if cell.is_today {
                base_cell
                    .bg(heat_shades[shade_idx])
                    .border_1()
                    .border_color(if period == ReportPeriod::All {
                        palette.fg_primary
                    } else {
                        with_alpha(palette.fg_primary, 0.55)
                    })
            } else {
                base_cell
                    .bg(heat_shades[shade_idx])
                    .border_1()
                    .border_color(if is_hovered {
                        palette.fg_primary
                    } else if palette.is_dark && shade_idx == 0 {
                        with_alpha(palette.border, 0.9)
                    } else {
                        with_alpha(palette.border, 0.65)
                    })
            };

            let m_cell_click = model.clone();
            let cell_date = cell.date;
            let today = report.key.today;
            let click_period = period;
            col_flex = col_flex.child(
                styled_cell
                    .when(!cell.is_future, |el| {
                        el.cursor_pointer()
                            .active(|s| s.opacity(0.72))
                            .on_click(move |_, _, cx| {
                                let (target_period, target_offset) = match click_period {
                                    ReportPeriod::Weekly => {
                                        let monday_this = today
                                            - chrono::Duration::days(
                                                today.weekday().num_days_from_monday() as i64,
                                            );
                                        let cell_monday = cell_date
                                            - chrono::Duration::days(
                                                cell_date.weekday().num_days_from_monday() as i64,
                                            );
                                        let week_offset =
                                            ((cell_monday - monday_this).num_days() / 7).min(0);
                                        (ReportPeriod::Weekly, week_offset)
                                    }
                                    ReportPeriod::Monthly => {
                                        let m_now = today.year() * 12 + (today.month() as i32 - 1);
                                        let m_cell =
                                            cell_date.year() * 12 + (cell_date.month() as i32 - 1);
                                        let month_offset = ((m_cell - m_now) as i64).min(0);
                                        (ReportPeriod::Monthly, month_offset)
                                    }
                                    ReportPeriod::Daily | ReportPeriod::All => {
                                        let day_offset = (cell_date - today).num_days().min(0);
                                        (ReportPeriod::Daily, day_offset)
                                    }
                                };
                                m_cell_click.update(cx, |m, cx| {
                                    m.jump_to_report_period(target_period, target_offset, cx);
                                });
                            })
                    })
                    .on_hover(move |hovered, _, cx| {
                        let tip_val = if *hovered {
                            Some(cell_tip.clone())
                        } else {
                            None
                        };
                        m_cell_hover.update(cx, |m, cx| m.set_report_cell_hover(tip_val, cx));
                    }),
            );
        }
        heat_cols = heat_cols.child(col_flex);
    }

    let mut heat_legend = h_flex().items_center().gap(px(4.)).child(
        div()
            .text_size(px(11.))
            .text_color(palette.fg_muted)
            .child("Less"),
    );
    for scol in heat_shades {
        heat_legend = heat_legend.child(div().w(px(8.)).h(px(8.)).rounded(px(2.)).bg(scol));
    }
    heat_legend = heat_legend.child(
        div()
            .text_size(px(11.))
            .text_color(palette.fg_muted)
            .child("More"),
    );

    let heat_subtitle = if offset == 0 && period != ReportPeriod::Monthly {
        "Last 16 weeks".to_string()
    } else {
        report.heat_range_label.clone()
    };

    // =========================================================================
    // Bottom Row: CategoryCard & RecentCard (full scrollable lists)
    // =========================================================================
    let mut cat_bar = h_flex().w_full().flex_shrink_0().h(px(6.)).gap(px(4.));
    if total_cat_mins > 0 {
        for (_, chex, mins) in &report.cat_stats {
            let frac = (*mins as f32 / total_cat_mins as f32).max(0.02);
            cat_bar = cat_bar.child(
                div()
                    .flex_grow(frac)
                    .flex_basis(px(0.))
                    .h_full()
                    .rounded(px(3.))
                    .bg(resolve_cat_color(chex)),
            );
        }
    } else {
        cat_bar = cat_bar.child(
            div()
                .w_full()
                .h_full()
                .rounded(px(3.))
                .bg(palette.bg_background),
        );
    }

    let mut cat_col = v_flex()
        .id("reports-category-scroll")
        .w_full()
        .flex_1()
        .min_h(px(0.))
        .overflow_y_scroll()
        .pr(px(4.))
        .gap(px(if vh < 680.0 { 5. } else { 7. }));
    for ((name, hex, mins), pct) in report.cat_stats.iter().zip(all_cat_pcts.iter()) {
        cat_col = cat_col.child(
            h_flex()
                .w_full()
                .flex_shrink_0()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    h_flex()
                        .flex_1()
                        .min_w(px(0.))
                        .gap(px(8.))
                        .items_center()
                        .child(
                            div()
                                .w(px(7.))
                                .h(px(7.))
                                .flex_shrink_0()
                                .rounded_full()
                                .bg(resolve_cat_color(hex)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .truncate()
                                .text_size(px(if vh < 680.0 { 12. } else { 13. }))
                                .text_color(palette.fg_primary)
                                .child(name.clone()),
                        ),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(if vh < 680.0 { 12. } else { 13. }))
                        .text_color(palette.fg_secondary)
                        .child(format!("{} · {}%", format_hours_compact(*mins), pct)),
                ),
        );
    }

    let mut recent_col = v_flex()
        .id("reports-recent-scroll")
        .w_full()
        .flex_1()
        .min_h(px(0.))
        .overflow_y_scroll()
        .pr(px(4.))
        .gap(px(if vh < 680.0 { 5. } else { 7. }));
    for (name, hex, mins, date_lbl) in &report.recent_sessions {
        recent_col = recent_col.child(
            h_flex()
                .w_full()
                .flex_shrink_0()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    h_flex()
                        .flex_1()
                        .min_w(px(0.))
                        .gap(px(8.))
                        .items_center()
                        .child(
                            div()
                                .w(px(7.))
                                .h(px(7.))
                                .flex_shrink_0()
                                .rounded_full()
                                .bg(resolve_cat_color(hex)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .truncate()
                                .text_size(px(if vh < 680.0 { 12. } else { 13. }))
                                .text_color(palette.fg_primary)
                                .child(name.clone()),
                        ),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(12.))
                        .text_color(palette.fg_muted)
                        .child(format!("{} · {}", format_hours_compact(*mins), date_lbl)),
                ),
        );
    }

    let can_go_next = offset < 0;
    let can_go_prev = offset > report.min_offset;
    let reset_label = match period {
        ReportPeriod::Daily => "Today",
        ReportPeriod::Weekly => "This week",
        ReportPeriod::Monthly => "This month",
        ReportPeriod::All => "All time",
    };
    let pill_w = if vw < 960.0 { 56.0_f32 } else { 68.0_f32 };
    let kpi_val_sz = if compact_w {
        22.0_f32
    } else if vh < 680.0 {
        24.0_f32
    } else {
        28.0_f32
    };

    // Scroll overflow fallback for <570px height or <900px portrait mode
    let scroll_y = (-scroll_handle.offset().y).max(px(0.));
    let max_scroll_y = scroll_handle.max_offset().y.max(px(0.));
    let has_scroll_overflow = max_scroll_y > px(1.);
    let show_bottom_scroll_fade = has_scroll_overflow && scroll_y < (max_scroll_y - px(2.));
    let scroll_frac = if has_scroll_overflow {
        (f32::from(scroll_y) / f32::from(max_scroll_y)).clamp(0.0, 1.0)
    } else {
        0.0
    };

    // 2. Asymmetric Header Bar: Left Date + Stepper Arrows + Goal Summary, Right View Scale Pills
    let show_reset_today = period != ReportPeriod::All && offset < 0;
    let reset_target = if show_reset_today { 1.0_f32 } else { 0.0_f32 };
    let reset_t = spring(
        "rep-reset-today-open",
        reset_target,
        Spring::new(Duration::from_millis(185)).with_damping(0.88),
        window,
        cx,
    )
    .clamp(0.0, 1.0);
    if (reset_t - reset_target).abs() > 0.005 {
        window.request_animation_frame();
    }

    let nav_arrows = h_flex()
        .flex_shrink_0()
        .gap(px(4.))
        .items_center()
        .when(period != ReportPeriod::All, |r| {
            r.child(if can_go_prev {
                pill_button(
                    "rep-prev",
                    "‹",
                    ButtonVariant::Secondary,
                    ButtonSize::Sm,
                    palette,
                    move |_, _, cx| {
                        m_prev.update(cx, |m, cx| {
                            m.step_report_offset(-1, cx);
                        });
                    },
                )
                .w(px(30.))
                .h(px(30.))
                .rounded(px(8.))
                .into_any_element()
            } else {
                disabled_pill_button("rep-prev-disabled", "‹", ButtonSize::Sm, palette)
                    .w(px(30.))
                    .h(px(30.))
                    .rounded(px(8.))
                    .into_any_element()
            })
            .child(if can_go_next {
                pill_button(
                    "rep-next",
                    "›",
                    ButtonVariant::Secondary,
                    ButtonSize::Sm,
                    palette,
                    move |_, _, cx| {
                        m_next.update(cx, |m, cx| {
                            m.step_report_offset(1, cx);
                        });
                    },
                )
                .w(px(30.))
                .h(px(30.))
                .rounded(px(8.))
                .into_any_element()
            } else {
                disabled_pill_button("rep-next-disabled", "›", ButtonSize::Sm, palette)
                    .w(px(30.))
                    .h(px(30.))
                    .rounded(px(8.))
                    .into_any_element()
            })
        })
        .when(show_reset_today || reset_t > 0.01, |row| {
            row.child(
                div()
                    .relative()
                    .top(px((1.0 - reset_t) * -5.0))
                    .ml(px(2.0 * reset_t))
                    .when(reset_t < 0.999, |d| d.opacity(reset_t))
                    .child(
                        pill_button(
                            "rep-reset-today",
                            reset_label,
                            ButtonVariant::Secondary,
                            ButtonSize::Sm,
                            palette,
                            move |_, _, cx| {
                                m_reset.update(cx, |m, cx| m.reset_report_offset(cx));
                            },
                        )
                        .h(px(30.))
                        .rounded(px(8.)),
                    ),
            )
        });

    let header_left = h_flex()
        .items_center()
        .gap(px(10.))
        .min_w(px(0.))
        .child(
            div()
                .flex_shrink_0()
                .text_size(px(if compact_w { 16. } else { 18. }))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(palette.fg_primary)
                .child(report.date_range_label.clone()),
        )
        .when(period != ReportPeriod::All, |r| r.child(nav_arrows))
        .child(
            div()
                .truncate()
                .text_size(px(12.))
                .text_color(palette.fg_muted)
                .child(report.period_summary_subtitle.clone()),
        );

    let period_pills = segmented_pills(
        "reports-period-pills",
        &["Daily", "Weekly", "Monthly", "All"],
        period_idx,
        pill_w,
        34.0,
        palette,
        window,
        cx,
        move |idx, _, cx| {
            let next_p = match idx {
                0 => ReportPeriod::Daily,
                1 => ReportPeriod::Weekly,
                2 => ReportPeriod::Monthly,
                _ => ReportPeriod::All,
            };
            m_period.update(cx, |m, cx| m.switch_report_period(next_p, cx));
        },
    );

    let header_right = h_flex().flex_shrink_0().items_center().child(period_pills);

    // 4. KPI Strip Polish: Hero Card 1 Typographic Contrast + Animated Goal Progress Bar
    let hero_bg = if palette.is_dark {
        rgba_u8(35, 32, 29, 255)
    } else {
        rgba_u8(239, 233, 223, 255)
    };
    let hero_border = if palette.is_dark {
        rgba_u8(62, 56, 49, 255)
    } else {
        rgba_u8(210, 202, 189, 255)
    };
    let show_hero_goal_bar = period != ReportPeriod::All && report.goal_mins > 0;
    let hero_prog_t = spring(
        "rep-hero-goal-prog-sp",
        if show_hero_goal_bar {
            report.goal_progress_ratio
        } else {
            0.0_f32
        },
        Spring::new(Duration::from_millis(240)).with_damping(0.86),
        window,
        cx,
    )
    .clamp(0.0, 1.0);
    let hero_bar_fill = if report.goal_progress_ratio >= 0.999 {
        if palette.is_dark {
            rgba_u8(76, 169, 118, 255)
        } else {
            rgba_u8(45, 106, 79, 255)
        }
    } else if palette.is_dark {
        rgba_u8(214, 122, 46, 255)
    } else {
        rgba_u8(200, 109, 30, 255)
    };

    let render_kpi_card = |(cap, val, sub, is_hero): (&str, String, String, bool)| {
        v_flex()
            .when(stack_vertical, |c| c.flex_1())
            .when(!stack_vertical, |c| {
                c.flex_grow(if is_hero { 1.18 } else { 1.0 })
                    .flex_basis(px(0.))
            })
            .min_w(px(0.))
            .h(px(kpi_h))
            .p(px(if vh < 680.0 { 12. } else { 14. }))
            .rounded(px(14.))
            .bg(if is_hero { hero_bg } else { palette.bg_card })
            .border_1()
            .border_color(if is_hero { hero_border } else { palette.border })
            .justify_between()
            .child(
                h_flex()
                    .flex_shrink_0()
                    .w_full()
                    .h(px(16.))
                    .items_center()
                    .justify_between()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(12.))
                            .font_weight(if is_hero {
                                gpui::FontWeight::MEDIUM
                            } else {
                                gpui::FontWeight::NORMAL
                            })
                            .text_color(if is_hero {
                                palette.fg_primary
                            } else {
                                palette.fg_secondary
                            })
                            .child(cap.to_string()),
                    )
                    .child(
                        div()
                            .min_w(px(0.))
                            .truncate()
                            .text_size(px(11.))
                            .text_color(palette.fg_muted)
                            .child(sub),
                    ),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap(px(if is_hero && show_hero_goal_bar {
                        6.
                    } else {
                        0.
                    }))
                    .child(
                        div()
                            .text_size(px(if is_hero {
                                kpi_val_sz + 2.0
                            } else {
                                kpi_val_sz
                            }))
                            .font_weight(if is_hero {
                                gpui::FontWeight::SEMIBOLD
                            } else {
                                gpui::FontWeight::MEDIUM
                            })
                            .text_color(palette.fg_primary)
                            .child(val),
                    )
                    .when(is_hero && show_hero_goal_bar, |col| {
                        col.child(
                            h_flex()
                                .w_full()
                                .h(px(3.))
                                .rounded_full()
                                .overflow_hidden()
                                .bg(with_alpha(palette.fg_primary, 0.09))
                                .when(hero_prog_t > 0.005, |bar| {
                                    bar.child(
                                        div()
                                            .flex_grow(hero_prog_t)
                                            .flex_basis(px(0.))
                                            .h_full()
                                            .rounded_full()
                                            .bg(hero_bar_fill),
                                    )
                                })
                                .when(hero_prog_t < 0.995, |bar| {
                                    bar.child(
                                        div()
                                            .flex_grow((1.0 - hero_prog_t).max(0.001))
                                            .flex_basis(px(0.))
                                            .h_full(),
                                    )
                                }),
                        )
                    }),
            )
    };

    // 3. Chart Gridlines + Left Axis Gutter (F2: zero overlap between goal, mid, and top scale)
    let baseline_y = AXIS_LABEL_H + BAR_LABEL_GAP;
    let mid_y = baseline_y + max_bar_h * 0.5;
    let top_y = baseline_y + max_bar_h;
    let goal_y = baseline_y + goal_bottom_y;
    let mid_label = format_hours_compact(report.chart_max_mins / 2);
    let max_label = format_hours_compact(report.chart_max_mins);
    let goal_label = format!("{} goal", goal_str);
    let show_top_scale = !show_goal_line || (top_y - goal_y) >= 18.0;
    let show_mid_scale = !show_goal_line || (goal_y - mid_y).abs() >= 18.0;

    let breakdown_card = v_flex()
        .relative()
        .when(!stack_vertical, |c| c.flex_grow(0.62).flex_basis(px(0.)))
        .when(stack_vertical, |c| c.w_full())
        .min_w(px(0.))
        .min_h(px(chart_card_h))
        .h(px(chart_card_h))
        .p(px(card_pad))
        .rounded(px(14.))
        .bg(palette.bg_card)
        .border_1()
        .border_color(palette.border)
        .overflow_hidden()
        .gap(px(8.))
        .child(
            h_flex()
                .w_full()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    h_flex()
                        .items_baseline()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(if compact_w { 15. } else { 16. }))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(palette.fg_primary)
                                .child(report.chart_title.clone()),
                        )
                        .when(period == ReportPeriod::All, |r| {
                            r.child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(palette.fg_secondary)
                                    .child("Last 6 months"),
                            )
                        }),
                )
                .child(legend_row),
        )
        .child(
            div()
                .relative()
                .w_full()
                .flex_1()
                .flex()
                .items_end()
                // Bottom baseline (0m / 0h)
                .child(
                    div()
                        .absolute()
                        .left(px(AXIS_GUTTER_W))
                        .right(px(0.))
                        .bottom(px(baseline_y))
                        .h(px(1.))
                        .bg(with_alpha(palette.border, 0.85)),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(0.))
                        .w(px(AXIS_GUTTER_W - 6.0))
                        .bottom(px(baseline_y - 6.0))
                        .text_size(px(11.))
                        .text_color(palette.fg_muted)
                        .child(if report.chart_max_mins < 60 {
                            "0m"
                        } else {
                            "0h"
                        }),
                )
                // Mid horizontal gridline (50% of chart_max) when not overlapping goal
                .when(show_mid_scale, |wrap| {
                    wrap.child(
                        div()
                            .absolute()
                            .left(px(AXIS_GUTTER_W))
                            .right(px(0.))
                            .bottom(px(mid_y))
                            .h(px(1.))
                            .bg(with_alpha(palette.border, 0.45)),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(0.))
                            .w(px(AXIS_GUTTER_W - 6.0))
                            .bottom(px(mid_y - 6.0))
                            .text_size(px(11.))
                            .text_color(palette.fg_muted)
                            .child(mid_label),
                    )
                })
                // Top scale horizontal gridline (100% of chart_max)
                .when(show_top_scale, |wrap| {
                    wrap.child(
                        div()
                            .absolute()
                            .left(px(AXIS_GUTTER_W))
                            .right(px(0.))
                            .bottom(px(top_y))
                            .h(px(1.))
                            .bg(with_alpha(palette.border, 0.45)),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(0.))
                            .w(px(AXIS_GUTTER_W - 6.0))
                            .bottom(px(top_y - 6.0))
                            .truncate()
                            .text_size(px(11.))
                            .text_color(palette.fg_muted)
                            .child(max_label),
                    )
                })
                // Weekly daily goal line
                .when(show_goal_line, |wrap| {
                    wrap.child(
                        div()
                            .absolute()
                            .left(px(AXIS_GUTTER_W))
                            .right(px(0.))
                            .bottom(px(goal_y))
                            .h(px(1.))
                            .bg(with_alpha(palette.fg_muted, 0.45)),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(0.))
                            .w(px(AXIS_GUTTER_W - 6.0))
                            .bottom(px(goal_y - 6.0))
                            .truncate()
                            .text_size(px(11.))
                            .text_color(palette.fg_muted)
                            .child(goal_label),
                    )
                })
                .child(
                    div()
                        .w_full()
                        .pl(px(AXIS_GUTTER_W))
                        .flex()
                        .items_end()
                        .child(bars_row),
                ),
        )
        .when_some(other_popover, |card, pop| card.child(pop));

    let heatmap_card = v_flex()
        .when(!stack_vertical, |c| c.flex_grow(0.38).flex_basis(px(0.)))
        .when(stack_vertical, |c| c.w_full())
        .min_w(px(0.))
        .min_h(px(heat_card_h))
        .h(px(heat_card_h))
        .p(px(card_pad))
        .rounded(px(14.))
        .bg(palette.bg_card)
        .border_1()
        .border_color(palette.border)
        .overflow_hidden()
        .gap(px(8.))
        .child(if wrap_heat_legend {
            v_flex()
                .flex_shrink_0()
                .w_full()
                .gap(px(4.))
                .child(
                    h_flex()
                        .w_full()
                        .items_baseline()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_size(px(if compact_w { 15. } else { 16. }))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(palette.fg_primary)
                                .child("Activity"),
                        )
                        .child(
                            div()
                                .min_w(px(0.))
                                .truncate()
                                .text_size(px(11.))
                                .text_color(palette.fg_muted)
                                .child(heat_subtitle),
                        ),
                )
                .child(heat_legend)
                .into_any_element()
        } else {
            h_flex()
                .flex_shrink_0()
                .w_full()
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
                                .text_size(px(if compact_w { 15. } else { 16. }))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(palette.fg_primary)
                                .child("Activity"),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(11.))
                                .text_color(palette.fg_muted)
                                .child(heat_subtitle),
                        ),
                )
                .child(heat_legend)
                .into_any_element()
        })
        .child(
            v_flex()
                .flex_1()
                .min_h(px(0.))
                .w_full()
                .gap(px(4.))
                .child(heat_month_row)
                .child(heat_cols),
        );

    let cat_count = report.cat_stats.len();
    let category_card = v_flex()
        .when(!stack_vertical, |c| {
            c.flex_1().min_h(px(bottom_card_h)).h(px(bottom_card_h))
        })
        .when(stack_vertical, |c| c.w_full())
        .min_w(px(0.))
        .p(px(card_pad))
        .rounded(px(14.))
        .bg(palette.bg_card)
        .border_1()
        .border_color(palette.border)
        .overflow_hidden()
        .gap(px(8.))
        .child(
            h_flex()
                .flex_shrink_0()
                .w_full()
                .items_baseline()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(if compact_w { 15. } else { 16. }))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(palette.fg_primary)
                        .child("By category"),
                )
                .when(cat_count > 0, |hdr| {
                    hdr.child(div().text_size(px(11.)).text_color(palette.fg_muted).child(
                        if cat_count == 1 {
                            "1 category".to_string()
                        } else {
                            format!("{} categories", cat_count)
                        },
                    ))
                }),
        )
        .when(total_cat_mins > 0, |c| c.child(cat_bar))
        .child(if report.cat_stats.is_empty() {
            div()
                .flex_1()
                .flex()
                .items_center()
                .text_size(px(12.5))
                .text_color(palette.fg_muted)
                .child("Complete a focus session to see category breakdown")
                .into_any_element()
        } else {
            let has_cat_overflow = report.cat_stats.len() > 4;
            with_scroll_fade_masks(
                cat_col.pb(px(if has_cat_overflow { 16. } else { 0. })),
                has_cat_overflow,
                has_cat_overflow,
                palette.bg_card,
                12.0,
                22.0,
            )
            .flex_1()
            .min_h(px(0.))
            .into_any_element()
        });

    let recent_card = v_flex()
        .when(!stack_vertical, |c| {
            c.flex_1().min_h(px(bottom_card_h)).h(px(bottom_card_h))
        })
        .when(stack_vertical, |c| c.w_full())
        .min_w(px(0.))
        .p(px(card_pad))
        .rounded(px(14.))
        .bg(palette.bg_card)
        .border_1()
        .border_color(palette.border)
        .overflow_hidden()
        .gap(px(8.))
        .child(
            h_flex()
                .flex_shrink_0()
                .w_full()
                .items_baseline()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(if compact_w { 15. } else { 16. }))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(palette.fg_primary)
                        .child(if period == ReportPeriod::Daily && offset == 0 {
                            "Today's sessions"
                        } else if offset < 0 {
                            "Sessions"
                        } else {
                            "Recent sessions"
                        }),
                )
                .when(report.sessions_count > 0, |hdr| {
                    hdr.child(
                        div()
                            .truncate()
                            .text_size(px(11.))
                            .text_color(palette.fg_muted)
                            .child(if report.sessions_count > 50 {
                                format!("Latest 50 of {}", report.sessions_count_text)
                            } else if report.sessions_count == 1 {
                                "1 logged".to_string()
                            } else {
                                format!("{} logged", report.sessions_count_text)
                            }),
                    )
                }),
        )
        .child(if report.recent_sessions.is_empty() {
            div()
                .flex_1()
                .flex()
                .items_center()
                .text_size(px(12.5))
                .text_color(palette.fg_muted)
                .child("No sessions logged yet")
                .into_any_element()
        } else {
            let has_rec_overflow = report.recent_sessions.len() > 4;
            with_scroll_fade_masks(
                recent_col.pb(px(if has_rec_overflow { 16. } else { 0. })),
                has_rec_overflow,
                has_rec_overflow,
                palette.bg_card,
                12.0,
                22.0,
            )
            .flex_1()
            .min_h(px(0.))
            .into_any_element()
        });

    let active_tip = hover_cell.as_deref().or(hover_bar.as_deref());
    let has_hover_data = active_tip.is_some();
    let display_hover: Option<(String, String, Option<String>)> = if let Some(tip) = active_tip {
        let (prim, ctx) = parse_cursor_follow_tip(tip);
        let next = (prim, ctx, hover_color.clone());
        model.update(cx, |m, _| {
            m.report_last_hover = Some(next.clone());
        });
        Some(next)
    } else {
        last_hover
    };

    let pad_x_ws = if compact_w { 20.0_f32 } else { 28.0_f32 };
    let origin_x = ws_origin.map(|p| f32::from(p.x)).unwrap_or(0.0);
    let origin_y = ws_origin.map(|p| f32::from(p.y)).unwrap_or(0.0);
    let content_w = (vw - pad_x_ws * 2.0).max(260.0);
    let content_h = (vh - 88.0).max(220.0);

    let (est_pill_w, flip_left) = if let Some((ref prim_val, ref ctx_lbl, _)) = display_hover {
        let chars = prim_val.chars().count() + ctx_lbl.chars().count();
        let w = (38.0 + (chars as f32) * 7.2).clamp(112.0, 228.0);
        let flip = cursor_pos.is_some_and(|(tx, _)| tx + 15.0 + w > content_w - 8.0);
        (w, flip)
    } else {
        (160.0_f32, false)
    };

    let (fx, fy) = if let Some((tx, ty)) = cursor_pos {
        let dest_x = if flip_left {
            (tx - est_pill_w - 12.0).max(8.0)
        } else {
            (tx + 15.0).max(8.0)
        };
        let dest_y = (ty + 15.0).clamp(8.0, (content_h - 46.0).max(8.0));
        let (cur_x, cur_y) = follow_pos;
        let nx = cur_x + (dest_x - cur_x) * 0.24;
        let ny = cur_y + (dest_y - cur_y) * 0.24;
        let dist = (dest_x - nx).abs() + (dest_y - ny).abs();
        let (final_x, final_y) = if dist > 0.5 {
            window.request_animation_frame();
            (nx, ny)
        } else {
            (dest_x, dest_y)
        };
        model.update(cx, |m, _| {
            m.report_follow_pos = (final_x, final_y);
        });
        (final_x, final_y)
    } else {
        follow_pos
    };

    let pop_t = spring(
        "reports-cursor-follow-pop",
        if has_hover_data && cursor_pos.is_some() {
            1.0_f32
        } else {
            0.0_f32
        },
        Spring::new(Duration::from_millis(220)).with_damping(0.76),
        window,
        cx,
    )
    .clamp(0.0, 1.0);

    let m_cursor = model.clone();

    div()
        .relative()
        .w_full()
        .flex_1()
        .overflow_hidden()
        .child(
            v_flex()
                .id("reports-scroll-root")
                .size_full()
                .gap(px(gap))
                .overflow_y_scroll()
                .track_scroll(&scroll_handle)
                .on_mouse_move(move |ev: &MouseMoveEvent, _, cx| {
                    let lx = f32::from(ev.position.x) - origin_x - pad_x_ws;
                    let ly = f32::from(ev.position.y) - origin_y - 68.0;
                    m_cursor.update(cx, |m, cx| m.set_report_cursor_pos(lx, ly, cx));
                })
                // 1. Asymmetric Header Bar
                .child(if wrap_nav_row {
                    v_flex()
                        .w_full()
                        .gap(px(8.))
                        .child(header_left)
                        .child(h_flex().w_full().justify_end().child(header_right))
                        .into_any_element()
                } else {
                    h_flex()
                        .w_full()
                        .h(px(42.))
                        .items_center()
                        .justify_between()
                        .gap(px(12.))
                        .child(header_left)
                        .child(header_right)
                        .into_any_element()
                })
                // 2. 4 KPI Stat Cards (2x2 when <900px) + All-time date range line
                .child(if stack_vertical {
                    let [k0, k1, k2, k3] = kpis;
                    v_flex()
                        .w_full()
                        .gap(px(gap))
                        .child(
                            h_flex()
                                .w_full()
                                .gap(px(gap))
                                .child(render_kpi_card(k0))
                                .child(render_kpi_card(k1)),
                        )
                        .child(
                            h_flex()
                                .w_full()
                                .gap(px(gap))
                                .child(render_kpi_card(k2))
                                .child(render_kpi_card(k3)),
                        )
                        .into_any_element()
                } else {
                    h_flex()
                        .w_full()
                        .gap(px(gap))
                        .children(kpis.into_iter().map(render_kpi_card))
                        .into_any_element()
                })
                .when_some(report.all_time_range_text.clone(), |col, range_txt| {
                    col.child(
                        div()
                            .w_full()
                            .px(px(2.))
                            .text_size(px(11.))
                            .text_color(palette.fg_secondary)
                            .child(range_txt),
                    )
                })
                // 3. Trackless BreakdownCard + Activity HeatmapCard
                .child(if stack_vertical {
                    v_flex()
                        .w_full()
                        .gap(px(gap))
                        .child(breakdown_card)
                        .child(heatmap_card)
                        .into_any_element()
                } else {
                    h_flex()
                        .w_full()
                        .gap(px(gap))
                        .child(breakdown_card)
                        .child(heatmap_card)
                        .into_any_element()
                })
                // 4. CategoryCard + RecentCard
                .child(if stack_vertical {
                    v_flex()
                        .w_full()
                        .gap(px(gap))
                        .child(category_card)
                        .child(recent_card)
                        .into_any_element()
                } else {
                    h_flex()
                        .w_full()
                        .gap(px(gap))
                        .child(category_card)
                        .child(recent_card)
                        .into_any_element()
                }),
        )
        .when(has_scroll_overflow, |wrap| {
            let thumb_top = 8.0 + scroll_frac * 64.0;
            wrap.child(
                div()
                    .absolute()
                    .top(px(thumb_top))
                    .right(px(2.))
                    .w(px(4.))
                    .h(px(44.))
                    .rounded_full()
                    .bg(with_alpha(palette.fg_muted, 0.45)),
            )
        })
        .when(show_bottom_scroll_fade, |wrap| {
            wrap.child(
                div()
                    .absolute()
                    .bottom(px(0.))
                    .left(px(0.))
                    .right(px(0.))
                    .h(px(28.))
                    .bg(linear_gradient(
                        180.0,
                        linear_color_stop(with_alpha(palette.bg_background, 0.0), 0.0),
                        linear_color_stop(palette.bg_background, 1.0),
                    )),
            )
        })
        .when(pop_t > 0.02, |wrap| {
            if let Some((prim_val, ctx_lbl, col_hex)) = display_hover {
                let dot_col = col_hex
                    .as_deref()
                    .map(resolve_cat_color)
                    .unwrap_or(palette.primary);
                wrap.child(
                    liquid_glass_card(palette, 10.0)
                        .absolute()
                        .left(px(fx))
                        .top(px(fy + (1.0 - pop_t) * 6.0))
                        .px(px(11.))
                        .py(px(7.))
                        .when(pop_t < 0.999, |d| d.opacity(pop_t))
                        .child(
                            h_flex()
                                .items_center()
                                .gap(px(7.))
                                .when(!flip_left, |row| {
                                    row.child(
                                        div()
                                            .w(px(7.))
                                            .h(px(7.))
                                            .flex_shrink_0()
                                            .rounded_full()
                                            .bg(dot_col),
                                    )
                                })
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(palette.fg_primary)
                                        .child(prim_val),
                                )
                                .when(!ctx_lbl.is_empty(), |row| {
                                    row.child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(palette.fg_secondary)
                                            .child(ctx_lbl),
                                    )
                                })
                                .when(flip_left, |row| {
                                    row.child(
                                        div()
                                            .w(px(7.))
                                            .h(px(7.))
                                            .flex_shrink_0()
                                            .rounded_full()
                                            .bg(dot_col),
                                    )
                                }),
                        ),
                )
            } else {
                wrap
            }
        })
}
