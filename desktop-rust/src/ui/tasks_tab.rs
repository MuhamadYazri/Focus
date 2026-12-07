use std::time::Duration;

use gpui::{
    div, linear_color_stop, linear_gradient, prelude::FluentBuilder as _, px, App, AppContext,
    Entity, InteractiveElement, IntoElement, MouseButton, ParentElement, ScrollHandle,
    SharedString, StatefulInteractiveElement, Styled, Window,
};
use gpui_base::{
    h_flex, input::InputState, spring, transition, v_flex, Easing, Input, Spring, Transition,
};

use crate::data::models::SubtaskItem;
use crate::ui::components::{
    apple_checkbox, mix_rgb, pill_button, with_scroll_fade_masks, ButtonSize, ButtonVariant,
};
use crate::ui::icons::{lucide_icon, LucideIcon};
use crate::ui::model::FocusModel;
use crate::ui::state::{
    ensure_contrast_hsla, is_task_pinned, ActiveModal, CachedTaskRow, ConfirmAction,
    TaskViewFilter, GENERAL_CATEGORY_HEX,
};
use crate::ui::theme::{rgba_u8, with_alpha, FocusPalette};

pub struct TasksInputs {
    pub new_task: Entity<InputState>,
    pub new_project: Entity<InputState>,
    pub new_subtask: Entity<InputState>,
    pub queue_scroll: ScrollHandle,
}

impl TasksInputs {
    pub fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            new_task: cx.new(|cx| InputState::new(window, cx).placeholder("Add task")),
            new_project: cx.new(|cx| InputState::new(window, cx).placeholder("Project name")),
            new_subtask: cx.new(|cx| InputState::new(window, cx).placeholder("Add subtask")),
            queue_scroll: ScrollHandle::new(),
        }
    }
}

pub fn render_tasks_tab(
    model: Entity<FocusModel>,
    inputs: &TasksInputs,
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
    let compact_w = viewport.width < px(960.);
    let compact_h = viewport.height < px(660.);
    let gap = if compact_w { 12.0_f32 } else { 16.0_f32 };
    let side_w = if compact_w { 200.0_f32 } else { 240.0_f32 };
    let insp_w = if compact_w { 280.0_f32 } else { 356.0_f32 };
    let q_pad = if compact_w { 16.0_f32 } else { 20.0_f32 };

    let (
        view,
        active_projects,
        tasks_snapshot,
        cur_filter,
        is_adding_proj,
        selected_id,
        custom_dur_open_for,
        hovered_task_id,
        last_pinned_toggled_at,
    ) = model.update(cx, |m, _| {
        let view = m.get_or_build_tasks_view();
        let projects: Vec<(String, String, String)> = m
            .cached_projects
            .iter()
            .filter(|p| !p.is_deleted)
            .map(|p| (p.id.clone(), p.name.clone(), p.color.clone()))
            .collect();
        (
            view,
            projects,
            std::sync::Arc::clone(&m.cached_tasks),
            m.task_view_filter,
            m.is_adding_project,
            m.selected_task_id.clone(),
            m.custom_task_dur_open_for.clone(),
            m.hovered_task_id.clone(),
            m.last_pinned_toggled_at.clone(),
        )
    });

    // =========================================================================
    // Column 1: SidebarCard (Views + Projects, 16px card radius, 32px rows)
    // =========================================================================
    let mut sidebar = v_flex()
        .w(px(side_w))
        .h_full()
        .p(px(16.))
        .rounded(px(16.))
        .bg(palette.bg_card)
        .border_1()
        .border_color(palette.border)
        .gap(px(4.));

    let views = [
        ("Today", TaskViewFilter::Today, view.today_count),
        ("Planned", TaskViewFilter::Planned, view.planned_count),
        ("Completed", TaskViewFilter::Completed, view.completed_count),
        ("All", TaskViewFilter::All, view.all_count),
    ];
    for (idx, (lbl, flt, cnt)) in views.into_iter().enumerate() {
        let is_sel = cur_filter == flt;
        let m_click = model.clone();
        let hov_state = window.use_keyed_state(
            gpui::ElementId::named_usize("tasks-view-hov-st", idx),
            cx,
            |_, _| false,
        );
        let is_hov = *hov_state.read(cx);
        let sel_t = spring(
            gpui::ElementId::named_usize("tasks-view-sel-sp", idx),
            if is_sel { 1.0_f32 } else { 0.0_f32 },
            Spring::new(Duration::from_millis(180)).with_damping(0.88),
            window,
            cx,
        )
        .clamp(0.0, 1.0);
        let hov_t = spring(
            gpui::ElementId::named_usize("tasks-view-hov-sp", idx),
            if is_hov && !is_sel { 1.0_f32 } else { 0.0_f32 },
            Spring::new(Duration::from_millis(160)).with_damping(0.88),
            window,
            cx,
        )
        .clamp(0.0, 1.0);
        let base_bg = with_alpha(palette.bg_muted, hov_t);
        let row_bg = mix_rgb(base_bg, palette.primary, sel_t);
        let lbl_col = mix_rgb(palette.fg_primary, palette.primary_fg, sel_t);
        let cnt_col = mix_rgb(
            palette.fg_muted,
            with_alpha(palette.primary_fg, 0.72),
            sel_t,
        );
        sidebar = sidebar.child(
            h_flex()
                .id(gpui::ElementId::named_usize("tasks-view", idx))
                .w_full()
                .h(px(32.))
                .px(px(12.))
                .rounded(px(8.))
                .items_center()
                .justify_between()
                .cursor_pointer()
                .bg(row_bg)
                .active(|s| s.opacity(0.80))
                .on_hover(move |hov, _, cx| {
                    hov_state.update(cx, |v, cx| {
                        if *v != *hov {
                            *v = *hov;
                            cx.notify();
                        }
                    });
                })
                .on_click(move |_, _, cx| {
                    m_click.update(cx, |m, cx| {
                        m.task_view_filter = flt;
                        cx.notify();
                    });
                })
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(gpui::FontWeight::NORMAL)
                        .text_color(lbl_col)
                        .child(lbl),
                )
                .child(
                    div()
                        .w(px(22.))
                        .h(px(20.))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.))
                        .text_color(cnt_col)
                        .child(cnt.to_string()),
                ),
        );
    }

    let m_add_proj_toggle = model.clone();
    sidebar = sidebar
        .child(div().w_full().h(px(1.)).my(px(12.)).bg(palette.border))
        .child(
            h_flex()
                .w_full()
                .px(px(12.))
                .pb(px(4.))
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(palette.fg_muted)
                        .child("Projects"),
                )
                .child(
                    div()
                        .id("tasks-toggle-add-project")
                        .w(px(22.))
                        .h(px(22.))
                        .flex_shrink_0()
                        .rounded(px(4.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .text_size(px(15.))
                        .text_color(palette.fg_secondary)
                        .hover(|s| s.bg(palette.bg_muted).text_color(palette.fg_primary))
                        .active(|s| s.opacity(0.76))
                        .on_click(move |_, _, cx| {
                            m_add_proj_toggle.update(cx, |m, cx| {
                                m.is_adding_project = !m.is_adding_project;
                                cx.notify();
                            });
                        })
                        .child(lucide_icon(
                            if is_adding_proj {
                                LucideIcon::Minus
                            } else {
                                LucideIcon::Plus
                            },
                            13.0,
                            palette.fg_secondary,
                        )),
                ),
        );

    let add_proj_t = spring(
        "tasks-add-proj-open",
        if is_adding_proj { 1.0_f32 } else { 0.0_f32 },
        Spring::new(Duration::from_millis(200)).with_damping(0.88),
        window,
        cx,
    )
    .clamp(0.0, 1.0);
    if add_proj_t > 0.01 {
        let proj_input = inputs.new_project.clone();
        let m_add_proj = model.clone();
        sidebar = sidebar.child(
            div()
                .w_full()
                .h(px(40.0 * add_proj_t))
                .when(add_proj_t < 0.999, |d| d.opacity(add_proj_t))
                .overflow_hidden()
                .child(
                    h_flex()
                        .w_full()
                        .h(px(32.))
                        .gap(px(6.))
                        .items_center()
                        .child(
                            div()
                                .flex_1()
                                .h(px(32.))
                                .px(px(10.))
                                .rounded(px(6.))
                                .bg(palette.bg_background)
                                .border_1()
                                .border_color(palette.border)
                                .flex()
                                .items_center()
                                .text_size(px(12.))
                                .text_color(palette.fg_primary)
                                .child(Input::new(&inputs.new_project)),
                        )
                        .child(
                            pill_button(
                                "tasks-commit-proj",
                                "Add",
                                ButtonVariant::Primary,
                                ButtonSize::Sm,
                                palette,
                                move |_, win, cx| {
                                    let name = proj_input.read(cx).value().to_string();
                                    if !name.trim().is_empty() {
                                        proj_input.update(cx, |s, cx| s.set_value("", win, cx));
                                        m_add_proj.update(cx, |m, cx| m.add_project(name, cx));
                                    }
                                },
                            )
                            .h(px(32.))
                            .px(px(10.)),
                        ),
                ),
        );
    }

    let card_bg_rgb = if palette.is_dark {
        (26_u8, 26_u8, 26_u8)
    } else {
        (250_u8, 250_u8, 250_u8)
    };
    let mut proj_scroll = v_flex()
        .id("tasks-projects-scroll")
        .w_full()
        .flex_1()
        .min_h(px(0.))
        .overflow_y_scroll()
        .gap(px(0.));
    for (p_idx, (pid, pname, phex)) in active_projects.iter().enumerate() {
        let is_sel = cur_filter == TaskViewFilter::Project(p_idx);
        let cnt = view
            .project_counts
            .iter()
            .find(|(id, _)| id == pid)
            .map(|(_, c)| *c)
            .unwrap_or(0);
        let m_pclick = model.clone();
        let m_pdel = model.clone();
        let pid_del = pid.clone();
        let pname_del = pname.clone();
        let p_hov_state = window.use_keyed_state(
            SharedString::from(format!("tasks-proj-hov-st-{}", pid)),
            cx,
            |_, _| false,
        );
        let is_p_hov = *p_hov_state.read(cx);
        let p_sel_t = spring(
            SharedString::from(format!("tasks-proj-sel-sp-{}", pid)),
            if is_sel { 1.0_f32 } else { 0.0_f32 },
            Spring::new(Duration::from_millis(180)).with_damping(0.88),
            window,
            cx,
        )
        .clamp(0.0, 1.0);
        let p_hov_t = spring(
            SharedString::from(format!("tasks-proj-hov-sp-{}", pid)),
            if is_p_hov && !is_sel {
                1.0_f32
            } else {
                0.0_f32
            },
            Spring::new(Duration::from_millis(160)).with_damping(0.88),
            window,
            cx,
        )
        .clamp(0.0, 1.0);
        let base_dot = ensure_contrast_hsla(phex, card_bg_rgb, 3.0, palette.is_dark);
        let dot_col = mix_rgb(base_dot, palette.primary_fg, p_sel_t);
        let base_p_bg = with_alpha(palette.bg_muted, p_hov_t);
        let p_row_bg = mix_rgb(base_p_bg, palette.primary, p_sel_t);
        let p_lbl_col = mix_rgb(palette.fg_primary, palette.primary_fg, p_sel_t);
        let p_cnt_col = mix_rgb(
            palette.fg_muted,
            with_alpha(palette.primary_fg, 0.72),
            p_sel_t,
        );
        let del_icon_col = mix_rgb(
            palette.fg_muted,
            with_alpha(palette.primary_fg, 0.85),
            p_sel_t,
        );
        proj_scroll = proj_scroll.child(
            h_flex()
                .id(SharedString::from(format!("tasks-proj-{}", pid)))
                .w_full()
                .h(px(32.))
                .flex_shrink_0()
                .px(px(12.))
                .rounded(px(8.))
                .items_center()
                .justify_between()
                .gap(px(8.))
                .cursor_pointer()
                .bg(p_row_bg)
                .active(|s| s.opacity(0.80))
                .on_hover(move |hov, _, cx| {
                    p_hov_state.update(cx, |v, cx| {
                        if *v != *hov {
                            *v = *hov;
                            cx.notify();
                        }
                    });
                })
                .on_click(move |_, _, cx| {
                    m_pclick.update(cx, |m, cx| {
                        m.task_view_filter = TaskViewFilter::Project(p_idx);
                        cx.notify();
                    });
                })
                .child(
                    h_flex()
                        .flex_1()
                        .min_w(px(0.))
                        .gap(px(8.))
                        .items_center()
                        .child(
                            div()
                                .w(px(8.))
                                .h(px(8.))
                                .flex_shrink_0()
                                .rounded_full()
                                .bg(dot_col),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .truncate()
                                .text_size(px(13.))
                                .font_weight(gpui::FontWeight::NORMAL)
                                .text_color(p_lbl_col)
                                .child(pname.clone()),
                        ),
                )
                .child(
                    h_flex()
                        .items_center()
                        .gap(px(4.))
                        .flex_shrink_0()
                        .when(is_p_hov, |row| {
                            row.child(
                                div()
                                    .id(SharedString::from(format!("tasks-proj-del-{}", pid_del)))
                                    .w(px(20.))
                                    .h(px(20.))
                                    .rounded(px(5.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(|s| {
                                        s.bg(with_alpha(
                                            if is_sel {
                                                palette.primary_fg
                                            } else {
                                                palette.destructive
                                            },
                                            0.16,
                                        ))
                                    })
                                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .on_click(move |_, _, cx| {
                                        cx.stop_propagation();
                                        let del_id = pid_del.clone();
                                        let del_name = pname_del.clone();
                                        m_pdel.update(cx, |m, cx| {
                                            m.active_modal = Some(ActiveModal::Confirmation {
                                                title: "Delete category".to_string(),
                                                message: format!(
                                                    "Delete category \"{}\"? Tasks in this category will move to General.",
                                                    del_name
                                                ),
                                                confirm_label: "Delete".to_string(),
                                                destructive: true,
                                                action: ConfirmAction::DeleteProject(del_id),
                                            });
                                            cx.notify();
                                        });
                                    })
                                    .child(lucide_icon(LucideIcon::Trash2, 12.0, del_icon_col)),
                            )
                        })
                        .child(
                            div()
                                .w(px(22.))
                                .h(px(20.))
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(12.))
                                .text_color(p_cnt_col)
                                .child(cnt.to_string()),
                        ),
                ),
        );
    }
    let has_proj_overflow = active_projects.len() > 6;
    sidebar = sidebar.child(
        with_scroll_fade_masks(
            proj_scroll.pb(px(if has_proj_overflow { 16. } else { 2. })),
            has_proj_overflow,
            has_proj_overflow,
            palette.bg_card,
            14.0,
            24.0,
        )
        .flex_1()
        .min_h(px(0.)),
    );

    // =========================================================================
    // Column 2: QueueCard (8px Add task bar + 10px Task rows + Empty state)
    // =========================================================================
    let task_input_ent = inputs.new_task.clone();
    let m_add_task = model.clone();
    let row_bg_inactive = if palette.is_dark {
        palette.bg_muted
    } else {
        rgba_u8(255, 255, 255, 255) // #FFFFFF
    };

    let has_pinned = !view.pinned_rows.is_empty();
    let has_unpinned = !view.unpinned_rows.is_empty();
    let pin_hdr_t = transition(
        "pinned-group-header",
        if has_pinned { 1.0_f32 } else { 0.0_f32 },
        Transition::new(Duration::from_millis(220)).easing(Easing::EaseOut),
        window,
        cx,
    );

    let mut queue_rows = v_flex().w_full().gap(px(6.));
    let pin_hdr_clamped = pin_hdr_t.clamp(0.0, 1.0);
    if pin_hdr_t > 0.01 {
        queue_rows = queue_rows.child(
            h_flex()
                .w_full()
                .h(px(22. * pin_hdr_clamped))
                .px(px(4.))
                .gap(px(6.))
                .items_center()
                .overflow_hidden()
                .when(pin_hdr_clamped < 0.999, |d| d.opacity(pin_hdr_clamped))
                .child(lucide_icon(LucideIcon::Pin, 11.5, palette.fg_muted))
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(palette.fg_muted)
                        .child("Pinned"),
                ),
        );
    }

    let row_h = if compact_h { 56.0_f32 } else { 62.0_f32 };
    let row_stride = row_h + 6.0;
    let total_queue_count = view.pinned_rows.len() + view.unpinned_rows.len();
    let use_windowing = total_queue_count > 40;
    let scroll_top_px: f32 = (-inputs.queue_scroll.offset().y).max(px(0.)).into();
    let vh_px: f32 = viewport.height.into();
    let overscan_px = row_stride * 8.0;
    let vis_min_y = (scroll_top_px - overscan_px).max(0.0);
    let vis_max_y = scroll_top_px + vh_px + overscan_px;
    let mut cursor_y: f32 = if pin_hdr_t > 0.01 {
        22.0 * pin_hdr_clamped + 6.0
    } else {
        0.0
    };

    let ordered_groups: [(bool, &[CachedTaskRow]); 2] =
        [(true, &view.pinned_rows), (false, &view.unpinned_rows)];
    for (group_pinned, rows) in ordered_groups {
        if !group_pinned && has_pinned && has_unpinned {
            queue_rows = queue_rows.child(
                h_flex()
                    .w_full()
                    .h(px(22.))
                    .mt(px(4.))
                    .px(px(4.))
                    .items_center()
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(palette.fg_muted)
                            .child("Tasks"),
                    ),
            );
            cursor_y += 32.0;
        }

        let mut skipped_count = 0usize;
        for row in rows {
            let row_top = cursor_y;
            let row_bot = row_top + row_h;
            cursor_y += row_stride;

            let is_sel = selected_id.as_deref() == Some(row.id.as_str());
            let is_hovered = hovered_task_id.as_deref() == Some(row.id.as_str());
            let is_gliding =
                last_pinned_toggled_at
                    .as_ref()
                    .is_some_and(|(last_id, toggled_at)| {
                        last_id == &row.id && toggled_at.elapsed() < Duration::from_millis(360)
                    });
            if use_windowing
                && !is_sel
                && !is_hovered
                && !is_gliding
                && (row_bot < vis_min_y || row_top > vis_max_y)
            {
                skipped_count += 1;
                continue;
            }
            if skipped_count > 0 {
                let spacer_h = skipped_count as f32 * row_stride - 6.0;
                queue_rows = queue_rows.child(div().w_full().h(px(spacer_h)).flex_shrink_0());
                skipped_count = 0;
            }

            let tid = row.id.clone();
            let tid_chk = row.id.clone();
            let tid_hov = row.id.clone();
            let tid_pin = row.id.clone();
            let completed = row.completed;
            let row_sel_t = spring(
                row.sel_sp_id.clone(),
                if is_sel { 1.0_f32 } else { 0.0_f32 },
                Spring::new(Duration::from_millis(180)).with_damping(0.88),
                window,
                cx,
            )
            .clamp(0.0, 1.0);
            let row_hov_t = spring(
                row.hov_sp_id.clone(),
                if is_hovered && !is_sel {
                    1.0_f32
                } else {
                    0.0_f32
                },
                Spring::new(Duration::from_millis(160)).with_damping(0.88),
                window,
                cx,
            )
            .clamp(0.0, 1.0);
            let row_done_t = spring(
                row.done_sp_id.clone(),
                if completed { 1.0_f32 } else { 0.0_f32 },
                Spring::new(Duration::from_millis(200)).with_damping(0.88),
                window,
                cx,
            )
            .clamp(0.0, 1.0);

            let base_dot_col = if palette.is_dark {
                row.dot_dark
            } else {
                row.dot_light
            }
            .unwrap_or(palette.fg_muted);
            let dot_color = mix_rgb(base_dot_col, palette.primary_fg, row_sel_t);
            let unhovered_bg = mix_rgb(row_bg_inactive, palette.bg_background, row_hov_t);
            let row_bg = mix_rgb(unhovered_bg, palette.primary, row_sel_t);
            let row_border = mix_rgb(palette.border, palette.primary, row_sel_t);
            let unselected_title_fg = mix_rgb(palette.fg_primary, palette.fg_muted, row_done_t);
            let title_fg = mix_rgb(unselected_title_fg, palette.primary_fg, row_sel_t);
            let meta_fg = mix_rgb(
                palette.fg_secondary,
                with_alpha(palette.primary_fg, 0.72),
                row_sel_t,
            );
            let dur_fg = mix_rgb(palette.fg_secondary, palette.primary_fg, row_sel_t);

            let glide_t = match &last_pinned_toggled_at {
                Some((last_id, toggled_at)) if last_id == &row.id => {
                    let raw = (toggled_at.elapsed().as_secs_f32() / 0.32).clamp(0.0, 1.0);
                    if raw < 1.0 {
                        window.request_animation_frame();
                    }
                    1.0 - (1.0 - raw).powi(3)
                }
                _ => 1.0_f32,
            };
            let glide_dy = (if group_pinned { 18.0_f32 } else { -18.0_f32 }) * (1.0 - glide_t);
            let show_trigger = group_pinned || is_hovered || is_sel;
            let trigger_t = transition(
                row.pin_trig_id.clone(),
                if show_trigger { 1.0_f32 } else { 0.0_f32 },
                Transition::new(Duration::from_millis(160)).easing(Easing::EaseOut),
                window,
                cx,
            );

            let m_sel = model.clone();
            let m_chk = model.clone();
            let m_hov = model.clone();
            let m_pin = model.clone();
            let pin_icon = if group_pinned && is_hovered {
                LucideIcon::PinOff
            } else {
                LucideIcon::Pin
            };
            let base_pin_fg = if group_pinned {
                palette.fg_primary
            } else {
                palette.fg_secondary
            };
            let pin_fg = mix_rgb(base_pin_fg, palette.primary_fg, row_sel_t);
            let pin_hover_bg = if is_sel {
                with_alpha(palette.primary_fg, 0.16)
            } else {
                palette.bg_muted
            };

            queue_rows = queue_rows.child(
                div()
                    .id(row.row_id.clone())
                    .relative()
                    .when(glide_dy.abs() > 0.05, |d| d.top(px(glide_dy)))
                    .when(glide_t < 0.999, |d| d.opacity(0.45 + 0.55 * glide_t))
                    .w_full()
                    .h(px(row_h))
                    .flex_shrink_0()
                    .px(px(16.))
                    .rounded(px(10.))
                    .bg(row_bg)
                    .border_1()
                    .border_color(row_border)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .cursor_pointer()
                    .active(|s| s.opacity(0.88))
                    .on_hover(move |hovered, _, cx| {
                        m_hov.update(cx, |m, cx| {
                            if *hovered {
                                if m.hovered_task_id.as_deref() != Some(tid_hov.as_str()) {
                                    m.hovered_task_id = Some(tid_hov.clone());
                                    cx.notify();
                                }
                            } else if m.hovered_task_id.as_deref() == Some(tid_hov.as_str()) {
                                m.hovered_task_id = None;
                                cx.notify();
                            }
                        });
                    })
                    .on_click(move |_, _, cx| {
                        m_sel.update(cx, |m, cx| {
                            if m.selected_task_id.as_deref() == Some(tid.as_str()) {
                                m.selected_task_id = None;
                            } else {
                                m.selected_task_id = Some(tid.clone());
                            }
                            cx.notify();
                        });
                    })
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w(px(0.))
                            .items_center()
                            .gap(px(12.))
                            .child(apple_checkbox(
                                row.chk_id.clone(),
                                completed,
                                palette,
                                move |next, _, _, cx| {
                                    m_chk.update(cx, |m, cx| {
                                        m.toggle_task_completed(&tid_chk, next, cx);
                                    });
                                },
                            ))
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .gap(px(3.))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(if compact_w { 14. } else { 15. }))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(title_fg)
                                            .child(row.title.clone()),
                                    )
                                    .child(
                                        h_flex()
                                            .gap(px(6.))
                                            .items_center()
                                            .child(
                                                div()
                                                    .w(px(6.))
                                                    .h(px(6.))
                                                    .flex_shrink_0()
                                                    .rounded_full()
                                                    .bg(dot_color),
                                            )
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(px(12.))
                                                    .text_color(meta_fg)
                                                    .child(row.meta_text.clone()),
                                            ),
                                    ),
                            ),
                    )
                    .child(
                        h_flex()
                            .flex_shrink_0()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(dur_fg)
                                    .child(row.dur_label.clone()),
                            )
                            .when(!completed, |r| {
                                let m_play = model.clone();
                                let tid_play = tid_pin.clone();
                                let play_id = SharedString::from(format!("tasks-play-{}", row.id));
                                r.child(
                                    div()
                                        .id(play_id)
                                        .w(px(30.))
                                        .h(px(30.))
                                        .flex_shrink_0()
                                        .rounded(px(8.))
                                        .border_1()
                                        .border_color(if is_sel {
                                            with_alpha(palette.primary_fg, 0.25)
                                        } else {
                                            palette.border
                                        })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .hover(move |s| s.bg(pin_hover_bg))
                                        .active(|s| s.opacity(0.75))
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation();
                                        })
                                        .on_click(move |_, _, cx| {
                                            m_play.update(cx, |m, cx| {
                                                if let Some(tk) = m
                                                    .cached_tasks
                                                    .iter()
                                                    .find(|t| t.id == tid_play && !t.is_deleted)
                                                    .cloned()
                                                {
                                                    m.start_task(tk, cx);
                                                }
                                            });
                                        })
                                        .child(lucide_icon(
                                            LucideIcon::Play,
                                            12.0,
                                            if is_sel {
                                                palette.primary_fg
                                            } else {
                                                palette.fg_secondary
                                            },
                                        )),
                                )
                                .child(
                                    div()
                                        .id(row.pin_id.clone())
                                        .w(px(30.))
                                        .h(px(30.))
                                        .flex_shrink_0()
                                        .rounded(px(8.))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .when(trigger_t < 0.999, |d| d.opacity(trigger_t))
                                        .when(show_trigger, |b| {
                                            b.cursor_pointer()
                                                .hover(move |s| s.bg(pin_hover_bg))
                                                .active(|s| s.opacity(0.75))
                                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                    cx.stop_propagation();
                                                })
                                                .on_click(move |_, _, cx| {
                                                    m_pin.update(cx, |m, cx| {
                                                        m.toggle_task_pin(&tid_pin, cx);
                                                    });
                                                })
                                        })
                                        .child(lucide_icon(pin_icon, 14.0, pin_fg)),
                                )
                            }),
                    ),
            );
        }
        if skipped_count > 0 {
            let spacer_h = skipped_count as f32 * row_stride - 6.0;
            queue_rows = queue_rows.child(div().w_full().h(px(spacer_h)).flex_shrink_0());
        }
    }

    let is_queue_empty = view.filtered_indices.is_empty();
    let empty_title = match cur_filter {
        TaskViewFilter::Today => "No tasks scheduled for today",
        TaskViewFilter::Planned => "No planned tasks",
        TaskViewFilter::Completed => "No completed tasks yet",
        TaskViewFilter::All => "No tasks in workspace",
        TaskViewFilter::Project(_) => "No tasks in this project",
    };
    let active_view_title: String = match cur_filter {
        TaskViewFilter::Today => "Today".to_string(),
        TaskViewFilter::Planned => "Planned".to_string(),
        TaskViewFilter::Completed => "Completed".to_string(),
        TaskViewFilter::All => "All tasks".to_string(),
        TaskViewFilter::Project(idx) => active_projects
            .get(idx)
            .map(|(_, name, _)| name.clone())
            .unwrap_or_else(|| "Category".to_string()),
    };
    let active_proj_chip = match cur_filter {
        TaskViewFilter::Project(idx) => active_projects.get(idx).cloned(),
        _ => None,
    };
    let m_clear_proj = model.clone();

    let queue_col = v_flex()
        .flex_1()
        .h_full()
        .p(px(q_pad))
        .rounded(px(14.))
        .bg(palette.bg_card)
        .border_1()
        .border_color(palette.border)
        .gap(px(12.))
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    h_flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(18.))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(palette.fg_primary)
                                .child(active_view_title),
                        )
                        .child(
                            div()
                                .h(px(22.))
                                .px(px(8.))
                                .rounded_full()
                                .bg(palette.bg_muted)
                                .flex()
                                .items_center()
                                .text_size(px(12.))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(palette.fg_secondary)
                                .child(format!("{}", view.filtered_indices.len())),
                        ),
                )
                .when_some(active_proj_chip, |hdr, (_, pname, pcolor)| {
                    hdr.child(
                        h_flex()
                            .id("tasks-clear-proj-filter")
                            .h(px(26.))
                            .px(px(10.))
                            .gap(px(6.))
                            .items_center()
                            .rounded_full()
                            .border_1()
                            .border_color(palette.border)
                            .bg(palette.bg_background)
                            .cursor_pointer()
                            .hover(|s| s.border_color(with_alpha(palette.fg_primary, 0.3)))
                            .on_click(move |_, _, cx| {
                                m_clear_proj.update(cx, |m, cx| {
                                    m.task_view_filter = TaskViewFilter::Today;
                                    cx.notify();
                                });
                            })
                            .child(
                                div()
                                    .w(px(7.))
                                    .h(px(7.))
                                    .rounded_full()
                                    .bg(crate::ui::theme::parse_hex_color(&pcolor)),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(palette.fg_primary)
                                    .child(pname),
                            )
                            .child(lucide_icon(LucideIcon::X, 11.0, palette.fg_muted)),
                    )
                }),
        )
        .child(
            // Add task input bar: concentric 10px outer / 6px inner with uniform 4px top/bottom/right inset
            h_flex()
                .w_full()
                .h(px(42.))
                .pl(px(13.))
                .pr(px(3.))
                .rounded(px(10.))
                .bg(palette.bg_background)
                .border_1()
                .border_color(palette.border)
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(13.))
                        .text_color(palette.fg_primary)
                        .child(Input::new(&inputs.new_task)),
                )
                .child(
                    pill_button(
                        "tasks-add-btn",
                        "Add",
                        ButtonVariant::Primary,
                        ButtonSize::Sm,
                        palette,
                        move |_, win, cx| {
                            let title = task_input_ent.read(cx).value().to_string();
                            if !title.trim().is_empty() {
                                task_input_ent.update(cx, |s, cx| s.set_value("", win, cx));
                                m_add_task.update(cx, |m, cx| m.add_task(title, cx));
                            }
                        },
                    )
                    .h(px(34.))
                    .w(px(58.))
                    .rounded(px(6.))
                    .embedded(),
                ),
        )
        .child(if is_queue_empty {
            v_flex()
                .flex_1()
                .w_full()
                .items_center()
                .justify_center()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(px(16.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(palette.fg_primary)
                        .child(empty_title),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(palette.fg_secondary)
                        .child("Add a task above or start a free session in Timer"),
                )
                .into_any_element()
        } else {
            let scroll_y = (-inputs.queue_scroll.offset().y).max(px(0.));
            let max_scroll_y = inputs.queue_scroll.max_offset().y.max(px(0.));
            let show_top_fade = scroll_y > px(2.);
            let show_bottom_fade = max_scroll_y > px(1.) && scroll_y < (max_scroll_y - px(2.));

            div()
                .relative()
                .flex_1()
                .w_full()
                .overflow_hidden()
                .child(
                    div()
                        .id("tasks-queue-scroll")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&inputs.queue_scroll)
                        .child(queue_rows),
                )
                .when(show_top_fade, |wrap| {
                    wrap.child(
                        div()
                            .absolute()
                            .top(px(0.))
                            .left(px(0.))
                            .right(px(0.))
                            .h(px(26.))
                            .bg(linear_gradient(
                                180.0,
                                linear_color_stop(palette.bg_card, 0.0),
                                linear_color_stop(with_alpha(palette.bg_card, 0.0), 1.0),
                            )),
                    )
                })
                .when(show_bottom_fade, |wrap| {
                    wrap.child(
                        div()
                            .absolute()
                            .bottom(px(0.))
                            .left(px(0.))
                            .right(px(0.))
                            .h(px(28.))
                            .bg(linear_gradient(
                                180.0,
                                linear_color_stop(with_alpha(palette.bg_card, 0.0), 0.0),
                                linear_color_stop(palette.bg_card, 1.0),
                            )),
                    )
                })
                .into_any_element()
        });

    // =========================================================================
    // Column 3: InspectorCard (14px panel radius, 6px presets, pinned bottom CTAs)
    // =========================================================================
    let selected_task = view
        .selected_index
        .and_then(|i| tasks_snapshot.get(i).cloned());
    let mut inspector = v_flex()
        .w(px(insp_w))
        .h_full()
        .p(px(q_pad))
        .rounded(px(14.))
        .bg(palette.bg_card)
        .border_1()
        .border_color(palette.border)
        .gap(px(14.));

    if let Some(t) = selected_task {
        let tid = t.id.clone();
        let tid_del = t.id.clone();
        let task_for_start = t.clone();
        let m_start = model.clone();
        let m_del = model.clone();

        let proj_info = t
            .project_id
            .as_deref()
            .and_then(|pid| view.project_lookup.get(pid))
            .cloned();
        let is_pinned = is_task_pinned(&t.priority);
        let base_meta = match &proj_info {
            Some((pname, _)) => format!(
                "{} · {} of {} pomodoros",
                pname, t.completed_pomos, t.estimated_pomos
            ),
            None => format!("{} of {} pomodoros", t.completed_pomos, t.estimated_pomos),
        };
        let insp_meta = if is_pinned && !t.completed {
            format!("{} · Pinned", base_meta)
        } else {
            base_meta
        };
        let insp_dot = proj_info
            .as_ref()
            .map(|(_, hex)| ensure_contrast_hsla(hex, card_bg_rgb, 3.0, palette.is_dark))
            .unwrap_or(palette.fg_muted);

        // Duration presets (6px radius)
        let dur_choices = [
            ("Auto", None),
            ("15m", Some(15)),
            ("25m", Some(25)),
            ("45m", Some(45)),
        ];
        let is_custom_dur = custom_dur_open_for.as_deref() == Some(tid.as_str())
            || t.duration_minutes
                .is_some_and(|d| d != 15 && d != 25 && d != 45);
        let mut dur_row = h_flex()
            .gap(px(if compact_w { 4. } else { 6. }))
            .flex_wrap();
        for (lbl, val) in dur_choices {
            let active = !is_custom_dur && t.duration_minutes == val;
            let m_d = model.clone();
            let tid_d = tid.clone();
            dur_row = dur_row.child(
                pill_button(
                    SharedString::from(format!("insp-dur-{}", lbl)),
                    lbl,
                    if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Secondary
                    },
                    ButtonSize::Sm,
                    palette,
                    move |_, _, cx| {
                        m_d.update(cx, |m, cx| {
                            m.custom_task_dur_open_for = None;
                            m.update_task(&tid_d, |tk| tk.duration_minutes = val, cx);
                        });
                    },
                )
                .px(px(if compact_w { 9. } else { 11. })),
            );
        }
        let m_dc = model.clone();
        let tid_dc = tid.clone();
        let cur_dur_val = t.duration_minutes.unwrap_or(25);
        dur_row = dur_row.child(
            pill_button(
                "insp-dur-custom",
                "Custom",
                if is_custom_dur {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                },
                ButtonSize::Sm,
                palette,
                move |_, _, cx| {
                    m_dc.update(cx, |m, cx| {
                        m.custom_task_dur_open_for = Some(tid_dc.clone());
                        m.update_task(
                            &tid_dc,
                            |tk| {
                                if tk.duration_minutes.is_none() {
                                    tk.duration_minutes = Some(25);
                                }
                            },
                            cx,
                        );
                    });
                },
            )
            .px(px(if compact_w { 9. } else { 11. })),
        );

        // Pomodoros stepper
        let m_pomo_dec = model.clone();
        let m_pomo_inc = model.clone();
        let tid_pdec = tid.clone();
        let tid_pinc = tid.clone();

        // Subtasks
        let subtasks = view.selected_subtasks.clone();
        let done_subs = subtasks.iter().filter(|s| s.completed).count();
        let sub_hdr = if subtasks.is_empty() {
            "Subtasks".to_string()
        } else {
            format!("Subtasks · {} of {}", done_subs, subtasks.len())
        };

        let has_subtasks = !subtasks.is_empty();
        let has_sub_overflow = subtasks.len() > 3;
        let mut sub_list = v_flex()
            .id("tasks-subtasks-scroll")
            .w_full()
            .max_h(px(if compact_h { 116. } else { 156. }))
            .overflow_y_scroll()
            .pr(px(4.))
            .gap(px(8.));
        for (s_idx, st) in subtasks.iter().enumerate() {
            let sid = st.id.clone();
            let m_sub = model.clone();
            let tid_sub = tid.clone();
            let cur_subs = subtasks.clone();
            let sub_done_t = spring(
                SharedString::from(format!("sub-done-sp-{}-{}", tid, s_idx)),
                if st.completed { 1.0_f32 } else { 0.0_f32 },
                Spring::new(Duration::from_millis(180)).with_damping(0.88),
                window,
                cx,
            )
            .clamp(0.0, 1.0);
            let sub_fg = mix_rgb(palette.fg_primary, palette.fg_muted, sub_done_t);
            sub_list = sub_list.child(
                h_flex()
                    .w_full()
                    .flex_shrink_0()
                    .gap(px(8.))
                    .items_center()
                    .child(apple_checkbox(
                        SharedString::from(format!("sub-chk-{}-{}", tid, s_idx)),
                        st.completed,
                        palette,
                        move |next, _, _, cx| {
                            let mut updated = cur_subs.clone();
                            if let Some(item) = updated.iter_mut().find(|x| x.id == sid) {
                                item.completed = next;
                            }
                            let json =
                                serde_json::to_string(&updated).unwrap_or_else(|_| "[]".into());
                            m_sub.update(cx, |m, cx| {
                                m.update_task(&tid_sub, |tk| tk.subtasks_json = json, cx);
                            });
                        },
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_size(px(if compact_w { 12. } else { 13. }))
                            .text_color(sub_fg)
                            .child(st.title.clone()),
                    ),
            );
        }

        // Project/Category selector chips
        let mut proj_chips = h_flex().w_full().flex_wrap().gap(px(5.));
        let is_gen = t.project_id.is_none();
        let m_gen = model.clone();
        let tid_gen = tid.clone();
        let gen_sel_t = spring(
            "insp-proj-gen-sel-sp",
            if is_gen { 1.0_f32 } else { 0.0_f32 },
            Spring::new(Duration::from_millis(180)).with_damping(0.88),
            window,
            cx,
        )
        .clamp(0.0, 1.0);
        let gen_base_dot =
            ensure_contrast_hsla(GENERAL_CATEGORY_HEX, card_bg_rgb, 3.0, palette.is_dark);
        let gen_dot = mix_rgb(gen_base_dot, palette.primary_fg, gen_sel_t);
        let gen_bg = mix_rgb(palette.bg_background, palette.primary, gen_sel_t);
        let gen_border = mix_rgb(palette.border, palette.primary, gen_sel_t);
        let gen_fg = mix_rgb(palette.fg_secondary, palette.primary_fg, gen_sel_t);
        proj_chips = proj_chips.child(
            h_flex()
                .id("insp-proj-general")
                .h(px(26.))
                .px(px(9.))
                .rounded(px(6.))
                .gap(px(5.))
                .items_center()
                .cursor_pointer()
                .bg(gen_bg)
                .border_1()
                .border_color(gen_border)
                .when(!is_gen, |d| d.hover(|s| s.bg(palette.bg_muted)))
                .active(|s| s.opacity(0.80))
                .on_click(move |_, _, cx| {
                    m_gen.update(cx, |m, cx| m.set_task_project(&tid_gen, None, cx));
                })
                .child(div().w(px(6.)).h(px(6.)).rounded_full().bg(gen_dot))
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(gpui::FontWeight::NORMAL)
                        .text_color(gen_fg)
                        .child("General"),
                ),
        );
        for (pid, pname, phex) in &active_projects {
            let is_cur = t.project_id.as_deref() == Some(pid.as_str());
            let m_set_proj = model.clone();
            let tid_p = tid.clone();
            let pid_p = pid.clone();
            let chip_sel_t = spring(
                SharedString::from(format!("insp-proj-sel-sp-{}", pid)),
                if is_cur { 1.0_f32 } else { 0.0_f32 },
                Spring::new(Duration::from_millis(180)).with_damping(0.88),
                window,
                cx,
            )
            .clamp(0.0, 1.0);
            let p_base_dot = ensure_contrast_hsla(phex, card_bg_rgb, 3.0, palette.is_dark);
            let p_dot = mix_rgb(p_base_dot, palette.primary_fg, chip_sel_t);
            let p_bg = mix_rgb(palette.bg_background, palette.primary, chip_sel_t);
            let p_border = mix_rgb(palette.border, palette.primary, chip_sel_t);
            let p_fg = mix_rgb(palette.fg_secondary, palette.primary_fg, chip_sel_t);
            proj_chips = proj_chips.child(
                h_flex()
                    .id(SharedString::from(format!("insp-proj-{}", pid)))
                    .h(px(26.))
                    .px(px(9.))
                    .rounded(px(6.))
                    .gap(px(5.))
                    .items_center()
                    .cursor_pointer()
                    .bg(p_bg)
                    .border_1()
                    .border_color(p_border)
                    .when(!is_cur, |d| d.hover(|s| s.bg(palette.bg_muted)))
                    .active(|s| s.opacity(0.80))
                    .on_click(move |_, _, cx| {
                        m_set_proj.update(cx, |m, cx| {
                            m.set_task_project(&tid_p, Some(pid_p.clone()), cx);
                        });
                    })
                    .child(div().w(px(6.)).h(px(6.)).rounded_full().bg(p_dot))
                    .child(
                        div()
                            .max_w(px(110.))
                            .truncate()
                            .text_size(px(11.5))
                            .font_weight(gpui::FontWeight::NORMAL)
                            .text_color(p_fg)
                            .child(pname.clone()),
                    ),
            );
        }

        let sub_input = inputs.new_subtask.clone();
        let m_add_sub = model.clone();
        let tid_sub_add = tid.clone();
        let cur_subs_add = subtasks;

        let m_insp_pin = model.clone();
        let tid_insp_pin = tid.clone();
        let insp_pin_t = spring(
            "insp-pin-toggle-sp",
            if is_pinned { 1.0_f32 } else { 0.0_f32 },
            Spring::new(Duration::from_millis(180)).with_damping(0.88),
            window,
            cx,
        )
        .clamp(0.0, 1.0);
        let insp_pin_bg = mix_rgb(palette.bg_background, palette.primary, insp_pin_t);
        let insp_pin_border = mix_rgb(palette.border, palette.primary, insp_pin_t);
        let insp_pin_fg = mix_rgb(palette.fg_secondary, palette.primary_fg, insp_pin_t);
        let insp_cust_t = spring(
            "insp-custom-dur-open",
            if is_custom_dur { 1.0_f32 } else { 0.0_f32 },
            Spring::new(Duration::from_millis(200)).with_damping(0.88),
            window,
            cx,
        )
        .clamp(0.0, 1.0);

        inspector = inspector
            .child(
                v_flex()
                    .gap(px(4.))
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .truncate()
                                    .text_size(px(if compact_w { 20. } else { 22. }))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(palette.fg_primary)
                                    .child(t.title.clone()),
                            )
                            .when(!t.completed, |hdr| {
                                hdr.child(
                                    div()
                                        .id("insp-pin-toggle")
                                        .w(px(30.))
                                        .h(px(30.))
                                        .flex_shrink_0()
                                        .rounded(px(8.))
                                        .bg(insp_pin_bg)
                                        .border_1()
                                        .border_color(insp_pin_border)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .when(!is_pinned, |d| d.hover(|s| s.bg(palette.bg_muted)))
                                        .active(|s| s.opacity(0.78))
                                        .on_click(move |_, _, cx| {
                                            m_insp_pin.update(cx, |m, cx| {
                                                m.toggle_task_pin(&tid_insp_pin, cx);
                                            });
                                        })
                                        .child(lucide_icon(
                                            if is_pinned {
                                                LucideIcon::PinOff
                                            } else {
                                                LucideIcon::Pin
                                            },
                                            14.0,
                                            insp_pin_fg,
                                        )),
                                )
                            }),
                    )
                    .child(
                        h_flex()
                            .gap(px(6.))
                            .items_center()
                            .child(div().w(px(6.)).h(px(6.)).rounded_full().bg(insp_dot))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(palette.fg_secondary)
                                    .child(insp_meta),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .gap(px(5.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(palette.fg_secondary)
                            .child("Project"),
                    )
                    .child(proj_chips),
            )
            .child(div().w_full().h(px(1.)).bg(palette.border))
            .child(
                v_flex()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(palette.fg_secondary)
                            .child("Focus duration"),
                    )
                    .child(dur_row)
                    .when(insp_cust_t > 0.01, |col| {
                        let m_cd_dec = model.clone();
                        let m_cd_inc = model.clone();
                        let tid_cd1 = tid.clone();
                        let tid_cd2 = tid.clone();
                        col.child(
                            div()
                                .w_full()
                                .h(px(48.0 * insp_cust_t))
                                .when(insp_cust_t < 0.999, |d| d.opacity(insp_cust_t))
                                .overflow_hidden()
                                .child(
                                    h_flex()
                                        .w_full()
                                        .h(px(40.))
                                        .px(px(6.))
                                        .mt(px(4.))
                                        .rounded(px(8.))
                                        .bg(palette.bg_background)
                                        .border_1()
                                        .border_color(palette.border)
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            pill_button(
                                                "insp-cd-dec",
                                                "−",
                                                ButtonVariant::Secondary,
                                                ButtonSize::Sm,
                                                palette,
                                                move |_, _, cx| {
                                                    m_cd_dec.update(cx, |m, cx| {
                                                        m.update_task(
                                                            &tid_cd1,
                                                            |tk| {
                                                                let cur = tk
                                                                    .duration_minutes
                                                                    .unwrap_or(25);
                                                                tk.duration_minutes =
                                                                    Some((cur - 5).max(1));
                                                            },
                                                            cx,
                                                        );
                                                    });
                                                },
                                            )
                                            .w(px(32.)),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_weight(gpui::FontWeight::MEDIUM)
                                                .text_color(palette.fg_primary)
                                                .child(format!("{} min", cur_dur_val)),
                                        )
                                        .child(
                                            pill_button(
                                                "insp-cd-inc",
                                                "+",
                                                ButtonVariant::Secondary,
                                                ButtonSize::Sm,
                                                palette,
                                                move |_, _, cx| {
                                                    m_cd_inc.update(cx, |m, cx| {
                                                        m.update_task(
                                                            &tid_cd2,
                                                            |tk| {
                                                                let cur = tk
                                                                    .duration_minutes
                                                                    .unwrap_or(25);
                                                                tk.duration_minutes =
                                                                    Some((cur + 5).min(180));
                                                            },
                                                            cx,
                                                        );
                                                    });
                                                },
                                            )
                                            .w(px(32.)),
                                        ),
                                ),
                        )
                    }),
            )
            .child(div().w_full().h(px(1.)).bg(palette.border))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(palette.fg_secondary)
                            .child("Estimated pomodoros"),
                    )
                    .child(
                        h_flex()
                            .gap(px(6.))
                            .items_center()
                            .child(
                                pill_button(
                                    "insp-pomo-dec",
                                    "−",
                                    ButtonVariant::Secondary,
                                    ButtonSize::Sm,
                                    palette,
                                    move |_, _, cx| {
                                        m_pomo_dec.update(cx, |m, cx| {
                                            m.update_task(
                                                &tid_pdec,
                                                |tk| {
                                                    tk.estimated_pomos =
                                                        (tk.estimated_pomos - 1).max(1)
                                                },
                                                cx,
                                            );
                                        });
                                    },
                                )
                                .w(px(28.)),
                            )
                            .child(
                                div()
                                    .w(px(24.))
                                    .flex()
                                    .justify_center()
                                    .text_size(px(13.))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(palette.fg_primary)
                                    .child(t.estimated_pomos.to_string()),
                            )
                            .child(
                                pill_button(
                                    "insp-pomo-inc",
                                    "+",
                                    ButtonVariant::Secondary,
                                    ButtonSize::Sm,
                                    palette,
                                    move |_, _, cx| {
                                        m_pomo_inc.update(cx, |m, cx| {
                                            m.update_task(
                                                &tid_pinc,
                                                |tk| {
                                                    tk.estimated_pomos =
                                                        (tk.estimated_pomos + 1).min(20)
                                                },
                                                cx,
                                            );
                                        });
                                    },
                                )
                                .w(px(28.)),
                            ),
                    ),
            )
            .child(div().w_full().h(px(1.)).bg(palette.border))
            .child(
                v_flex()
                    .flex_1()
                    .gap(px(8.))
                    .overflow_hidden()
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(12.))
                            .text_color(palette.fg_secondary)
                            .child(sub_hdr),
                    )
                    .when(has_subtasks, |c| {
                        c.child(with_scroll_fade_masks(
                            sub_list.pb(px(if has_sub_overflow { 14. } else { 0. })),
                            has_sub_overflow,
                            has_sub_overflow,
                            palette.bg_card,
                            12.0,
                            22.0,
                        ))
                    })
                    .child(
                        h_flex()
                            .flex_shrink_0()
                            .gap(px(6.))
                            .items_center()
                            .child(
                                div()
                                    .flex_1()
                                    .h(px(36.))
                                    .px(px(12.))
                                    .rounded(px(8.))
                                    .bg(palette.bg_background)
                                    .border_1()
                                    .border_color(palette.border)
                                    .flex()
                                    .items_center()
                                    .text_size(px(12.))
                                    .text_color(palette.fg_primary)
                                    .child(Input::new(&inputs.new_subtask)),
                            )
                            .child(
                                pill_button(
                                    "insp-add-sub",
                                    "+",
                                    ButtonVariant::Secondary,
                                    ButtonSize::Default,
                                    palette,
                                    move |_, win, cx| {
                                        let txt = sub_input.read(cx).value().trim().to_string();
                                        if !txt.is_empty() {
                                            sub_input.update(cx, |s, cx| s.set_value("", win, cx));
                                            let mut updated = cur_subs_add.clone();
                                            updated.push(SubtaskItem {
                                                id: uuid::Uuid::new_v4().to_string(),
                                                title: txt,
                                                completed: false,
                                            });
                                            let json = serde_json::to_string(&updated)
                                                .unwrap_or_else(|_| "[]".into());
                                            m_add_sub.update(cx, |m, cx| {
                                                m.update_task(
                                                    &tid_sub_add,
                                                    |tk| tk.subtasks_json = json,
                                                    cx,
                                                );
                                            });
                                        }
                                    },
                                )
                                .w(px(36.))
                                .h(px(36.)),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .w_full()
                    .gap(px(8.))
                    .items_center()
                    .child(
                        pill_button(
                            "insp-start-btn",
                            "Start focus",
                            ButtonVariant::Primary,
                            ButtonSize::Default,
                            palette,
                            move |_, _, cx| {
                                let task = task_for_start.clone();
                                m_start.update(cx, |m, cx| m.start_task(task, cx));
                            },
                        )
                        .flex_1()
                        .h(px(40.)),
                    )
                    .child(
                        pill_button(
                            "insp-delete-btn",
                            "Delete",
                            ButtonVariant::Destructive,
                            ButtonSize::Default,
                            palette,
                            move |_, _, cx| {
                                m_del.update(cx, |m, cx| {
                                    m.active_modal = Some(ActiveModal::Confirmation {
                                        title: "Delete task?".to_string(),
                                        message:
                                            "Remove this task and its subtasks from your workspace"
                                                .to_string(),
                                        confirm_label: "Delete".to_string(),
                                        destructive: true,
                                        action: ConfirmAction::DeleteTask(tid_del.clone()),
                                    });
                                    cx.notify();
                                });
                            },
                        )
                        .w(px(84.))
                        .h(px(40.)),
                    ),
            );
    } else {
        inspector = inspector
            .items_center()
            .justify_center()
            .gap(px(6.))
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(palette.fg_primary)
                    .child("No task selected"),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(palette.fg_muted)
                    .child("Choose a task from the list to edit duration or subtasks"),
            );
    }

    let show_inspector = selected_id.is_some() && view.selected_index.is_some();

    h_flex()
        .w_full()
        .max_w(px(1440.))
        .mx_auto()
        .flex_1()
        .gap(px(gap))
        .overflow_hidden()
        .child(sidebar)
        .child(queue_col)
        .when(show_inspector, |row| row.child(inspector))
}
