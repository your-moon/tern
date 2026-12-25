//! Scalable Master-Detail Connections Directory (Linear × OrbStack × Things 3):
//! fixed editorial header, faceted filter bar (`All / Active / Recent`, group tabs, sort,
//! inline fuzzy/tag search), `gpui::uniform_list` virtualization for 500+ hosts, and a docked
//! contextual Host Inspector on the right.

use std::collections::{HashMap, HashSet};

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px, uniform_list,
};

use super::host_inspector::{
    group_tab, render_empty_directory, render_group_row, render_host_row, render_no_matches,
};
use super::hostlist::{OverviewScope, OverviewSort};
use super::*;
use crate::hover::HoverFade as _;
use crate::icons::{self, icon};
use crate::picker;

#[derive(Debug, Clone)]
enum DirectoryRow {
    GroupHeader {
        name: String,
        count: usize,
        collapsed: bool,
        live_count: usize,
        live_dot: Option<Dot>,
    },
    Host {
        ix: usize,
        grouped: bool,
    },
}

impl Shell {
    pub(crate) fn show_connections(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_settings(window, cx);
        self.intro_entered = true;
        self.error = None;
        self.renaming = None;
        self.active = self.tabs.len();
        self.workspaces.empty = None;
        self.persist_tabs();
        self.restore_focus(window, cx);
    }

    pub(super) fn showing_connections_overview(&self) -> bool {
        self.settings_page.is_none()
            && self.picker.is_none()
            && self.form.is_none()
            && self.import.is_none()
            && self.theme_picker.is_none()
            && self.context_menu.is_none()
            && self.tabs.get(self.active).is_none()
            && self.workspaces.empty.is_none()
            && self.error.is_none()
            && (self.intro_entered || !self.hosts.is_empty() || !self.tabs.is_empty())
    }

    /// Computes the visible rows of the Connections Directory so both rendering and keyboard
    /// navigation share the exact same ordering and grouping.
    fn compute_directory_rows(
        &self,
        query: &str,
        live: &HashMap<String, (Dot, usize)>,
        layout: &sidebar::Layout,
    ) -> (Vec<DirectoryRow>, usize, String) {
        let parsed = picker::parse_query(query);
        let active_aliases: HashSet<&str> = live.keys().map(String::as_str).collect();
        let recent_list = self.recent_aliases();
        let recent_rank: HashMap<&str, usize> = recent_list
            .iter()
            .enumerate()
            .map(|(rank, a)| (a.as_str(), rank))
            .collect();
        let ov = &self.hostlist.overview;

        let mut matched: Vec<usize> = self
            .connections
            .iter()
            .enumerate()
            .filter_map(|(ix, conn)| {
                let is_active = active_aliases.contains(conn.name.as_str());
                match ov.scope {
                    OverviewScope::All => {}
                    OverviewScope::Active if !is_active => return None,
                    OverviewScope::Recent
                        if !recent_rank.contains_key(conn.name.as_str()) && !is_active =>
                    {
                        return None;
                    }
                    _ => {}
                }
                if let Some(selected_group) = &ov.group
                    && conn.group.as_deref() != Some(selected_group.as_str())
                {
                    return None;
                }
                parsed.matches(conn, is_active).then_some(ix)
            })
            .collect();

        let searching = !parsed.text.is_empty();
        if searching {
            let sub_names: Vec<&str> = matched
                .iter()
                .map(|&ix| self.connections[ix].name.as_str())
                .collect();
            let sub_labels: Vec<String> = matched
                .iter()
                .map(|&ix| sidebar::search_label(&self.connections[ix]))
                .collect();
            matched = picker::rank_named(&parsed.text, &sub_names, &sub_labels)
                .into_iter()
                .map(|pos| matched[pos])
                .collect();
        } else {
            match ov.sort {
                OverviewSort::Name => {
                    matched.sort_by(|&a, &b| {
                        self.connections[a]
                            .name
                            .to_ascii_lowercase()
                            .cmp(&self.connections[b].name.to_ascii_lowercase())
                    });
                }
                OverviewSort::Recent => {
                    matched.sort_by_key(|&ix| {
                        let name = self.connections[ix].name.as_str();
                        let active_prio = if active_aliases.contains(name) { 0 } else { 1 };
                        let rec = recent_rank.get(name).copied().unwrap_or(usize::MAX);
                        (active_prio, rec, ix)
                    });
                }
                OverviewSort::Group => {}
            }
        }

        let matched_count = matched.len();
        let show_grouped = !searching && ov.sort == OverviewSort::Group && ov.group.is_none();
        let rows: Vec<DirectoryRow> = if show_grouped {
            let matched_set: HashSet<usize> = matched.iter().copied().collect();
            let mut out = Vec::with_capacity(matched.len() + layout.groups.len());
            for &ix in &layout.ungrouped {
                if matched_set.contains(&ix) {
                    out.push(DirectoryRow::Host { ix, grouped: false });
                }
            }
            for (name, indices) in &layout.groups {
                let members: Vec<usize> = indices
                    .iter()
                    .copied()
                    .filter(|ix| matched_set.contains(ix))
                    .collect();
                if members.is_empty() {
                    continue;
                }
                let collapsed = ov.collapsed_groups.contains(name);
                let live_dots: Vec<Dot> = members
                    .iter()
                    .filter_map(|&ix| live.get(&self.connections[ix].name).map(|(d, _)| *d))
                    .collect();
                let live_count = live_dots.len();
                let live_dot = live_dots
                    .into_iter()
                    .find(|d| *d == Dot::Connected)
                    .or_else(|| {
                        members
                            .iter()
                            .filter_map(|&ix| live.get(&self.connections[ix].name).map(|(d, _)| *d))
                            .next()
                    });
                out.push(DirectoryRow::GroupHeader {
                    name: name.clone(),
                    count: members.len(),
                    collapsed,
                    live_count,
                    live_dot,
                });
                if !collapsed {
                    for ix in members {
                        out.push(DirectoryRow::Host { ix, grouped: true });
                    }
                }
            }
            out
        } else {
            matched
                .into_iter()
                .map(|ix| DirectoryRow::Host { ix, grouped: false })
                .collect()
        };
        (rows, matched_count, parsed.text)
    }

    /// Moves the directory selection by `delta` visible hosts, opening the Inspector and
    /// scrolling the `uniform_list` to keep the focused row in view.
    fn step_overview_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let query = self.overview_query(cx);
        let live = self.live_host_status(cx);
        let layout = sidebar::layout(&self.connections);
        let (rows, _, _) = self.compute_directory_rows(&query, &live, &layout);
        let visible: Vec<(usize, usize)> = rows
            .iter()
            .enumerate()
            .filter_map(|(slot, row)| match row {
                DirectoryRow::Host { ix, .. } => Some((slot, *ix)),
                DirectoryRow::GroupHeader { .. } => None,
            })
            .collect();
        if visible.is_empty() {
            return;
        }
        let next_pos = match self
            .hostlist
            .overview
            .selected
            .and_then(|cur| visible.iter().position(|(_, ix)| *ix == cur))
        {
            Some(pos) => crate::tabs::step(pos, visible.len(), delta),
            None if delta < 0 => visible.len() - 1,
            None => 0,
        };
        let (slot, host_ix) = visible[next_pos];
        self.hostlist.overview.selected = Some(host_ix);
        self.hostlist.overview.inspector_open = true;
        self.hostlist
            .overview
            .scroll
            .scroll_to_item(slot, gpui::ScrollStrategy::Nearest);
        cx.notify();
    }

    /// Returns the currently selected host if it is visible in the current filtered rows, else
    /// falls back to the first visible host so the Inspector and `c`/`e`/`↵` never target a
    /// hidden host.
    fn active_visible_host(&self, rows: &[DirectoryRow]) -> Option<usize> {
        let mut first = None;
        for row in rows {
            if let DirectoryRow::Host { ix, .. } = *row {
                if self.hostlist.overview.selected == Some(ix) {
                    return Some(ix);
                }
                first.get_or_insert(ix);
            }
        }
        first
    }

    fn connect_selected_overview(
        &mut self,
        new_tab: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let query = self.overview_query(cx);
        let live = self.live_host_status(cx);
        let layout = sidebar::layout(&self.connections);
        let (rows, _, _) = self.compute_directory_rows(&query, &live, &layout);
        let chosen = self.active_visible_host(&rows);
        let Some(host) = chosen.and_then(|ix| self.hosts.get(ix).cloned()) else {
            return;
        };
        if new_tab {
            self.open_new_tab(&host, window, cx);
        } else {
            self.select_connection(&host.alias, window, cx);
        }
    }

    /// Keyboard-first navigation inside the directory filter box (`↑/↓`, `↵`, `⌘↵`, `Esc`).
    /// `Escape` returns focus to the directory immediately so `j`/`k`/`i`/`c`/`e` work without
    /// typing into the search box.
    fn on_overview_search_key(
        &mut self,
        event: &gpui::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let primary = if cfg!(target_os = "macos") {
            event.keystroke.modifiers.platform
        } else {
            event.keystroke.modifiers.control
        };
        match event.keystroke.key.as_str() {
            "down" => self.step_overview_selection(1, cx),
            "up" => self.step_overview_selection(-1, cx),
            "enter" => self.connect_selected_overview(primary, window, cx),
            "escape" => {
                window.focus(&self.focus, cx);
                cx.notify();
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    /// Linear-style keyboard-first navigation when the Connections Directory has focus.
    pub(super) fn on_overview_key(
        &mut self,
        event: &gpui::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.showing_connections_overview() || !self.focus.is_focused(window) {
            return false;
        }
        let m = &event.keystroke.modifiers;
        let primary = if cfg!(target_os = "macos") {
            m.platform
        } else {
            m.control
        };
        let plain = !m.control && !m.alt && !m.platform;
        match event.keystroke.key.as_str() {
            "down" => self.step_overview_selection(1, cx),
            "up" => self.step_overview_selection(-1, cx),
            "j" if plain && !m.shift => self.step_overview_selection(1, cx),
            "k" if plain && !m.shift => self.step_overview_selection(-1, cx),
            "enter" => self.connect_selected_overview(primary, window, cx),
            "/" if plain && !m.shift => {
                let focus = self.hostlist.overview.search.focus_handle(cx);
                window.focus(&focus, cx);
            }
            "i" if plain && !m.shift => {
                if self.hostlist.overview.inspector_open {
                    self.close_overview_inspector(cx);
                } else if self.hostlist.overview.selected.is_some() {
                    self.hostlist.overview.inspector_open = true;
                    cx.notify();
                } else {
                    self.step_overview_selection(1, cx);
                }
            }
            "e" if plain && !m.shift => {
                let query = self.overview_query(cx);
                let live = self.live_host_status(cx);
                let layout = sidebar::layout(&self.connections);
                let (rows, _, _) = self.compute_directory_rows(&query, &live, &layout);
                if let Some(ix) = self.active_visible_host(&rows) {
                    let draft = self.connection(ix);
                    self.open_form(Some(ix), draft, window, cx);
                }
            }
            "c" if plain && !m.shift => {
                let query = self.overview_query(cx);
                let live = self.live_host_status(cx);
                let layout = sidebar::layout(&self.connections);
                let (rows, _, _) = self.compute_directory_rows(&query, &live, &layout);
                if let Some(ix) = self.active_visible_host(&rows) {
                    self.copy_ssh_command(ix, cx);
                }
            }
            "escape" if plain => {
                if !self.overview_query(cx).is_empty() {
                    self.clear_overview_search(cx);
                } else if self.hostlist.overview.inspector_open {
                    self.close_overview_inspector(cx);
                } else {
                    self.set_overview_scope(OverviewScope::All, cx);
                    self.set_overview_group(None, cx);
                }
            }
            _ => return false,
        }
        true
    }

    pub(super) fn connections_overview(
        &self,
        _window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = self.theme;
        let query = self.overview_query(cx);
        let live = self.live_host_status(cx);
        let ov = &self.hostlist.overview;
        let layout = sidebar::layout(&self.connections);
        let total_hosts = self.connections.len();
        let live_host_count = live.len();
        let (rows, matched_count, highlight_query) =
            self.compute_directory_rows(&query, &live, &layout);

        let summary = if live_host_count > 0 {
            format!("{total_hosts} hosts · {live_host_count} live")
        } else if total_hosts == 1 {
            "1 host".to_owned()
        } else {
            format!("{total_hosts} hosts")
        };

        let header = div()
            .flex_none()
            .px(px(28.))
            .pt(px(20.))
            .pb(px(14.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(16.))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(px(10.))
                    .child(
                        div()
                            .text_size(px(22.))
                            .line_height(px(26.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text)
                            .child("Connections"),
                    )
                    .when(total_hosts > 0, |el| {
                        el.child(
                            div()
                                .text_size(px(12.5))
                                .text_color(t.faint)
                                .child(SharedString::from(summary)),
                        )
                    }),
            )
            .child(
                crate::ds::glass_pill(&t, 34.)
                    .p(px(3.))
                    .gap(px(4.))
                    .shadow_sm()
                    .child(
                        div()
                            .id("overview-import")
                            .h_full()
                            .px(px(11.))
                            .rounded_full()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .cursor_pointer()
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.muted)
                            .hover_fade("ov-import", gpui::transparent_black(), t.row_hover)
                            .on_click(cx.listener(|s, _, w, cx| s.open_import(w, cx)))
                            .child("Import"),
                    )
                    .child(
                        div()
                            .id("overview-new")
                            .h_full()
                            .px(px(12.))
                            .rounded_full()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .cursor_pointer()
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.text)
                            .hover_fade("ov-new", t.row_active, t.ink(0.16))
                            .on_click(cx.listener(|s, _, w, cx| s.open_form(None, None, w, cx)))
                            .child(icon(icons::PLUS).size(px(13.)).text_color(t.text))
                            .child("New"),
                    ),
            );

        let scope_tab = |id: &'static str,
                         label: SharedString,
                         target: OverviewScope,
                         selected: bool,
                         cx: &mut Context<Self>| {
            div()
                .id(id)
                .h(px(24.))
                .px(px(10.))
                .rounded_full()
                .when(selected && t.high_contrast, |el| {
                    el.border_1().border_color(t.glass_rim())
                })
                .flex()
                .items_center()
                .cursor_pointer()
                .text_size(px(11.5))
                .font_weight(if selected {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if selected { t.text } else { t.muted })
                .when(selected, |el| el.bg(t.popup))
                .when(!selected, |el| {
                    el.hover_fade(
                        format!("ov-scope-{id}"),
                        gpui::transparent_black(),
                        t.row_hover,
                    )
                })
                .on_click(cx.listener(move |s, _, _, cx| s.set_overview_scope(target, cx)))
                .child(label)
        };

        let active_label: SharedString = if live_host_count > 0 {
            format!("Active {live_host_count}").into()
        } else {
            "Active".into()
        };
        let has_query = !query.trim().is_empty();
        let controls = div()
            .flex_none()
            .px(px(28.))
            .pb(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w(px(180.))
                    .h(px(32.))
                    .px(px(12.))
                    .rounded_full()
                    .border_1()
                    .border_color(t.glass_rim())
                    .bg(t.field_fill())
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .text_size(px(12.))
                    .on_key_down(cx.listener(Shell::on_overview_search_key))
                    .child(icon(icons::SEARCH).size(px(13.)).text_color(t.muted))
                    .child(div().flex_1().min_w_0().child(ov.search.clone()))
                    .when(has_query, |el| {
                        el.child(
                            div()
                                .flex_none()
                                .text_size(px(11.))
                                .text_color(t.faint)
                                .child(SharedString::from(format!(
                                    "{matched_count}/{total_hosts}"
                                ))),
                        )
                    })
                    .when(has_query, |el| {
                        el.child(
                            div()
                                .id("overview-search-clear")
                                .flex_none()
                                .size(px(16.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded_full()
                                .cursor_pointer()
                                .hover(|el| el.bg(t.row_active))
                                .on_click(cx.listener(|s, _, _, cx| s.clear_overview_search(cx)))
                                .child(icon(icons::CLOSE).size(px(11.)).text_color(t.muted)),
                        )
                    }),
            )
            .child(
                div()
                    .flex_none()
                    .p(px(2.))
                    .rounded_full()
                    .border_1()
                    .border_color(t.hairline)
                    .bg(t.field_fill())
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .child(scope_tab(
                        "ov-all",
                        "All".into(),
                        OverviewScope::All,
                        ov.scope == OverviewScope::All,
                        cx,
                    ))
                    .child(scope_tab(
                        "ov-active",
                        active_label,
                        OverviewScope::Active,
                        ov.scope == OverviewScope::Active,
                        cx,
                    ))
                    .child(scope_tab(
                        "ov-recent",
                        "Recent".into(),
                        OverviewScope::Recent,
                        ov.scope == OverviewScope::Recent,
                        cx,
                    )),
            )
            .child(
                div()
                    .id("overview-sort")
                    .flex_none()
                    .h(px(30.))
                    .px(px(12.))
                    .rounded_full()
                    .border_1()
                    .border_color(t.hairline)
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .cursor_pointer()
                    .text_size(px(11.5))
                    .text_color(t.muted)
                    .hover_fade("overview-sort", gpui::transparent_black(), t.row_hover)
                    .on_click(cx.listener(|s, _, _, cx| s.cycle_overview_sort(cx)))
                    .child(div().text_color(t.faint).child("Sort"))
                    .child(
                        div()
                            .text_color(t.text)
                            .font_weight(FontWeight::MEDIUM)
                            .child(ov.sort.label()),
                    ),
            );

        let show_group_tabs =
            total_hosts > 0 && !layout.groups.is_empty() && ov.scope != OverviewScope::Active;
        let parsed_for_counts = picker::parse_query(&query);
        let active_set_for_counts: HashSet<&str> = live.keys().map(String::as_str).collect();
        let group_strip = show_group_tabs.then(|| {
            let mut strip = div()
                .id("overview-group-tabs")
                .flex_none()
                .px(px(28.))
                .pb(px(10.))
                .border_b_1()
                .border_color(t.hairline)
                .flex()
                .items_center()
                .gap(px(4.))
                .overflow_x_scroll();
            let all_selected = ov.group.is_none();
            let all_count = if has_query {
                self.connections
                    .iter()
                    .filter(|c| {
                        parsed_for_counts
                            .matches(c, active_set_for_counts.contains(c.name.as_str()))
                    })
                    .count()
            } else {
                total_hosts
            };
            strip = strip.child(group_tab(
                "ov-grp-all",
                "All groups".into(),
                all_count,
                all_selected,
                None,
                &t,
                cx,
            ));
            for (ix, (name, indices)) in layout.groups.iter().enumerate() {
                let selected = ov.group.as_deref() == Some(name.as_str());
                let count = if has_query {
                    indices
                        .iter()
                        .filter(|&&i| {
                            let c = &self.connections[i];
                            parsed_for_counts
                                .matches(c, active_set_for_counts.contains(c.name.as_str()))
                        })
                        .count()
                } else {
                    indices.len()
                };
                strip = strip.child(group_tab(
                    ("ov-grp", ix),
                    SharedString::from(name.clone()),
                    count,
                    selected,
                    Some(name.clone()),
                    &t,
                    cx,
                ));
            }
            strip
        });

        let selected_host = self.active_visible_host(&rows);
        let list_area: AnyElement = if total_hosts == 0 {
            render_empty_directory(&t, cx)
        } else if rows.is_empty() {
            render_no_matches(&t, cx)
        } else {
            let rows_owned = rows;
            let live_owned = live;
            let show_group_badge = ov.group.is_none();
            let theme = t;
            uniform_list(
                "overview-directory",
                rows_owned.len(),
                cx.processor(move |shell, range: std::ops::Range<usize>, _, cx| {
                    range
                        .map(|slot| match &rows_owned[slot] {
                            DirectoryRow::GroupHeader {
                                name,
                                count,
                                collapsed,
                                live_count,
                                live_dot,
                            } => render_group_row(
                                slot,
                                name,
                                *count,
                                *collapsed,
                                *live_count,
                                *live_dot,
                                &theme,
                                cx,
                            ),
                            DirectoryRow::Host { ix, grouped } => render_host_row(
                                shell,
                                slot,
                                *ix,
                                *grouped,
                                show_group_badge,
                                selected_host == Some(*ix),
                                live_owned.get(&shell.hosts[*ix].alias).copied(),
                                &highlight_query,
                                &theme,
                                cx,
                            ),
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(&ov.scroll)
            .flex_1()
            .w_full()
            .h_full()
            .min_h_0()
            .px(px(20.))
            .py(px(6.))
            .into_any_element()
        };

        let inspector = ov
            .inspector_open
            .then_some(selected_host)
            .flatten()
            .and_then(|ix| self.render_host_inspector(ix, cx));

        div()
            .id("connections-page")
            .size_full()
            .flex()
            .flex_col()
            .child(header)
            .when(total_hosts > 0, |el| el.child(controls))
            .when_some(group_strip, |el, strip| el.child(strip))
            .when(!show_group_tabs && total_hosts > 0, |el| {
                el.child(div().flex_none().h(px(1.)).bg(t.hairline))
            })
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .flex()
                            .flex_col()
                            .child(list_area),
                    )
                    .when_some(inspector, |el, pane| el.child(pane)),
            )
            .into_any_element()
    }
}
