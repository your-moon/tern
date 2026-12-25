//! Pure row-flattening model for the virtualized sidebar tree and pinned Active dock.
//! Keeping every visible row a uniform height lets `gpui::uniform_list` render 500+ hosts
//! lazily at 120 FPS without rebuilding offscreen elements.

use std::collections::{HashMap, HashSet};

use tern_ssh::HostEntry;

use crate::connections::Connection;
use crate::indicator::Dot;
use crate::sidebar::{self, Layout};
use crate::tabs::TabInfo;

/// One workspace currently holding >= 1 open tab, pinned to the top of the sidebar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveWorkspace {
    pub alias: String,
    pub host_ix: Option<usize>,
    pub first_tab_ix: usize,
    pub session_count: usize,
    pub dot: Dot,
}

/// One uniform-height row inside the virtualized sidebar host list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidebarRow {
    GroupHeader {
        name: String,
        count: usize,
        collapsed: bool,
        active_dot: Option<Dot>,
    },
    Host {
        scope: &'static str,
        ix: usize,
        indented: bool,
        selected_search: bool,
    },
    Session {
        tab_ix: usize,
        ordinal: usize,
        total: usize,
        indented: bool,
    },
    Unsaved {
        tab_ix: usize,
    },
}

/// Groups open tabs by alias, preserving first-seen order.
pub fn session_map(open: &[TabInfo]) -> HashMap<&str, Vec<usize>> {
    let mut sessions: HashMap<&str, Vec<usize>> = HashMap::new();
    for (ix, tab) in open.iter().enumerate() {
        sessions.entry(tab.alias.as_str()).or_default().push(ix);
    }
    sessions
}

/// Distinct open workspaces in tab order, for the pinned Active dock at the top of the sidebar.
pub fn active_workspaces(hosts: &[HostEntry], open: &[TabInfo]) -> Vec<ActiveWorkspace> {
    let sessions = session_map(open);
    let mut seen: HashSet<&str> = HashSet::new();
    let mut out = Vec::new();
    for (tab_ix, tab) in open.iter().enumerate() {
        if !seen.insert(tab.alias.as_str()) {
            continue;
        }
        let tabs = sessions
            .get(tab.alias.as_str())
            .map_or(&[][..], Vec::as_slice);
        let dot = strongest_dot(tabs, open).unwrap_or(tab.dot);
        let host_ix = hosts.iter().position(|h| h.alias == tab.alias);
        out.push(ActiveWorkspace {
            alias: tab.alias.clone(),
            host_ix,
            first_tab_ix: tab_ix,
            session_count: tabs.len().max(1),
            dot,
        });
    }
    out
}

/// Priority dot for a host or group with multiple open tabs: prompt > connecting > connected >
/// idle > closed.
pub fn strongest_dot(tab_indices: &[usize], open: &[TabInfo]) -> Option<Dot> {
    tab_indices
        .iter()
        .filter_map(|&ix| open.get(ix).map(|t| t.dot))
        .max_by_key(|d| dot_rank(*d))
}

fn dot_rank(dot: Dot) -> u8 {
    match dot {
        Dot::Closed => 1,
        Dot::Idle => 2,
        Dot::Connected => 3,
        Dot::Connecting => 4,
        Dot::WaitingForInput => 5,
    }
}

/// True when every group in `layout` is currently collapsed.
pub fn all_groups_collapsed(layout: &Layout, collapsed_groups: &[String]) -> bool {
    !layout.groups.is_empty()
        && layout
            .groups
            .iter()
            .all(|(name, _)| collapsed_groups.contains(name))
}

/// Flattens the visible sidebar host tree into uniform-height rows ready for `uniform_list`.
#[allow(clippy::too_many_arguments)]
pub fn flatten(
    hosts: &[HostEntry],
    connections: &[Connection],
    open: &[TabInfo],
    collapsed_connections: &[String],
    collapsed_groups: &[String],
    query: &str,
    search_active: usize,
) -> Vec<SidebarRow> {
    let sessions = session_map(open);
    let unsaved = sidebar::unsaved_matches(query, hosts, open);
    let mut rows = Vec::new();

    let push_host = |rows: &mut Vec<SidebarRow>,
                     scope: &'static str,
                     ix: usize,
                     indented: bool,
                     selected_search: bool| {
        let alias = hosts[ix].alias.as_str();
        let live = sessions.get(alias).map_or(&[][..], Vec::as_slice);
        rows.push(SidebarRow::Host {
            scope,
            ix,
            indented,
            selected_search,
        });
        let only_default = matches!(live, [single] if open[*single].title.is_none());
        let show_children = !live.is_empty() && !only_default;
        let folded = collapsed_connections.iter().any(|name| name == alias);
        if show_children && !folded {
            for (ordinal, &tab_ix) in live.iter().enumerate() {
                rows.push(SidebarRow::Session {
                    tab_ix,
                    ordinal,
                    total: live.len(),
                    indented,
                });
            }
        }
    };

    if !query.trim().is_empty() {
        let active_aliases: HashSet<&str> = open.iter().map(|t| t.alias.as_str()).collect();
        let found = sidebar::search_with_active(query, connections, &active_aliases);
        let picked = search_active.min(found.len().saturating_sub(1));
        for (pos, &ix) in found.iter().enumerate() {
            push_host(&mut rows, "found", ix, false, pos == picked);
        }
        for tab_ix in unsaved {
            let alias = open[tab_ix].alias.as_str();
            let live = sessions.get(alias).map_or(&[][..], Vec::as_slice);
            rows.push(SidebarRow::Unsaved { tab_ix });
            let only_default = matches!(live, [single] if open[*single].title.is_none());
            let show_children = !live.is_empty() && !only_default;
            let folded = collapsed_connections.iter().any(|name| name == alias);
            if show_children && !folded {
                for (ordinal, &child_ix) in live.iter().enumerate() {
                    rows.push(SidebarRow::Session {
                        tab_ix: child_ix,
                        ordinal,
                        total: live.len(),
                        indented: false,
                    });
                }
            }
        }
    } else if !hosts.is_empty() {
        let layout = sidebar::layout(connections);
        for &ix in &layout.ungrouped {
            push_host(&mut rows, "host", ix, false, false);
        }
        for (name, indices) in &layout.groups {
            let folded = collapsed_groups.contains(name);
            let group_tabs: Vec<usize> = indices
                .iter()
                .flat_map(|&ix| {
                    sessions
                        .get(hosts[ix].alias.as_str())
                        .into_iter()
                        .flatten()
                        .copied()
                })
                .collect();
            rows.push(SidebarRow::GroupHeader {
                name: name.clone(),
                count: indices.len(),
                collapsed: folded,
                active_dot: strongest_dot(&group_tabs, open),
            });
            if !folded {
                for &ix in indices {
                    push_host(&mut rows, "host", ix, true, false);
                }
            }
        }
    }

    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conn(name: &str, group: Option<&str>) -> Connection {
        Connection {
            name: name.into(),
            host: "10.0.0.1".into(),
            port: 22,
            user: "deploy".into(),
            group: group.map(Into::into),
            ..Connection::default()
        }
    }

    fn tab(alias: &str, dot: Dot, title: Option<&str>) -> TabInfo {
        TabInfo {
            alias: alias.into(),
            title: title.map(Into::into),
            logging: false,
            broadcast: false,
            dot,
            rename: None,
        }
    }

    #[test]
    fn collapsed_group_carries_its_live_session_dot_and_hides_children() {
        let conns = vec![
            conn("db-1", Some("Databases")),
            conn("db-2", Some("Databases")),
            conn("web-1", None),
        ];
        let hosts: Vec<HostEntry> = conns.iter().map(Connection::entry).collect();
        let open = vec![tab("db-1", Dot::Connected, None)];
        let rows = flatten(&hosts, &conns, &open, &[], &["Databases".into()], "", 0);
        assert_eq!(
            rows,
            vec![
                SidebarRow::Host {
                    scope: "host",
                    ix: 2,
                    indented: false,
                    selected_search: false,
                },
                SidebarRow::GroupHeader {
                    name: "Databases".into(),
                    count: 2,
                    collapsed: true,
                    active_dot: Some(Dot::Connected),
                },
            ]
        );
    }

    #[test]
    fn active_workspaces_deduplicates_sessions_and_keeps_strongest_dot() {
        let conns = [conn("api", Some("Prod"))];
        let hosts: Vec<HostEntry> = conns.iter().map(Connection::entry).collect();
        let open = vec![
            tab("api", Dot::Idle, Some("logs")),
            tab("api", Dot::WaitingForInput, Some("deploy")),
            tab("temp", Dot::Connected, None),
        ];
        let active = active_workspaces(&hosts, &open);
        assert_eq!(active.len(), 2);
        assert_eq!(active[0].alias, "api");
        assert_eq!(active[0].session_count, 2);
        assert_eq!(active[0].dot, Dot::WaitingForInput);
        assert_eq!(active[0].host_ix, Some(0));
        assert_eq!(active[1].alias, "temp");
        assert_eq!(active[1].host_ix, None);
    }
}
