//! Sidebar row & section renderers: pinned Active dock, multi-group toolbar, virtualized
//! group headers, host rows, and indented session rows.

use std::collections::HashMap;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, Transformation, div,
    percentage, px,
};
use tern_ssh::HostEntry;

use super::rows::{ActiveWorkspace, SidebarRow};
use super::{ROW_HEIGHT, address, status_dot};
use crate::hover::{Accessible as _, HoverFade as _};
use crate::icons::{self, icon};
use crate::shell::Shell;
use crate::tabs::TabInfo;
use crate::theme::Theme;

/// Pinned live-session dock at the top of the sidebar so active servers never disappear inside a
/// 150-host tree.
pub(super) fn active_dock(
    workspaces: &[ActiveWorkspace],
    active_alias: Option<&str>,
    t: &Theme,
    cx: &mut Context<Shell>,
) -> impl IntoElement + use<> {
    let count = workspaces.len();
    div()
        .flex_none()
        .px(px(8.))
        .pb(px(6.))
        .mb(px(4.))
        .border_b_1()
        .border_color(t.hairline)
        .flex()
        .flex_col()
        .child(
            div()
                .h(px(22.))
                .px(px(8.))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(10.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.faint)
                        .child("Active"),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(t.faint)
                        .child(SharedString::from(count.to_string())),
                ),
        )
        .child(
            div()
                .id("sidebar-active-dock")
                .max_h(px(156.))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .children(workspaces.iter().enumerate().map(|(ix, ws)| {
                    let is_current = active_alias == Some(ws.alias.as_str());
                    let target = ws.alias.clone();
                    let first_tab = ws.first_tab_ix;
                    div()
                        .id(("active-dock-row", ix))
                        .h(px(25.))
                        .px(px(9.))
                        .rounded(px(7.))
                        .when(is_current && t.high_contrast, |el| {
                            el.border_1().border_color(t.glass_rim())
                        })
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .cursor_pointer()
                        .hover_fade(
                            format!("active-dock-{ix}"),
                            gpui::transparent_black(),
                            t.row_hover,
                        )
                        .when(is_current, |el| el.bg(t.row_active))
                        .on_click(cx.listener(move |shell, _, window, cx| {
                            shell.select_connection(&target, window, cx);
                        }))
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |shell, e: &MouseDownEvent, _, cx| {
                                cx.stop_propagation();
                                shell.open_tab_menu(first_tab, e.position, cx);
                            }),
                        )
                        .child(
                            div()
                                .size(px(15.))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(status_dot(Some(ws.dot), t)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(12.5))
                                .text_color(if is_current {
                                    t.text
                                } else {
                                    t.text.opacity(crate::theme::by_dpi(0.76, 0.90))
                                })
                                .when(is_current, |el| el.font_weight(FontWeight::MEDIUM))
                                .child(SharedString::from(ws.alias.clone())),
                        )
                        .when(ws.session_count > 1, |el| {
                            el.child(
                                div()
                                    .flex_none()
                                    .text_size(px(10.5))
                                    .text_color(t.faint)
                                    .child(SharedString::from(ws.session_count.to_string())),
                            )
                        })
                })),
        )
}

/// Quiet utility strip above multi-group fleets: host total + 1-click Collapse/Expand all.
pub(super) fn tree_toolbar(
    host_count: usize,
    all_folded: bool,
    t: &Theme,
    cx: &mut Context<Shell>,
) -> impl IntoElement + use<> {
    let label = if all_folded {
        "Expand all"
    } else {
        "Collapse all"
    };
    div()
        .flex_none()
        .h(px(24.))
        .px(px(16.))
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .text_size(px(10.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.faint)
                .child("Hosts")
                .child(
                    div()
                        .text_size(px(10.5))
                        .child(SharedString::from(host_count.to_string())),
                ),
        )
        .child(
            div()
                .id("sidebar-toggle-all-groups")
                .px(px(5.))
                .py(px(1.))
                .rounded(px(4.))
                .cursor_pointer()
                .text_size(px(10.5))
                .text_color(t.faint)
                .hover_fade("sidebar-toggle-all", gpui::transparent_black(), t.row_hover)
                .on_click(cx.listener(|shell, _, _, cx| shell.toggle_all_groups(cx)))
                .child(label),
        )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_row(
    row: &SidebarRow,
    slot: usize,
    hosts: &[HostEntry],
    open: &[TabInfo],
    sessions: &HashMap<String, Vec<usize>>,
    active_alias: Option<&str>,
    active_index: Option<usize>,
    collapsed_connections: &[String],
    t: &Theme,
    cx: &mut Context<Shell>,
) -> AnyElement {
    match row {
        SidebarRow::GroupHeader {
            name,
            count,
            collapsed,
            active_dot,
        } => {
            let toggled = name.clone();
            let faint = t.muted.opacity(crate::theme::by_dpi(0.75, 1.0));
            div()
                .id(("group-header", slot))
                .w_full()
                .h(px(ROW_HEIGHT))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(7.))
                .rounded(px(6.))
                .cursor_pointer()
                .hover_fade(
                    format!("group-hdr-{slot}"),
                    gpui::transparent_black(),
                    t.row_hover,
                )
                .on_click(cx.listener(move |shell, _, _, cx| shell.toggle_group(&toggled, cx)))
                .child(
                    icon(icons::CHEVRON_RIGHT)
                        .size(px(12.))
                        .text_color(faint)
                        .with_transformation(Transformation::rotate(percentage(if *collapsed {
                            0.0
                        } else {
                            0.25
                        }))),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(faint)
                        .child(SharedString::from(name.clone())),
                )
                .when(*collapsed && active_dot.is_some(), |el| {
                    el.child(status_dot(*active_dot, t))
                })
                .child(
                    div()
                        .flex_none()
                        .text_size(px(10.5))
                        .text_color(t.faint)
                        .child(SharedString::from(count.to_string())),
                )
                .into_any_element()
        }
        SidebarRow::Host {
            scope,
            ix,
            indented,
            selected_search,
        } => {
            let Some(host) = hosts.get(*ix) else {
                return div().h(px(ROW_HEIGHT)).into_any_element();
            };
            let live = sessions
                .get(host.alias.as_str())
                .map_or(&[][..], Vec::as_slice);
            render_host_row(
                scope,
                *ix,
                &host.alias,
                Some(host),
                live,
                open,
                *indented,
                *selected_search,
                active_alias,
                collapsed_connections,
                t,
                cx,
            )
            .into_any_element()
        }
        SidebarRow::Unsaved { tab_ix } => {
            let Some(tab) = open.get(*tab_ix) else {
                return div().h(px(ROW_HEIGHT)).into_any_element();
            };
            let live = sessions
                .get(tab.alias.as_str())
                .map_or(&[][..], Vec::as_slice);
            render_host_row(
                "open-host",
                *tab_ix,
                &tab.alias,
                None,
                live,
                open,
                false,
                false,
                active_alias,
                collapsed_connections,
                t,
                cx,
            )
            .into_any_element()
        }
        SidebarRow::Session {
            tab_ix,
            ordinal,
            total,
            indented,
        } => {
            let Some(tab) = open.get(*tab_ix) else {
                return div().h(px(ROW_HEIGHT)).into_any_element();
            };
            let is_active =
                active_alias == Some(tab.alias.as_str()) && active_index == Some(*tab_ix);
            let ix = *tab_ix;
            div()
                .w_full()
                .h(px(ROW_HEIGHT))
                .pl(px(if *indented { 19. } else { 9. }))
                .child(
                    div()
                        .id(("connection-session", ix))
                        .relative()
                        .w_full()
                        .h_full()
                        .pl(px(20.))
                        .pr(px(8.))
                        .rounded(px(6.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .cursor_pointer()
                        .hover_fade(
                            format!("connection-session-{ix}"),
                            gpui::transparent_black(),
                            t.row_hover,
                        )
                        .when(is_active, |el| el.bg(t.row_active))
                        .on_click(
                            cx.listener(move |shell, _, window, cx| shell.show_tab(ix, window, cx)),
                        )
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |shell, e: &MouseDownEvent, _, cx| {
                                cx.stop_propagation();
                                shell.open_tab_menu(ix, e.position, cx);
                            }),
                        )
                        .child(
                            div()
                                .absolute()
                                .left(px(6.))
                                .top_0()
                                .w(px(8.))
                                .h(px(15.))
                                .border_l_1()
                                .border_b_1()
                                .rounded_bl(px(6.))
                                .border_color(t.border),
                        )
                        .when(ordinal + 1 < *total, |el| {
                            el.child(
                                div()
                                    .absolute()
                                    .left(px(6.))
                                    .top_0()
                                    .bottom_0()
                                    .w(px(1.))
                                    .bg(t.border),
                            )
                        })
                        .child(status_dot(Some(tab.dot), t))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(12.))
                                .text_color(t.text)
                                .child(tab.session_label(ordinal + 1)),
                        ),
                )
                .into_any_element()
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_host_row(
    scope: &'static str,
    ix: usize,
    alias: &str,
    host: Option<&HostEntry>,
    sessions: &[usize],
    open: &[TabInfo],
    indented: bool,
    selected_search: bool,
    active_alias: Option<&str>,
    collapsed_connections: &[String],
    t: &Theme,
    cx: &mut Context<Shell>,
) -> impl IntoElement + use<> {
    let target = alias.to_owned();
    let folded = collapsed_connections.iter().any(|name| name == alias);
    let only_session = match sessions {
        [single] if open.get(*single).is_some_and(|tab| tab.title.is_none()) => open.get(*single),
        _ => None,
    };
    let show_children = !sessions.is_empty() && only_session.is_none();
    let active = active_alias == Some(alias);
    let group: SharedString = format!("host-row-{scope}-{ix}").into();
    let is_lit = selected_search || (active && (folded || !show_children));
    div()
        .id((scope, ix))
        .group(group.clone())
        .relative()
        .w_full()
        .h(px(ROW_HEIGHT))
        .pl(px(if indented { 17. } else { 9. }))
        .pr(px(9.))
        .rounded(px(7.))
        .when(is_lit && t.high_contrast, |el| {
            el.border_1().border_color(t.glass_rim())
        })
        .flex()
        .items_center()
        .gap(px(8.))
        .cursor_pointer()
        .hover_fade(
            format!("host-{scope}-{ix}"),
            gpui::transparent_black(),
            t.row_hover,
        )
        .when(is_lit, |el| el.bg(t.row_active))
        .on_click(cx.listener(move |shell, _, window, cx| {
            shell.select_connection(&target, window, cx);
        }))
        .child(if !show_children {
            div()
                .size(px(15.))
                .flex_none()
                .child(status_dot(only_session.map(|tab| tab.dot), t))
        } else {
            let toggled = alias.to_owned();
            div().size(px(15.)).flex_none().child(
                div()
                    .id("connection-disclosure")
                    .icon_button(
                        if folded {
                            "Show sessions"
                        } else {
                            "Hide sessions"
                        },
                        t,
                    )
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |shell, _, _, cx| {
                        cx.stop_propagation();
                        shell.toggle_connection_group(&toggled, cx);
                    }))
                    .child(
                        icon(icons::CHEVRON_RIGHT)
                            .size(px(12.))
                            .text_color(t.muted)
                            .with_transformation(Transformation::rotate(percentage(if folded {
                                0.
                            } else {
                                0.25
                            }))),
                    ),
            )
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(12.5))
                .text_color(if active || selected_search {
                    t.text
                } else {
                    t.text.opacity(crate::theme::by_dpi(0.72, 0.88))
                })
                .when(active, |el| el.font_weight(FontWeight::MEDIUM))
                .child(alias.to_owned()),
        )
        .when(sessions.len() > 1, |el| {
            el.child(
                div()
                    .flex_none()
                    .text_size(px(10.5))
                    .text_color(t.faint)
                    .child(SharedString::from(sessions.len().to_string())),
            )
        })
        .when(host.is_none() && only_session.is_some(), |el| {
            el.on_mouse_down(
                MouseButton::Right,
                cx.listener(move |shell, e: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    shell.open_tab_menu(ix, e.position, cx);
                }),
            )
        })
        .when_some(host, |el, host| {
            let menu_host = host.clone();
            let more_host = host.clone();
            el.hint(address(host), t)
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |shell, e: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        shell.open_host_menu(&menu_host, ix, e.position, cx);
                    }),
                )
                .child(
                    div()
                        .id("host-more")
                        .icon_button("Host actions", t)
                        .absolute()
                        .right(px(4.))
                        .top(px(5.))
                        .size(px(19.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(5.))
                        .bg(t.popup)
                        .invisible()
                        .group_hover(group, |s| s.visible())
                        .hover(|s| s.bg(t.ink(0.18)))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |shell, e: &gpui::ClickEvent, _, cx| {
                            cx.stop_propagation();
                            shell.open_host_menu(&more_host, ix, e.position(), cx);
                        }))
                        .child(
                            icon(icons::MORE)
                                .size(px(crate::theme::fit(19., 13.)))
                                .text_color(t.muted),
                        ),
                )
        })
}
