// Adapted from zeron crates/ui/src/shell.rs (render_chat_row, sidebar footer) and
// crates/ui/src/shell/sidebar_sections.rs + spaces.rs (section header, project header) (MIT).
//! Connection workspaces with pinned Active dock, virtualized folder tree (`uniform_list`),
//! collapse-all toggle, instant search and a quiet footer.

use std::collections::HashMap;

use crate::hover::Accessible as _;
use crate::hover::HoverFade as _;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Entity, FontWeight, Hsla, InteractiveElement, IntoElement, MouseButton,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, UniformListScrollHandle, div,
    px, uniform_list,
};
use tern_ssh::HostEntry;

use crate::connections::Connection;
use crate::icons::{self, icon};
use crate::indicator::Dot;
use crate::shell::Shell;
use crate::tabs::TabInfo;
use crate::text_input::TextInput;
use crate::theme::Theme;

#[path = "sidebar_rows.rs"]
pub mod rows;
#[path = "sidebar_view.rs"]
mod view;

const ROW_HEIGHT: f32 = 27.0;

/// Saved hosts have the same indices as their connections. Quick-connect sessions can have other aliases.
pub struct SidebarState<'a> {
    pub hosts: &'a [HostEntry],
    pub connections: &'a [Connection],
    pub open: &'a [TabInfo],
    pub active_alias: Option<&'a str>,
    pub active_index: Option<usize>,
    pub collapsed_connections: &'a [String],
    pub width: f32,
    pub collapsed_groups: &'a [String],
    pub query: &'a str,
    pub search_active: usize,
    pub search: &'a Entity<TextInput>,
    pub scroll: &'a UniformListScrollHandle,
}

/// How the Saved section is laid out: ungrouped hosts first, then one folder per group.
#[derive(Debug, PartialEq, Eq)]
pub struct Layout {
    pub ungrouped: Vec<usize>,
    pub groups: Vec<(String, Vec<usize>)>,
}

/// Groups sorted by name (case-insensitive); hosts keep their saved order inside each.
pub fn layout(connections: &[Connection]) -> Layout {
    let mut ungrouped = Vec::new();
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    for (ix, c) in connections.iter().enumerate() {
        match c.group.as_deref() {
            None => ungrouped.push(ix),
            Some(name) => match groups.iter_mut().find(|(g, _)| g == name) {
                Some((_, rows)) => rows.push(ix),
                None => groups.push((name.to_owned(), vec![ix])),
            },
        }
    }
    groups.sort_by_key(|(name, _)| name.to_lowercase());
    Layout { ungrouped, groups }
}

/// The group names in use, for the form's suggestions.
pub fn group_names(connections: &[Connection]) -> Vec<String> {
    layout(connections)
        .groups
        .into_iter()
        .map(|(g, _)| g)
        .collect()
}

/// What the search matches a connection against: name, address, group and tags.
pub fn search_label(connection: &Connection) -> String {
    format!(
        "{} {} {} {}",
        connection.name,
        address(&connection.entry()),
        connection.group.as_deref().unwrap_or_default(),
        connection.tags.join(" ")
    )
}

/// Connections matching `query`, supporting `#tag`, `g:group`, and `@active` tokens in
/// addition to fuzzy text ranking.
pub fn search_with_active(
    query: &str,
    connections: &[Connection],
    active_aliases: &std::collections::HashSet<&str>,
) -> Vec<usize> {
    let parsed = crate::picker::parse_query(query);
    let filtered: Vec<usize> = connections
        .iter()
        .enumerate()
        .filter_map(|(ix, c)| {
            parsed
                .matches(c, active_aliases.contains(c.name.as_str()))
                .then_some(ix)
        })
        .collect();
    if parsed.text.is_empty() {
        return filtered;
    }
    let labels: Vec<String> = filtered
        .iter()
        .map(|&ix| search_label(&connections[ix]))
        .collect();
    let names: Vec<&str> = filtered
        .iter()
        .map(|&ix| connections[ix].name.as_str())
        .collect();
    crate::picker::rank_named(&parsed.text, &names, &labels)
        .into_iter()
        .map(|pos| filtered[pos])
        .collect()
}

/// Connections matching `query`, best first (the ranking the ⌘K picker uses).
pub fn search(query: &str, connections: &[Connection]) -> Vec<usize> {
    let empty = std::collections::HashSet::new();
    search_with_active(query, connections, &empty)
}

/// First tab of each open connection which has no saved host row. Matches use the same
/// fuzzy ranking as saved hosts. With no search the first tab sets the group's position.
pub fn unsaved_matches(query: &str, hosts: &[HostEntry], open: &[TabInfo]) -> Vec<usize> {
    let mut seen: std::collections::HashSet<&str> =
        hosts.iter().map(|host| host.alias.as_str()).collect();
    let first: Vec<usize> = open
        .iter()
        .enumerate()
        .filter_map(|(ix, tab)| seen.insert(tab.alias.as_str()).then_some(ix))
        .collect();
    if query.trim().is_empty() {
        return first;
    }
    let labels: Vec<&str> = first.iter().map(|ix| open[*ix].alias.as_str()).collect();
    crate::picker::rank_labels(query, &labels)
        .into_iter()
        .map(|ix| first[ix])
        .collect()
}

pub fn render(
    s: &SidebarState<'_>,
    t: &Theme,
    cx: &mut Context<Shell>,
) -> impl IntoElement + use<> {
    let searching = !s.query.trim().is_empty();
    let active_ws = if !searching {
        rows::active_workspaces(s.hosts, s.open)
    } else {
        Vec::new()
    };
    let flat_rows = rows::flatten(
        s.hosts,
        s.connections,
        s.open,
        s.collapsed_connections,
        s.collapsed_groups,
        s.query,
        s.search_active,
    );
    let host_layout = layout(s.connections);
    let show_tree_bar = !searching && host_layout.groups.len() >= 2;
    let all_folded = rows::all_groups_collapsed(&host_layout, s.collapsed_groups);
    let match_count = if searching {
        Some(flat_rows.len())
    } else {
        None
    };

    let body: AnyElement = if s.hosts.is_empty() && s.open.is_empty() {
        div()
            .flex_1()
            .min_h_0()
            .px(px(8.))
            .child(empty_state(t, cx))
            .into_any_element()
    } else if flat_rows.is_empty() {
        div()
            .flex_1()
            .min_h_0()
            .px(px(16.))
            .pt(px(14.))
            .text_size(px(12.))
            .text_color(t.muted)
            .child("No hosts match")
            .into_any_element()
    } else {
        let rows_owned = flat_rows;
        let open_owned: Vec<TabInfo> = s.open.to_vec();
        let active_alias = s.active_alias.map(str::to_owned);
        let active_index = s.active_index;
        let collapsed_connections = s.collapsed_connections.to_vec();
        let theme = *t;
        let mut sessions_by_alias: HashMap<String, Vec<usize>> = HashMap::new();
        for (ix, tab) in open_owned.iter().enumerate() {
            sessions_by_alias
                .entry(tab.alias.clone())
                .or_default()
                .push(ix);
        }
        uniform_list(
            "hosts",
            rows_owned.len(),
            cx.processor(move |shell, range: std::ops::Range<usize>, _, cx| {
                range
                    .map(|ix| {
                        view::render_row(
                            &rows_owned[ix],
                            ix,
                            shell.hosts(),
                            &open_owned,
                            &sessions_by_alias,
                            active_alias.as_deref(),
                            active_index,
                            &collapsed_connections,
                            &theme,
                            cx,
                        )
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(s.scroll)
        .flex_1()
        .w_full()
        .h_full()
        .min_h_0()
        .px(px(8.))
        .into_any_element()
    };

    div()
        .w(px(s.width))
        .flex_none()
        .h_full()
        .min_h_0()
        .flex()
        .flex_col()
        .child(header(s.active_alias.is_none(), s.hosts.len(), t, cx))
        .child(search_field(s.search, searching, match_count, t, cx))
        .when(!active_ws.is_empty(), |el| {
            el.child(view::active_dock(&active_ws, s.active_alias, t, cx))
        })
        .when(show_tree_bar, |el| {
            el.child(view::tree_toolbar(s.hosts.len(), all_folded, t, cx))
        })
        .child(body)
        .child(footer(t, cx))
}

/// First run: no hosts, so say how to get some (the main panel shows the same two buttons).
fn empty_state(t: &Theme, cx: &mut Context<Shell>) -> impl IntoElement + use<> {
    div()
        .px(px(8.))
        .pt(px(12.))
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(crate::empty_state::view(
            t,
            crate::empty_state::HOSTS,
            "No hosts yet.",
        ))
        .child(
            crate::settings_widgets::action_button(t, "empty-new", "New connection", true)
                .on_click(cx.listener(|s, _, w, cx| s.open_form(None, None, w, cx))),
        )
        .child(
            crate::settings_widgets::action_button(
                t,
                "empty-import",
                "Import from ~/.ssh/config…",
                false,
            )
            .on_click(cx.listener(|s, _, w, cx| s.open_import(w, cx))),
        )
}

fn search_field(
    input: &Entity<TextInput>,
    searching: bool,
    match_count: Option<usize>,
    t: &Theme,
    cx: &mut Context<Shell>,
) -> impl IntoElement + use<> {
    let search_badge = crate::keymap::badge(
        cx.global::<crate::keymap::Keymap>()
            .combo(crate::keymap::ShortcutId::SearchHosts),
    );
    div().px(px(8.)).pb(px(8.)).child(
        div()
            .h(px(30.))
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded_full()
            .border_1()
            .border_color(t.glass_rim())
            .bg(t.field_fill())
            .text_size(px(12.))
            .on_key_down(cx.listener(Shell::on_search_key))
            .child(icon(icons::SEARCH).size(px(13.)).text_color(t.muted))
            .child(div().flex_1().min_w_0().child(input.clone()))
            .when_some(match_count, |el, n| {
                el.child(
                    div()
                        .flex_none()
                        .text_size(px(10.5))
                        .text_color(t.faint)
                        .child(SharedString::from(n.to_string())),
                )
            })
            .child(if searching {
                div()
                    .id("sidebar-search-clear")
                    .flex_none()
                    .size(px(16.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.))
                    .cursor_pointer()
                    .hover(|el| el.bg(t.row_active))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|s, _, _, cx| s.clear_search(cx)))
                    .child(icon(icons::CLOSE).size(px(11.)).text_color(t.muted))
                    .into_any_element()
            } else {
                div()
                    .flex_none()
                    .text_size(px(11.))
                    .text_color(t.faint)
                    .child(SharedString::from(search_badge))
                    .into_any_element()
            }),
    )
}

/// zeron's project-header row: the title and a 24 pt + button.
fn header(
    selected: bool,
    total_hosts: usize,
    t: &Theme,
    cx: &mut Context<Shell>,
) -> impl IntoElement + use<> {
    let new_key = crate::keymap::badge(
        cx.global::<crate::keymap::Keymap>()
            .combo(crate::keymap::ShortcutId::NewConnection),
    );
    div()
        .px(px(8.))
        .py(px(6.))
        .flex()
        .items_center()
        .gap(px(4.))
        .child(
            div()
                .id("connections-overview")
                .flex_1()
                .min_w_0()
                .h(px(28.))
                .px(px(10.))
                .rounded(px(7.))
                .when(selected && t.high_contrast, |el| {
                    el.border_1().border_color(t.glass_rim())
                })
                .flex()
                .items_center()
                .gap(px(8.))
                .cursor_pointer()
                .when(selected, |el| el.bg(t.row_active))
                .when(!selected, |el| {
                    el.hover_fade(
                        "sidebar-connections",
                        gpui::transparent_black(),
                        t.row_hover,
                    )
                })
                .on_click(cx.listener(|s, _, w, cx| s.show_connections(w, cx)))
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if selected {
                    t.text
                } else {
                    t.text.opacity(crate::theme::by_dpi(0.76, 0.90))
                })
                .child(icon(icons::HOME).size(px(14.)).text_color(if selected {
                    t.text.opacity(0.85)
                } else {
                    t.muted.opacity(0.8)
                }))
                .child(div().flex_1().min_w_0().truncate().child("Connections"))
                .when(total_hosts > 0, |el| {
                    el.child(
                        div()
                            .flex_none()
                            .text_size(px(11.))
                            .font_weight(FontWeight::NORMAL)
                            .text_color(t.faint)
                            .child(SharedString::from(total_hosts.to_string())),
                    )
                }),
        )
        .child(
            icon_button("new-connection", icons::PLUS, 24., 14.5, t)
                .icon_button_shortcut("New connection", new_key, t)
                .on_click(cx.listener(|s, _, w, cx| s.open_form(None, None, w, cx))),
        )
}

/// The session status dot, in a fixed slot so session titles line up.
pub(crate) fn status_dot(status: Option<Dot>, t: &Theme) -> impl IntoElement + use<> {
    let color: Option<(Hsla, bool)> = status.map(|d| {
        let alpha = match d {
            Dot::Idle => 0.8,
            Dot::Connected => 0.9,
            Dot::Connecting => 0.6,
            Dot::WaitingForInput => 0.9,
            Dot::Closed => 0.65,
        };
        (d.color(t).opacity(alpha), d.hollow())
    });
    div()
        .flex_none()
        .size(px(13.))
        .flex()
        .items_center()
        .justify_center()
        .when_some(color, |el, (c, hollow)| {
            let disc = div().size(px(crate::theme::fit(13., 6.))).rounded_full();
            el.child(if hollow {
                disc.border_1().border_color(c)
            } else {
                disc.bg(c)
            })
        })
}

fn footer(t: &Theme, cx: &mut Context<Shell>) -> impl IntoElement + use<> {
    let settings_key = crate::keymap::badge(
        cx.global::<crate::keymap::Keymap>()
            .combo(crate::keymap::ShortcutId::Settings),
    );
    div()
        .px(px(8.))
        .py(px(6.))
        .border_t_1()
        .border_color(t.hairline)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(4.))
        .child(
            div()
                .id("footer-sync")
                .h(px(28.))
                .px(px(10.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded_full()
                .cursor_pointer()
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.text.opacity(crate::theme::by_dpi(0.72, 0.88)))
                .hover_fade("footer-sync", gpui::transparent_black(), t.row_hover)
                .on_click(cx.listener(|s, _, w, cx| s.open_settings_at_sync(w, cx)))
                .child(
                    icon(icons::CLOUD)
                        .size(px(14.))
                        .text_color(t.muted.opacity(0.8)),
                )
                .child("Sync"),
        )
        .child(
            icon_button("footer-settings", icons::SETTINGS, 28., 14.5, t)
                .icon_button_shortcut("Settings", settings_key, t)
                .on_click(cx.listener(|s, _, w, cx| s.toggle_settings(w, cx))),
        )
}

pub fn icon_button(
    id: impl Into<gpui::ElementId>,
    path: &'static str,
    box_size: f32,
    icon_size: f32,
    t: &Theme,
) -> gpui::Stateful<gpui::Div> {
    let id = id.into();
    let key = format!("icon-button-{id}");
    div()
        .id(id)
        .flex_none()
        .size(px(box_size))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .hover_fade(key, gpui::transparent_black(), t.ink(0.11))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            icon(path)
                .size(px(crate::theme::fit(box_size, icon_size)))
                .text_color(t.muted),
        )
}

/// `user@host` with the port only when it is not 22, as `ssh` would be typed.
pub fn address(host: &HostEntry) -> String {
    let user = host
        .user
        .as_deref()
        .map(|u| format!("{u}@"))
        .unwrap_or_default();
    match host.port {
        22 => format!("{user}{}", host.host_name),
        port => format!("{user}{}:{port}", host.host_name),
    }
}

/// The meta that fits in a row `inner` px wide at `size` px text: the address, else the host
/// without its port, else nothing. An address is never cut, so an IP never loses an octet; the
/// full text stays in the row's hover tip. Digits in Geist run about 0.6 em.
#[cfg(test)]
fn fit_meta(host: &HostEntry, inner: f32, size: f32) -> Option<String> {
    let fits = |s: &str| s.chars().count() as f32 * size * 0.6 <= inner;
    let full = short_address(host);
    if full.is_empty() {
        return None;
    }
    if fits(&full) {
        return Some(full);
    }
    (host.host_name != host.alias && fits(&host.host_name)).then(|| host.host_name.clone())
}

/// The trailing meta: just the host (and a non-default port), as the user is usually the same.
/// Empty when it would only repeat the name (configs that set HostName to the alias).
#[cfg(test)]
fn short_address(host: &HostEntry) -> String {
    let meta = match host.port {
        22 => host.host_name.clone(),
        port => format!("{}:{port}", host.host_name),
    };
    if meta == host.alias {
        String::new()
    } else {
        meta
    }
}

#[cfg(test)]
#[path = "sidebar_tests.rs"]
mod tests;
