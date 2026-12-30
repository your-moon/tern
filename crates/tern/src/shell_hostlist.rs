// Adapted from zeron crates/ui/src/popover.rs (search_input_frame) (MIT), see sidebar.rs.
//! The sidebar & Connections Directory's moving parts: search boxes, recent hosts, folded
//! group folders, virtualized scroll handles, overview filters/inspector state, and ⌘K order.
//!
//! Hosts connected to lately, newest first, in `recent.json`. It is per device (when you
//! last used a host here), so it is not synced.

use std::collections::{HashMap, HashSet};
use std::io;
use std::path::Path;

use gpui::{
    AppContext, ClipboardItem, Context, Entity, Focusable, IntoElement, ScrollStrategy,
    Subscription, UniformListScrollHandle, Window, actions,
};
use serde::{Deserialize, Serialize};

use super::{Shell, ToastKind};
use crate::connections::{self, Connection};
use crate::indicator::Dot;
use crate::picker;
use crate::sidebar;
use crate::tabs::TabInfo;
use crate::text_input::{InputColors, TextInput};
use crate::theme::Theme;

actions!(tern, [FocusHostSearch]);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum OverviewScope {
    #[default]
    All,
    Active,
    Recent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum OverviewSort {
    #[default]
    Group,
    Recent,
    Name,
}

impl OverviewSort {
    pub(super) fn next(self) -> Self {
        match self {
            Self::Group => Self::Recent,
            Self::Recent => Self::Name,
            Self::Name => Self::Group,
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Group => "Group",
            Self::Recent => "Recent",
            Self::Name => "Name",
        }
    }
}

pub(super) struct OverviewState {
    pub search: Entity<TextInput>,
    pub scope: OverviewScope,
    pub group: Option<String>,
    pub sort: OverviewSort,
    pub selected: Option<usize>,
    pub inspector_open: bool,
    pub collapsed_groups: Vec<String>,
    pub scroll: UniformListScrollHandle,
    _repaint: Subscription,
}

impl OverviewState {
    fn new(colors: InputColors, cx: &mut Context<Shell>) -> Self {
        let search = cx.new(|cx| {
            TextInput::new(
                "Filter hosts, #tag, g:group, IP…".to_owned(),
                false,
                colors,
                cx,
            )
        });
        let repaint = cx.observe(&search, |shell, _, cx| {
            shell
                .hostlist
                .overview
                .scroll
                .scroll_to_item(0, ScrollStrategy::Top);
            cx.notify();
        });
        Self {
            search,
            scope: OverviewScope::All,
            group: None,
            sort: OverviewSort::Group,
            selected: None,
            inspector_open: false,
            collapsed_groups: Vec::new(),
            scroll: UniformListScrollHandle::new(),
            _repaint: repaint,
        }
    }
}

pub(super) struct HostList {
    pub search: Entity<TextInput>,
    pub search_active: usize,
    pub collapsed_groups: Vec<String>,
    pub sidebar_scroll: UniformListScrollHandle,
    pub overview: OverviewState,
    pub recent: Recent,
    _repaint: Subscription,
}

impl HostList {
    pub fn new(t: &Theme, recent: Recent, cx: &mut Context<Shell>) -> Self {
        let colors = InputColors {
            text: t.text,
            placeholder: t.faint,
            cursor: t.accent,
            selection: t.accent.opacity(0.35),
        };
        let search = cx.new(|cx| TextInput::new("Search hosts", false, colors, cx));
        // The list under the box re-filters on every keystroke and resets selection to top.
        let repaint = cx.observe(&search, |shell, _, cx| {
            shell.hostlist.search_active = 0;
            shell
                .hostlist
                .sidebar_scroll
                .scroll_to_item(0, ScrollStrategy::Top);
            cx.notify();
        });
        let overview = OverviewState::new(colors, cx);
        Self {
            search,
            search_active: 0,
            collapsed_groups: Vec::new(),
            sidebar_scroll: UniformListScrollHandle::new(),
            overview,
            recent,
            _repaint: repaint,
        }
    }
}

impl Shell {
    pub(super) fn showing_intro(&self) -> bool {
        !self.intro_entered
            && self.settings_page.is_none()
            && self.hosts.is_empty()
            && self.tabs.is_empty()
            && self.error.is_none()
            && self.settings.wallpaper.is_none()
    }

    pub(super) fn search_query(&self, cx: &gpui::App) -> String {
        self.hostlist.search.read(cx).text().to_owned()
    }

    pub(super) fn overview_query(&self, cx: &gpui::App) -> String {
        self.hostlist.overview.search.read(cx).text().to_owned()
    }

    pub(super) fn render_sidebar(
        &self,
        infos: &[TabInfo],
        active_alias: Option<&str>,
        t: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let query = self.search_query(cx);
        sidebar::render(
            &sidebar::SidebarState {
                hosts: &self.hosts,
                connections: &self.connections,
                open: infos,
                active_alias,
                active_index: infos.get(self.active).map(|_| self.active),
                collapsed_connections: &self.workspaces.collapsed,
                width: self.settings.sidebar_width,
                collapsed_groups: &self.hostlist.collapsed_groups,
                query: &query,
                search_active: self.hostlist.search_active,
                search: &self.hostlist.search,
                scroll: &self.hostlist.sidebar_scroll,
            },
            t,
            cx,
        )
    }

    /// Moves the caret into the sidebar's search box, opening the sidebar and leaving
    /// Settings first when needed.
    pub(super) fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_settings(window, cx);
        self.intro_entered = true;
        self.picker = None;
        if self.settings.sidebar_collapsed {
            self.toggle_sidebar(false, cx);
        }
        let focus = self.hostlist.search.focus_handle(cx);
        window.focus(&focus, cx);
        cx.notify();
    }

    pub(crate) fn clear_search(&mut self, cx: &mut Context<Self>) {
        self.hostlist.search_active = 0;
        self.hostlist
            .search
            .update(cx, |input, cx| input.set_text("", cx));
    }

    /// Escape clears the query and gives the terminal its keys back; arrows move through results;
    /// Enter connects to the highlighted match.
    pub(crate) fn on_search_key(
        &mut self,
        event: &gpui::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let query = self.search_query(cx);
        match event.keystroke.key.as_str() {
            "escape" => {
                self.clear_search(cx);
                self.restore_focus(window, cx);
            }
            "down" if !query.trim().is_empty() => {
                let len = sidebar::search(&query, &self.connections).len();
                if len > 0 {
                    self.hostlist.search_active =
                        crate::tabs::step(self.hostlist.search_active, len, 1);
                    self.hostlist
                        .sidebar_scroll
                        .scroll_to_item(self.hostlist.search_active, ScrollStrategy::Nearest);
                    cx.notify();
                }
            }
            "up" if !query.trim().is_empty() => {
                let len = sidebar::search(&query, &self.connections).len();
                if len > 0 {
                    self.hostlist.search_active =
                        crate::tabs::step(self.hostlist.search_active, len, -1);
                    self.hostlist
                        .sidebar_scroll
                        .scroll_to_item(self.hostlist.search_active, ScrollStrategy::Nearest);
                    cx.notify();
                }
            }
            "enter" => {
                let found = sidebar::search(&query, &self.connections);
                let chosen = found
                    .get(
                        self.hostlist
                            .search_active
                            .min(found.len().saturating_sub(1)),
                    )
                    .copied();
                let alias = chosen.map(|ix| self.hosts[ix].alias.clone()).or_else(|| {
                    let infos = self.tab_infos(cx);
                    sidebar::unsaved_matches(&query, &self.hosts, &infos)
                        .first()
                        .map(|&ix| infos[ix].alias.clone())
                });
                if let Some(alias) = alias {
                    self.clear_search(cx);
                    self.select_connection(&alias, window, cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    pub(crate) fn toggle_group(&mut self, name: &str, cx: &mut Context<Self>) {
        let folded = &mut self.hostlist.collapsed_groups;
        match folded.iter().position(|g| g == name) {
            Some(at) => {
                folded.remove(at);
            }
            None => folded.push(name.to_owned()),
        }
        cx.notify();
    }

    /// Collapses every sidebar folder if any is open; expands all when all are already folded.
    pub(crate) fn toggle_all_groups(&mut self, cx: &mut Context<Self>) {
        let layout = sidebar::layout(&self.connections);
        if sidebar::rows::all_groups_collapsed(&layout, &self.hostlist.collapsed_groups) {
            self.hostlist.collapsed_groups.clear();
        } else {
            self.hostlist.collapsed_groups = layout.groups.into_iter().map(|(g, _)| g).collect();
        }
        cx.notify();
    }

    pub(super) fn set_overview_scope(&mut self, scope: OverviewScope, cx: &mut Context<Self>) {
        self.hostlist.overview.scope = scope;
        self.hostlist
            .overview
            .scroll
            .scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    pub(crate) fn set_overview_group(&mut self, group: Option<String>, cx: &mut Context<Self>) {
        self.hostlist.overview.group = group;
        self.hostlist
            .overview
            .scroll
            .scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    pub(crate) fn cycle_overview_sort(&mut self, cx: &mut Context<Self>) {
        self.hostlist.overview.sort = self.hostlist.overview.sort.next();
        self.hostlist
            .overview
            .scroll
            .scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    pub(crate) fn clear_overview_search(&mut self, cx: &mut Context<Self>) {
        self.hostlist
            .overview
            .search
            .update(cx, |input, cx| input.set_text("", cx));
    }

    pub(crate) fn toggle_overview_group(&mut self, name: &str, cx: &mut Context<Self>) {
        let folded = &mut self.hostlist.overview.collapsed_groups;
        match folded.iter().position(|g| g == name) {
            Some(at) => {
                folded.remove(at);
            }
            None => folded.push(name.to_owned()),
        }
        cx.notify();
    }

    pub(crate) fn select_overview_host(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.hostlist.overview.selected = Some(ix);
        self.hostlist.overview.inspector_open = true;
        cx.notify();
    }

    pub(crate) fn close_overview_inspector(&mut self, cx: &mut Context<Self>) {
        self.hostlist.overview.inspector_open = false;
        cx.notify();
    }

    pub(crate) fn copy_ssh_command(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(host) = self.hosts.get(ix) else {
            return;
        };
        let target = match host.user.as_deref().filter(|u| !u.is_empty()) {
            Some(u) => format!("{u}@{}", host.host_name),
            None => host.host_name.clone(),
        };
        let cmd = match host.port {
            22 => format!("ssh {target}"),
            port => format!("ssh -p {port} {target}"),
        };
        cx.write_to_clipboard(ClipboardItem::new_string(cmd));
        self.notify_toast(
            ToastKind::Positive,
            format!("Copied SSH command for {}", host.alias),
            cx,
        );
    }

    pub(crate) fn connection_group(&self, ix: usize) -> Option<String> {
        self.connections.get(ix).and_then(|c| c.group.clone())
    }

    /// Live status dot + open tab count per alias for ⌘K and directory badges.
    pub(super) fn live_host_status(&self, cx: &gpui::App) -> HashMap<String, (Dot, usize)> {
        let infos = self.tab_infos(cx);
        let sessions = sidebar::rows::session_map(&infos);
        let mut out = HashMap::with_capacity(sessions.len());
        for (alias, tabs) in sessions {
            if let Some(dot) = sidebar::rows::strongest_dot(&tabs, &infos) {
                out.insert(alias.to_owned(), (dot, tabs.len()));
            }
        }
        out
    }

    /// Notes the connection time and writes `recent.json`; a failed write is only logged.
    pub(super) fn record_recent(&mut self, alias: &str) {
        self.hostlist.recent.touch(alias, now());
        if let Some(dir) = crate::settings::dir()
            && let Err(e) = self.hostlist.recent.save(&dir)
        {
            tracing::warn!(error = %e, "recent_save_failed");
        }
    }

    /// Hosts the ⌘K picker lists for its current query, applying `@active`, `#tag`, and `g:group`
    /// tokens before fuzzy ranking or recent/active ordering.
    pub fn picker_matches(&self, cx: &gpui::App) -> Vec<usize> {
        let labels: Vec<String> = self.connections.iter().map(sidebar::search_label).collect();
        let aliases: Vec<&str> = self.hosts.iter().map(|h| h.alias.as_str()).collect();
        let recent: Vec<&str> = self.hostlist.recent.aliases().collect();
        let active_aliases: HashSet<&str> = self.tabs.iter().map(|t| t.alias.as_str()).collect();
        let _ = cx;
        picker::order_filtered(
            &self.picker_query(),
            &self.connections,
            &labels,
            &aliases,
            &recent,
            &active_aliases,
        )
    }

    pub fn recent_aliases(&self) -> Vec<String> {
        self.hostlist.recent.aliases().map(str::to_owned).collect()
    }
}

impl Shell {
    /// Adds or replaces a connection and writes `hosts.json`.
    pub(super) fn store_connection(
        &mut self,
        editing: Option<usize>,
        connection: Connection,
    ) -> Result<(), String> {
        // A command typed in this form is approved by saving it.
        crate::password_command::approve_saved(&connection);
        let mut next = self.connections.clone();
        match editing.and_then(|ix| next.get_mut(ix)) {
            Some(slot) => *slot = connection,
            None => next.push(connection),
        }
        if let Some(dir) = crate::settings::dir() {
            connections::save(&dir, &next).map_err(|e| e.to_string())?;
        }
        self.connections = next;
        self.refresh_hosts();
        Ok(())
    }
}

const FILE_NAME: &str = "recent.json";
/// What is kept on disk.
pub const CAP: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub alias: String,
    /// Seconds since the Unix epoch.
    pub at: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recent {
    entries: Vec<Entry>,
}

impl Recent {
    /// Missing or unreadable file is an empty history; losing it costs nothing.
    pub fn load(dir: &Path) -> Self {
        std::fs::read_to_string(dir.join(FILE_NAME))
            .ok()
            .and_then(|text| serde_json::from_str::<Self>(&text).ok())
            .map(|mut r| {
                r.entries.sort_by_key(|e| std::cmp::Reverse(e.at));
                r.entries.truncate(CAP);
                r
            })
            .unwrap_or_default()
    }

    /// Temp file + rename.
    ///
    /// # Errors
    /// When the directory or file cannot be written.
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let path = dir.join(FILE_NAME);
        let tmp = path.with_extension("json.tmp");
        let json = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, &path)
    }

    /// Connecting again moves the alias to the front instead of listing it twice.
    pub fn touch(&mut self, alias: &str, at: u64) {
        self.entries.retain(|e| e.alias != alias);
        self.entries.insert(
            0,
            Entry {
                alias: alias.to_owned(),
                at,
            },
        );
        self.entries.truncate(CAP);
    }

    /// Aliases, newest first.
    pub fn aliases(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|e| e.alias.as_str())
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn aliases(r: &Recent) -> Vec<&str> {
        r.aliases().collect()
    }

    #[test]
    fn newest_first_and_a_repeat_moves_to_the_front() {
        let mut r = Recent::default();
        r.touch("web", 1);
        r.touch("db", 2);
        r.touch("cache", 3);
        assert_eq!(aliases(&r), ["cache", "db", "web"]);
        r.touch("web", 4);
        assert_eq!(aliases(&r), ["web", "cache", "db"]);
        assert_eq!(r.len(), 3);
    }

    #[test]
    fn the_list_is_capped_and_drops_the_oldest() {
        let mut r = Recent::default();
        for i in 0..(CAP + 5) {
            r.touch(&format!("h{i}"), i as u64);
        }
        assert_eq!(r.len(), CAP);
        assert_eq!(r.aliases().next(), Some("h24"));
        assert_eq!(r.aliases().last(), Some("h5"));
    }

    #[test]
    fn it_round_trips_and_a_bad_file_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Recent::load(dir.path()).len(), 0);
        let mut r = Recent::default();
        r.touch("a", 10);
        r.touch("b", 20);
        r.save(dir.path()).unwrap();
        assert_eq!(Recent::load(dir.path()), r);
        std::fs::write(dir.path().join(FILE_NAME), "{ nope").unwrap();
        assert_eq!(Recent::load(dir.path()).len(), 0);
    }

    #[test]
    fn a_hand_edited_file_is_sorted_and_capped_on_load() {
        let dir = tempfile::tempdir().unwrap();
        let entries: Vec<String> = (0..30)
            .map(|i| format!(r#"{{"alias":"h{i}","at":{i}}}"#))
            .collect();
        let json = format!(r#"{{"entries":[{}]}}"#, entries.join(","));
        std::fs::write(dir.path().join(FILE_NAME), json).unwrap();
        let r = Recent::load(dir.path());
        assert_eq!(r.len(), CAP);
        assert_eq!(r.aliases().next(), Some("h29"));
    }
}
