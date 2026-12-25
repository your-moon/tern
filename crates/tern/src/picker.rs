// Adapted from zeron crates/ui/src/shell/command_palette.rs (palette card, header, footer,
// overlay) and crates/engine/src/repos.rs (nucleo ranking) (MIT).
//! ⌘K host picker: virtualized fuzzy palette built for 500+ hosts. Supports live session dots,
//! `⌘↵` to open in a new tab, and lightweight filter tokens (`@active`, `#tag`, `g:group`).

use std::collections::{HashMap, HashSet};

use crate::hover::HoverFade as _;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Context, FocusHandle, FontWeight, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, Pixels, ScrollStrategy, SharedString, Size,
    StatefulInteractiveElement, Styled, UniformListScrollHandle, Window, actions, anchored,
    deferred, div, point, px, uniform_list,
};
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};
use tern_ssh::HostEntry;

use crate::connections::Connection;
use crate::empty_state;
use crate::indicator::Dot;
use crate::shell::Shell;
use crate::shell::connections_ui::button;
use crate::sidebar;
use crate::theme::Theme;

actions!(tern, [ToggleHostPicker]);

const ROW_HEIGHT: f32 = 36.0;

pub struct Picker {
    query: String,
    active: usize,
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
}

impl Picker {
    pub fn new(cx: &mut App) -> Self {
        Self {
            query: String::new(),
            active: 0,
            focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
        }
    }

    pub fn focus(&self) -> &FocusHandle {
        &self.focus
    }

    pub fn query(&self) -> &str {
        &self.query
    }
}

/// Faceted tokens parsed from a search query (`@active`, `#tag`, `g:group`) plus free fuzzy text.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ParsedQuery {
    pub active_only: bool,
    pub tags: Vec<String>,
    pub group: Option<String>,
    pub text: String,
}

impl ParsedQuery {
    pub fn has_filters(&self) -> bool {
        self.active_only || !self.tags.is_empty() || self.group.is_some()
    }

    /// True when `conn` satisfies every active filter token (`@active`, `#tag`, `g:group`).
    pub fn matches(&self, conn: &Connection, is_active: bool) -> bool {
        if self.active_only && !is_active {
            return false;
        }
        if let Some(wanted) = &self.group {
            let group_ok = conn
                .group
                .as_deref()
                .is_some_and(|g| g.to_ascii_lowercase().contains(wanted));
            if !group_ok {
                return false;
            }
        }
        for wanted_tag in &self.tags {
            let tag_ok = conn
                .tags
                .iter()
                .any(|t| t.to_ascii_lowercase().contains(wanted_tag));
            if !tag_ok {
                return false;
            }
        }
        true
    }
}

/// Splits `@active`/`@live`, `#tag`, and `g:group` tokens out of a search string.
pub fn parse_query(raw: &str) -> ParsedQuery {
    let mut parsed = ParsedQuery::default();
    let mut free: Vec<&str> = Vec::new();
    for token in raw.split_whitespace() {
        let lower = token.to_ascii_lowercase();
        if matches!(lower.as_str(), "@active" | "@live" | "@open") {
            parsed.active_only = true;
        } else if let Some(tag) = lower.strip_prefix('#').filter(|t| !t.is_empty()) {
            parsed.tags.push(tag.to_owned());
        } else if let Some(group) = lower
            .strip_prefix("g:")
            .or_else(|| lower.strip_prefix("group:"))
            .filter(|g| !g.is_empty())
        {
            parsed.group = Some(group.to_owned());
        } else {
            free.push(token);
        }
    }
    parsed.text = free.join(" ");
    parsed
}

/// What a keystroke does to an open picker.
#[derive(Debug, PartialEq, Eq)]
pub enum Key {
    Move(isize),
    Pick,
    PickNewTab,
    Close,
    Erase,
    Type(String),
    Ignore,
}

/// Arrows and readline's ⌃N/⌃P move; ⌘↵ (Ctrl+Enter off macOS) opens in a new tab; any other
/// keystroke producing text without ⌘ or ⌃ is typed into the query.
pub fn classify(event: &KeyDownEvent) -> Key {
    let ks = &event.keystroke;
    let mods = &ks.modifiers;
    match ks.key.as_str() {
        "up" => Key::Move(-1),
        "down" => Key::Move(1),
        "p" if mods.control => Key::Move(-1),
        "n" if mods.control => Key::Move(1),
        "enter" if mods.platform || mods.control => Key::PickNewTab,
        "enter" => Key::Pick,
        "escape" => Key::Close,
        "backspace" => Key::Erase,
        _ if mods.platform || mods.control => Key::Ignore,
        _ => match &ks.key_char {
            Some(text) if !text.chars().any(char::is_control) => Key::Type(text.clone()),
            _ => Key::Ignore,
        },
    }
}

/// Indices into `hosts` that match `query`, best first. An empty query keeps config order.
/// Each host is matched as "alias user@hostname", so either the name or the address finds it.
#[cfg(test)]
pub fn rank(query: &str, hosts: &[HostEntry]) -> Vec<usize> {
    let labels: Vec<String> = hosts
        .iter()
        .map(|host| format!("{} {}", host.alias, sidebar::address(host)))
        .collect();
    rank_labels(query, &labels)
}

/// What the picker lists: the ranked matches for a query; with none typed, the recent hosts
/// (newest first) and then everyone else in list order. `labels[i]` and `aliases[i]` describe
/// host `i`.
#[cfg(test)]
pub fn order(query: &str, labels: &[String], aliases: &[&str], recent: &[&str]) -> Vec<usize> {
    if !query.trim().is_empty() {
        return rank_named(query, aliases, labels);
    }
    let mut out: Vec<usize> = recent
        .iter()
        .filter_map(|r| aliases.iter().position(|a| a == r))
        .collect();
    let rest: Vec<usize> = (0..labels.len()).filter(|i| !out.contains(i)).collect();
    out.extend(rest);
    out
}

/// Applies `@active` / `#tag` / `g:group` tokens before fuzzy ranking or recent ordering.
/// On an empty query, active hosts float right behind recents so open sessions are always one
/// tap away even in a 500-host fleet.
pub fn order_filtered(
    raw_query: &str,
    connections: &[Connection],
    labels: &[String],
    aliases: &[&str],
    recent: &[&str],
    active_aliases: &HashSet<&str>,
) -> Vec<usize> {
    let parsed = parse_query(raw_query);
    let allowed: Vec<usize> = connections
        .iter()
        .enumerate()
        .filter_map(|(ix, conn)| {
            let is_active = active_aliases.contains(conn.name.as_str());
            parsed.matches(conn, is_active).then_some(ix)
        })
        .collect();
    if !parsed.text.is_empty() {
        let sub_aliases: Vec<&str> = allowed.iter().map(|&ix| aliases[ix]).collect();
        let sub_labels: Vec<&str> = allowed.iter().map(|&ix| labels[ix].as_str()).collect();
        return rank_named(&parsed.text, &sub_aliases, &sub_labels)
            .into_iter()
            .map(|pos| allowed[pos])
            .collect();
    }
    let allowed_set: HashSet<usize> = allowed.iter().copied().collect();
    let mut out: Vec<usize> = Vec::with_capacity(allowed.len());
    // Active sessions first when `@active` or empty query so jumping back to a live server is instant.
    for &ix in &allowed {
        if active_aliases.contains(aliases[ix]) {
            out.push(ix);
        }
    }
    for &r in recent {
        if let Some(ix) = aliases.iter().position(|&a| a == r)
            && allowed_set.contains(&ix)
            && !out.contains(&ix)
        {
            out.push(ix);
        }
    }
    for ix in allowed {
        if !out.contains(&ix) {
            out.push(ix);
        }
    }
    out
}

/// Hosts whose name matches come first (best first), then the ones that only match through
/// their address, group or tags, so a tag never outranks a host named for the query.
pub fn rank_named<N: AsRef<str>, L: AsRef<str>>(
    query: &str,
    names: &[N],
    labels: &[L],
) -> Vec<usize> {
    let mut out = rank_labels(query, names);
    let by_name = out.clone();
    out.extend(
        rank_labels(query, labels)
            .into_iter()
            .filter(|ix| !by_name.contains(ix)),
    );
    out
}

/// Fuzzy-ranks any labels: indices of the matches, best first, input order on an empty
/// query or a tie.
pub fn rank_labels<S: AsRef<str>>(query: &str, labels: &[S]) -> Vec<usize> {
    if query.trim().is_empty() {
        return (0..labels.len()).collect();
    }
    let mut matcher = Matcher::new(Config::DEFAULT);
    let pattern = Pattern::parse(query, CaseMatching::Smart, Normalization::Smart);
    let mut buf = Vec::new();
    let mut scored: Vec<(u32, usize)> = labels
        .iter()
        .enumerate()
        .filter_map(|(ix, label)| {
            pattern
                .score(Utf32Str::new(label.as_ref(), &mut buf), &mut matcher)
                .map(|score| (score, ix))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.into_iter().map(|(_, ix)| ix).collect()
}

/// Character positions in `text` that match `query` under `nucleo_matcher`, sorted ascending.
pub(crate) fn match_indices(query: &str, text: &str) -> Vec<usize> {
    if query.trim().is_empty() {
        return Vec::new();
    }
    let mut matcher = Matcher::new(Config::DEFAULT);
    let pattern = Pattern::parse(query, CaseMatching::Smart, Normalization::Smart);
    let mut buf = Vec::new();
    let mut raw = Vec::new();
    if pattern
        .indices(Utf32Str::new(text, &mut buf), &mut matcher, &mut raw)
        .is_none()
    {
        return Vec::new();
    }
    raw.sort_unstable();
    raw.dedup();
    raw.into_iter().map(|i| i as usize).collect()
}

/// Renders `text` with characters matching `query` lifted to crisp primary `hit` ink against
/// quiet `base` ink—monochrome hierarchy without neon letter highlights.
pub(crate) fn highlighted_text(
    text: &str,
    query: &str,
    base: gpui::Hsla,
    hit: gpui::Hsla,
) -> gpui::Div {
    let hits = match_indices(query, text);
    let mut row = div()
        .flex()
        .items_center()
        .overflow_hidden()
        .whitespace_nowrap();
    if hits.is_empty() {
        return row
            .text_color(hit)
            .child(SharedString::from(text.to_owned()));
    }
    let mut run = String::new();
    let mut run_hit = false;
    let mut started = false;
    for (ix, ch) in text.chars().enumerate() {
        let is_hit = hits.binary_search(&ix).is_ok();
        if started && is_hit != run_hit {
            let chunk = std::mem::take(&mut run);
            row = row.child(
                div()
                    .when(run_hit, |el| {
                        el.text_color(hit).font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(!run_hit, |el| el.text_color(base))
                    .child(SharedString::from(chunk)),
            );
        }
        run.push(ch);
        run_hit = is_hit;
        started = true;
    }
    if !run.is_empty() {
        row = row.child(
            div()
                .when(run_hit, |el| {
                    el.text_color(hit).font_weight(FontWeight::SEMIBOLD)
                })
                .when(!run_hit, |el| el.text_color(base))
                .child(SharedString::from(run)),
        );
    }
    row
}

impl Shell {
    pub fn on_picker_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = classify(event);
        if key == Key::Ignore {
            return;
        }
        cx.stop_propagation();
        let matches = self.picker_matches(cx);
        let query = self.picker_query();
        let Some(picker) = self.picker_mut() else {
            return;
        };
        match key {
            Key::Move(delta) => {
                if !matches.is_empty() {
                    picker.active = crate::tabs::step(picker.active, matches.len(), delta);
                    picker
                        .scroll
                        .scroll_to_item(picker.active, ScrollStrategy::Nearest);
                }
            }
            Key::Type(text) => {
                picker.query.push_str(&text);
                picker.active = 0;
                picker.scroll.scroll_to_item(0, ScrollStrategy::Top);
            }
            Key::Erase => {
                picker.query.pop();
                picker.active = 0;
                picker.scroll.scroll_to_item(0, ScrollStrategy::Top);
            }
            Key::Pick | Key::PickNewTab => {
                let new_tab = key == Key::PickNewTab;
                let chosen = matches
                    .get(picker.active)
                    .map(|&ix| self.hosts()[ix].clone());
                let parsed = parse_query(&query);
                let trimmed = query.trim();
                let looks_like_filter = parsed.has_filters()
                    || trimmed.starts_with('@')
                    || trimmed.starts_with('#')
                    || trimmed.starts_with("g:")
                    || trimmed.starts_with("group:");
                self.close_picker(window, cx);
                match chosen {
                    Some(host) if new_tab => self.open_new_tab(&host, window, cx),
                    Some(host) => self.connect_host(host, window, cx),
                    // Nothing listed matches: treat plain text as a target (`user@host:port` or
                    // `~/.ssh/config` alias), never a filter token like `#tag` or `@active`.
                    None if !trimmed.is_empty() && !looks_like_filter => {
                        self.connect_target(trimmed, window, cx)
                    }
                    None => {}
                }
                return;
            }
            Key::Close => return self.close_picker(window, cx),
            Key::Ignore => {}
        }
        cx.notify();
    }
}

/// Results list height: zeron's `palette_results_height`.
pub(crate) fn results_height(viewport: Size<Pixels>) -> f32 {
    (f32::from(viewport.height) - 204.0).clamp(160.0, 440.0)
}

#[allow(clippy::too_many_arguments)]
pub fn render(
    picker: &Picker,
    hosts: &[HostEntry],
    connections: &[Connection],
    matches: &[usize],
    recent: &[String],
    live: &HashMap<String, (Dot, usize)>,
    viewport: Size<Pixels>,
    t: &Theme,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let active = picker.active.min(matches.len().saturating_sub(1));
    let parsed = parse_query(&picker.query);
    let highlight_query = parsed.text.clone();
    let matches_owned = matches.to_vec();
    let recent_owned = recent.to_vec();
    let live_owned = live.clone();
    let query_empty = picker.query.is_empty();
    let theme = *t;
    let total_hosts = hosts.len();
    let matched_count = matches.len();
    let max_h = results_height(viewport);

    let results: AnyElement = if matches.is_empty() {
        let empty_body = if empty_state::picker_is_empty(&picker.query, total_hosts, 0) {
            div().py(px(24.)).child(
                empty_state::view(t, empty_state::HOSTS, "No hosts yet.")
                    .gap(px(12.))
                    .child(
                        button("picker-empty-new", "New connection", true, t).on_click(
                            cx.listener(|s, _, w, cx| {
                                s.close_picker(w, cx);
                                s.open_form(None, None, w, cx);
                            }),
                        ),
                    ),
            )
        } else {
            let trimmed = picker.query.trim();
            let looks_like_filter = parsed.has_filters()
                || trimmed.starts_with('@')
                || trimmed.starts_with('#')
                || trimmed.starts_with("g:")
                || trimmed.starts_with("group:");
            let msg = if looks_like_filter {
                "No hosts match those filters.".to_owned()
            } else {
                format!("No hosts match. Enter connects to \"{trimmed}\".")
            };
            div()
                .py(px(24.))
                .flex()
                .justify_center()
                .text_sm()
                .text_color(t.muted)
                .child(SharedString::from(msg))
        };
        div().p(px(5.)).child(empty_body).into_any_element()
    } else {
        let list_h = (matched_count as f32 * ROW_HEIGHT + 10.0).min(max_h);
        let list = uniform_list(
            "picker-results",
            matched_count,
            cx.processor(move |shell, range: std::ops::Range<usize>, _, cx| {
                range
                    .map(|row| {
                        let ix = matches_owned[row];
                        let host = &shell.hosts()[ix];
                        let target = host.clone();
                        let group = shell.connection_group(ix);
                        let live_info = live_owned.get(&host.alias).copied();
                        let is_recent = query_empty && recent_owned.contains(&host.alias);
                        div()
                            .id(("pick", row))
                            .w_full()
                            .px(px(10.))
                            .h(px(ROW_HEIGHT))
                            .rounded(px(crate::ds::RADIUS_ROW))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .cursor_pointer()
                            .hover_fade(
                                format!("pick-{row}"),
                                gpui::transparent_black(),
                                theme.row_active,
                            )
                            .when(row == active, |el| el.bg(theme.row_active))
                            .on_click(cx.listener(move |shell, _, window, cx| {
                                shell.close_picker(window, cx);
                                shell.connect_host(target.clone(), window, cx);
                            }))
                            .child(sidebar::status_dot(live_info.map(|(dot, _)| dot), &theme))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        highlighted_text(
                                            &host.alias,
                                            &highlight_query,
                                            theme.muted,
                                            theme.text,
                                        )
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::MEDIUM),
                                    )
                                    .when_some(group, |el, g| {
                                        el.child(
                                            div()
                                                .flex_none()
                                                .text_size(px(11.))
                                                .text_color(theme.faint)
                                                .child(SharedString::from(g)),
                                        )
                                    }),
                            )
                            .when_some(live_info.filter(|(_, n)| *n > 1), |el, (_, n)| {
                                el.child(
                                    div()
                                        .flex_none()
                                        .font_family(crate::theme::MONO_FONT)
                                        .text_size(px(10.5))
                                        .text_color(theme.muted)
                                        .child(SharedString::from(format!("{n} tabs"))),
                                )
                            })
                            .child(
                                div()
                                    .flex_none()
                                    .font_family(crate::theme::MONO_FONT)
                                    .text_size(px(11.))
                                    .text_color(theme.faint)
                                    .child(sidebar::address(host)),
                            )
                            .when(is_recent && live_info.is_none(), |el| {
                                el.child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(theme.faint)
                                        .child("Recent"),
                                )
                            })
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&picker.scroll)
        .w_full()
        .h(px(list_h))
        .p(px(5.));
        list.into_any_element()
    };

    let query: SharedString = if picker.query.is_empty() {
        "Jump to host, #tag, g:group, or @active…".into()
    } else {
        picker.query.clone().into()
    };
    let count_label = if matched_count == total_hosts {
        match total_hosts {
            1 => "1 host".to_owned(),
            n => format!("{n} hosts"),
        }
    } else {
        format!("{matched_count} / {total_hosts}")
    };
    let new_tab_key = if cfg!(target_os = "macos") {
        "⌘↵"
    } else {
        "⌃↵"
    };
    let active_tokens = parsed.has_filters();
    let _ = connections;
    let card = crate::ds::sheet_card(
        t,
        "host-picker",
        560.0_f32.min(f32::from(viewport.width) - 32.0),
    )
    .track_focus(&picker.focus)
    .on_key_down(cx.listener(Shell::on_picker_key))
    .on_mouse_down_out(cx.listener(|shell, _, window, cx| shell.close_picker(window, cx)))
    .child(
        div()
            .h(px(46.))
            .px(px(14.))
            .flex()
            .items_center()
            .gap(px(10.))
            .border_b_1()
            .border_color(t.hairline)
            .child(
                crate::icons::icon(crate::icons::SEARCH)
                    .size(px(14.))
                    .text_color(t.faint),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(13.5))
                    .when(picker.query.is_empty(), |el| el.text_color(t.faint))
                    .child(query),
            )
            .when(active_tokens, |el| {
                el.child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .when(parsed.active_only, |el| el.child(filter_chip("@active", t)))
                        .when_some(parsed.group.clone(), |el, g| {
                            el.child(filter_chip(format!("g:{g}"), t))
                        })
                        .children(
                            parsed
                                .tags
                                .iter()
                                .map(|tag| filter_chip(format!("#{tag}"), t)),
                        ),
                )
            }),
    )
    .child(results)
    .child(
        div()
            .px(px(14.))
            .h(px(34.))
            .border_t_1()
            .border_color(t.hairline)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(hint("↵", "Connect", t))
                    .child(hint(new_tab_key, "New tab", t))
                    .child(hint("Esc", "Close", t)),
            )
            .child(
                div()
                    .font_family(crate::theme::MONO_FONT)
                    .text_size(px(10.))
                    .text_color(t.faint)
                    .child(count_label),
            ),
    );
    deferred(
        anchored().position(point(px(0.), px(0.))).child(
            div()
                .occlude()
                .w(viewport.width)
                .h(viewport.height)
                .bg(t.scrim(0.42))
                .pt(px(80.))
                .flex()
                .flex_col()
                .items_center()
                .child(card),
        ),
    )
    .priority(2)
    .into_any_element()
}

fn filter_chip(label: impl Into<SharedString>, t: &Theme) -> gpui::Div {
    div()
        .px(px(8.))
        .py(px(2.))
        .rounded_full()
        .border_1()
        .border_color(t.hairline)
        .bg(t.chip())
        .font_family(crate::theme::MONO_FONT)
        .text_size(px(10.))
        .text_color(t.muted)
        .child(label.into())
}

pub(crate) fn kbd(keys: SharedString, t: &Theme) -> impl IntoElement + use<> {
    div()
        .px(px(5.))
        .py(px(1.))
        .rounded(px(4.))
        .border_1()
        .border_color(t.hairline)
        .bg(t.row_hover)
        .font_family(crate::theme::MONO_FONT)
        .text_size(px(10.))
        .text_color(t.muted)
        .child(keys)
}

pub(crate) fn hint(keys: &'static str, label: &'static str, t: &Theme) -> impl IntoElement + use<> {
    div()
        .flex()
        .items_center()
        .gap(px(5.))
        .child(kbd(keys.into(), t))
        .child(div().text_size(px(10.)).text_color(t.muted).child(label))
}

#[cfg(test)]
#[path = "picker_tests.rs"]
mod tests;
