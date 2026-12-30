//! Docked contextual Host Inspector & Directory Row Renderers (Linear iPad × `sar`).
//! Tactile capsule `Chip` property flows (`Parts.swift`), `PillTabs` group chips, route chains,
//! port-forward code pills, and live session quick-jump.

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, SharedString, StatefulInteractiveElement, Styled,
    Transformation, div, percentage, px,
};

use super::*;
use crate::connections::DEFAULT_KEEP_ALIVE;
use crate::hover::HoverFade as _;
use crate::icons::{self, icon};
use crate::picker;
use crate::theme::{CONTROL_RADIUS, MONO_FONT};

const INSPECTOR_WIDTH: f32 = 304.0;
const ROW_HEIGHT: f32 = 42.0;

impl Shell {
    pub(super) fn render_host_inspector(
        &self,
        ix: usize,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let conn = self.connections.get(ix)?;
        let host = self.hosts.get(ix)?;
        let t = self.theme;

        let live_tabs: Vec<(usize, String, Dot)> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(_, tab)| tab.alias == host.alias)
            .enumerate()
            .map(|(slot, (tab_ix, tab))| {
                let s = tab.session().read(cx);
                let dot = Dot::of(&s.status, s.is_asking());
                let label = tab
                    .title
                    .clone()
                    .unwrap_or_else(|| format!("Terminal {}", slot + 1));
                (tab_ix, label, dot)
            })
            .collect();
        let top_dot = live_tabs.first().map(|(_, _, d)| *d);

        let ssh_cmd = match host.port {
            22 => format!("ssh {}@{}", conn.user, conn.host),
            port => format!("ssh -p {port} {}@{}", conn.user, conn.host),
        };
        let connect_alias = host.alias.clone();
        let new_tab_host = host.clone();

        let auth_label = if let Some(vk) = &conn.vault_key {
            format!("Vault · {vk}")
        } else if let Some(key) = &conn.identity_file {
            key.clone()
        } else if conn.password_command.is_some() {
            "Password cmd".to_owned()
        } else {
            "SSH agent".to_owned()
        };

        let keep_alive = match conn.keep_alive {
            Some(0) => "Keep-alive off".to_owned(),
            Some(secs) => format!("{secs}s keep-alive"),
            None => format!("{DEFAULT_KEEP_ALIVE}s keep-alive"),
        };

        let jump_chain: Vec<String> = conn
            .proxy_jump
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();

        // Linear iPad `Flow` of tactile property chips (`5-projects.png` & `sar/Parts.swift`).
        let mut props_flow = div().flex().flex_wrap().gap(px(6.));
        if let Some(dot) = top_dot {
            let status_text = if dot == Dot::Idle {
                "Idle"
            } else {
                dot.label()
            };
            props_flow = props_flow.child(prop_chip_dot(status_text, Some(dot), &t));
        }
        if let Some(group) = &conn.group {
            props_flow = props_flow.child(prop_chip_icon(icons::FOLDER, group.clone(), &t));
        }
        props_flow = props_flow.child(prop_chip_icon(icons::KEY, auth_label, &t));
        if conn.forward_agent {
            props_flow = props_flow.child(prop_chip_icon(
                icons::GLOBE,
                "Agent forwarding".to_owned(),
                &t,
            ));
        }
        props_flow = props_flow.child(prop_chip_icon(icons::RESTART, keep_alive, &t));

        Some(
            div()
                .id("host-inspector")
                .w(px(INSPECTOR_WIDTH))
                .flex_none()
                .h_full()
                .border_l_1()
                .border_color(t.hairline)
                .bg(t.shell)
                .flex()
                .flex_col()
                .overflow_y_scroll()
                .child(
                    div()
                        .px(px(18.))
                        .pt(px(16.))
                        .pb(px(12.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap(px(7.))
                                .when_some(top_dot, |el, dot| {
                                    el.child(sidebar::status_dot(Some(dot), &t))
                                })
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(px(16.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(t.text)
                                        .child(SharedString::from(conn.name.clone())),
                                ),
                        )
                        .child(
                            div()
                                .id("inspector-close")
                                .size(px(26.))
                                .rounded_full()
                                .border_1()
                                .border_color(t.glass_rim())
                                .bg(t.popup)
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .hover_fade("insp-close", t.popup, t.row_active)
                                .on_click(cx.listener(|s, _, _, cx| s.close_overview_inspector(cx)))
                                .child(icon(icons::CLOSE).size(px(12.)).text_color(t.muted)),
                        ),
                )
                .child(
                    div().px(px(18.)).pb(px(12.)).child(
                        div()
                            .id("inspector-copy-ssh")
                            .px(px(11.))
                            .py(px(7.))
                            .rounded(px(9.))
                            .border_1()
                            .border_color(t.hairline)
                            .bg(t.chip())
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .cursor_pointer()
                            .hover_fade("inspector-copy", t.chip(), t.row_active)
                            .on_click(cx.listener(move |s, _, _, cx| s.copy_ssh_command(ix, cx)))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_family(MONO_FONT)
                                    .text_size(px(11.))
                                    .text_color(t.text.opacity(0.85))
                                    .child(SharedString::from(ssh_cmd)),
                            )
                            .child(icon(icons::COPY).size(px(12.)).text_color(t.muted)),
                    ),
                )
                .child(
                    div()
                        .px(px(18.))
                        .pb(px(16.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .id("inspector-connect")
                                .flex_1()
                                .h(px(30.))
                                .px(px(14.))
                                .rounded_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.terminal_background)
                                .hover_fade("insp-connect", t.text, t.text.opacity(0.86))
                                .on_click(cx.listener(move |s, _, w, cx| {
                                    s.select_connection(&connect_alias, w, cx);
                                }))
                                .child("Connect"),
                        )
                        .child(
                            div()
                                .id("inspector-new-tab")
                                .h(px(30.))
                                .px(px(12.))
                                .rounded_full()
                                .border_1()
                                .border_color(t.glass_rim())
                                .bg(t.popup)
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.text)
                                .hover_fade("insp-newtab", t.popup, t.row_active)
                                .on_click(cx.listener(move |s, _, w, cx| {
                                    s.open_new_tab(&new_tab_host, w, cx);
                                }))
                                .child("New tab"),
                        )
                        .child(
                            div()
                                .id("inspector-edit")
                                .size(px(30.))
                                .rounded_full()
                                .border_1()
                                .border_color(t.glass_rim())
                                .bg(t.popup)
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .hover_fade("insp-edit", t.popup, t.row_active)
                                .on_click(cx.listener(move |s, _, w, cx| {
                                    let draft = s.connection(ix);
                                    s.open_form(Some(ix), draft, w, cx);
                                }))
                                .child(icon(icons::PEN).size(px(13.)).text_color(t.muted)),
                        ),
                )
                .when(!live_tabs.is_empty(), |el| {
                    el.child(
                        div()
                            .px(px(18.))
                            .py(px(12.))
                            .border_t_1()
                            .border_color(t.hairline)
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(section_label("Open sessions", &t))
                            .children(live_tabs.into_iter().map(|(tab_ix, label, dot)| {
                                div()
                                    .id(("inspector-tab", tab_ix))
                                    .h(px(30.))
                                    .px(px(10.))
                                    .rounded_full()
                                    .bg(t.chip())
                                    .flex()
                                    .items_center()
                                    .gap(px(7.))
                                    .cursor_pointer()
                                    .hover_fade(
                                        format!("inspector-tab-{tab_ix}"),
                                        t.chip(),
                                        t.row_active,
                                    )
                                    .on_click(cx.listener(move |s, _, w, cx| {
                                        s.show_tab(tab_ix, w, cx);
                                    }))
                                    .child(sidebar::status_dot(Some(dot), &t))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_size(px(12.))
                                            .text_color(t.text)
                                            .child(SharedString::from(label)),
                                    )
                                    .child(
                                        icon(icons::CHEVRON_RIGHT)
                                            .size(px(12.))
                                            .text_color(t.faint),
                                    )
                            })),
                    )
                })
                .child(
                    div()
                        .px(px(18.))
                        .py(px(12.))
                        .border_t_1()
                        .border_color(t.hairline)
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(section_label("Properties", &t))
                        .child(props_flow),
                )
                .when(!conn.tags.is_empty(), |el| {
                    el.child(
                        div()
                            .px(px(18.))
                            .py(px(12.))
                            .border_t_1()
                            .border_color(t.hairline)
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(section_label("Tags", &t))
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(6.))
                                    .children(conn.tags.iter().map(|tag| tag_chip(tag, &t))),
                            ),
                    )
                })
                .when(!jump_chain.is_empty(), |el| {
                    let route = format!("{} → {}", jump_chain.join(" → "), conn.name);
                    el.child(
                        div()
                            .px(px(18.))
                            .py(px(12.))
                            .border_t_1()
                            .border_color(t.hairline)
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(section_label("Route", &t))
                            .child(
                                div()
                                    .px(px(10.))
                                    .py(px(6.))
                                    .rounded_full()
                                    .border_1()
                                    .border_color(t.hairline)
                                    .bg(t.chip())
                                    .font_family(MONO_FONT)
                                    .text_size(px(11.))
                                    .text_color(t.text.opacity(0.9))
                                    .child(SharedString::from(route)),
                            ),
                    )
                })
                .when(!conn.forwards.is_empty(), |el| {
                    el.child(
                        div()
                            .px(px(18.))
                            .py(px(12.))
                            .border_t_1()
                            .border_color(t.hairline)
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(section_label("Port forwards", &t))
                            .children(conn.forwards.iter().map(|spec| {
                                div()
                                    .px(px(10.))
                                    .py(px(5.))
                                    .rounded(px(7.))
                                    .border_1()
                                    .border_color(t.hairline)
                                    .bg(t.chip())
                                    .font_family(MONO_FONT)
                                    .text_size(px(11.))
                                    .text_color(t.text.opacity(0.88))
                                    .child(SharedString::from(spec.clone()))
                            })),
                    )
                })
                .into_any_element(),
        )
    }
}

fn section_label(label: &'static str, t: &Theme) -> gpui::Div {
    div()
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(t.faint)
        .child(label)
}

fn prop_chip_dot(label: &str, dot: Option<Dot>, t: &Theme) -> gpui::Div {
    crate::ds::chip(t)
        .h(px(26.))
        .child(sidebar::status_dot(dot, t))
        .child(
            div()
                .text_size(px(11.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.text.opacity(0.9))
                .child(SharedString::from(label.to_owned())),
        )
}

fn prop_chip_icon(glyph: &'static str, label: String, t: &Theme) -> gpui::Div {
    crate::ds::chip(t)
        .h(px(26.))
        .child(icon(glyph).size(px(12.)).text_color(t.muted))
        .child(
            div()
                .text_size(px(11.5))
                .text_color(t.text.opacity(0.88))
                .child(SharedString::from(label)),
        )
}

fn tag_chip(tag: &str, t: &Theme) -> gpui::Div {
    crate::ds::chip(t)
        .gap(px(6.))
        .child(div().size(px(5.)).rounded_full().bg(t.muted))
        .child(
            div()
                .text_size(px(11.5))
                .text_color(t.text.opacity(0.86))
                .child(SharedString::from(tag.to_owned())),
        )
}

pub(super) fn render_empty_directory(t: &Theme, cx: &mut Context<Shell>) -> AnyElement {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .child(
            crate::empty_state::view(
                t,
                crate::empty_state::HOSTS,
                "No connections yet. Add a host or import ~/.ssh/config.",
            )
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        crate::settings_widgets::action_button(
                            t,
                            "ov-empty-new",
                            "New connection",
                            true,
                        )
                        .on_click(cx.listener(|s, _, w, cx| s.open_form(None, None, w, cx))),
                    )
                    .child(
                        crate::settings_widgets::action_button(
                            t,
                            "ov-empty-import",
                            "Import from ~/.ssh/config…",
                            false,
                        )
                        .on_click(cx.listener(|s, _, w, cx| s.open_import(w, cx))),
                    ),
            ),
        )
        .into_any_element()
}

pub(super) fn render_no_matches(t: &Theme, cx: &mut Context<Shell>) -> AnyElement {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .child(
            div()
                .text_size(px(13.))
                .text_color(t.muted)
                .child("No hosts match the current filter."),
        )
        .child(
            crate::settings_widgets::action_button(
                t,
                "overview-reset-filter",
                "Clear filters",
                false,
            )
            .on_click(cx.listener(|s, _, _, cx| {
                s.clear_overview_search(cx);
                s.set_overview_scope(super::hostlist::OverviewScope::All, cx);
                s.set_overview_group(None, cx);
            })),
        )
        .into_any_element()
}

/// Linear iPad `PillTabs` item (`sar/Parts.swift`): quiet capsule when active, muted label when
/// inactive. Borderless in standard mode; outlined in High Contrast mode.
#[allow(clippy::too_many_arguments)]
pub(super) fn group_tab(
    id: impl Into<gpui::ElementId>,
    label: SharedString,
    count: usize,
    selected: bool,
    target: Option<String>,
    t: &Theme,
    cx: &mut Context<Shell>,
) -> gpui::Stateful<gpui::Div> {
    let id = id.into();
    let fade_key = format!("ov-gtab-{id}");
    div()
        .id(id)
        .flex_none()
        .h(px(27.))
        .px(px(11.))
        .rounded_full()
        .when(selected && t.high_contrast, |el| {
            el.border_1().border_color(t.glass_rim())
        })
        .when(selected, |el| el.bg(t.row_active))
        .flex()
        .items_center()
        .gap(px(6.))
        .cursor_pointer()
        .when(!selected, |el| {
            el.hover_fade(fade_key, gpui::transparent_black(), t.row_hover)
        })
        .on_click(cx.listener(move |s, _, _, cx| s.set_overview_group(target.clone(), cx)))
        .child(
            div()
                .text_size(px(12.))
                .font_weight(if selected {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if selected { t.text } else { t.muted })
                .child(label),
        )
        .child(
            div()
                .text_size(px(11.))
                .text_color(t.faint)
                .child(SharedString::from(count.to_string())),
        )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_group_row(
    slot: usize,
    name: &str,
    count: usize,
    collapsed: bool,
    live_count: usize,
    live_dot: Option<Dot>,
    t: &Theme,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let toggled = name.to_owned();
    div()
        .id(("ov-group-hdr", slot))
        .w_full()
        .h(px(ROW_HEIGHT))
        .px(px(10.))
        .rounded(px(CONTROL_RADIUS))
        .flex()
        .items_center()
        .gap(px(7.))
        .cursor_pointer()
        .hover_fade(
            format!("ov-group-{slot}"),
            gpui::transparent_black(),
            t.row_hover,
        )
        .on_click(cx.listener(move |s, _, _, cx| s.toggle_overview_group(&toggled, cx)))
        .child(
            icon(icons::CHEVRON_RIGHT)
                .size(px(12.))
                .text_color(t.faint)
                .with_transformation(Transformation::rotate(percentage(if collapsed {
                    0.0
                } else {
                    0.25
                }))),
        )
        .child(
            div()
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.muted)
                .child(SharedString::from(name.to_owned())),
        )
        .child(
            div()
                .text_size(px(11.))
                .text_color(t.faint)
                .child(SharedString::from(count.to_string())),
        )
        .when(live_count > 0, |el| {
            el.child(
                div()
                    .pl(px(4.))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(sidebar::status_dot(live_dot.or(Some(Dot::Connected)), t))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(t.faint)
                            .child(SharedString::from(format!("{live_count} live"))),
                    ),
            )
        })
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_host_row(
    shell: &Shell,
    slot: usize,
    ix: usize,
    grouped: bool,
    show_group_badge: bool,
    selected: bool,
    live: Option<(Dot, usize)>,
    highlight_query: &str,
    t: &Theme,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let host = &shell.hosts[ix];
    let conn = &shell.connections[ix];
    let alias = host.alias.clone();
    let double_alias = host.alias.clone();
    let connect_alias = host.alias.clone();
    let menu_host = host.clone();
    let addr = sidebar::address(host);
    let group_id: SharedString = format!("ov-host-grp-{slot}").into();
    let tags_preview: Option<String> = if conn.tags.is_empty() {
        None
    } else {
        let mut s = conn
            .tags
            .iter()
            .take(2)
            .map(|tag| format!("#{tag}"))
            .collect::<Vec<_>>()
            .join(" ");
        if conn.tags.len() > 2 {
            s.push_str(&format!(" +{}", conn.tags.len() - 2));
        }
        Some(s)
    };
    let show_group_col = show_group_badge && !grouped && conn.group.is_some();

    div()
        .id(("overview-row", slot))
        .group(group_id.clone())
        .relative()
        .w_full()
        .h(px(ROW_HEIGHT))
        .pl(px(if grouped { 24. } else { 10. }))
        .pr(px(10.))
        .rounded(px(9.))
        .flex()
        .items_center()
        .gap(px(10.))
        .cursor_pointer()
        .when(selected, |el| el.bg(t.row_active))
        .when(!selected, |el| {
            el.hover_fade(
                format!("ov-host-{slot}"),
                gpui::transparent_black(),
                t.row_hover,
            )
        })
        .on_click(cx.listener(move |s, ev: &ClickEvent, w, cx| {
            if ev.click_count() >= 2 {
                s.select_connection(&double_alias, w, cx);
            } else {
                s.select_overview_host(ix, cx);
            }
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                s.open_host_menu(&menu_host, ix, e.position, cx);
            }),
        )
        .child(sidebar::status_dot(live.map(|(dot, _)| dot), t))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    picker::highlighted_text(&alias, highlight_query, t.muted, t.text)
                        .text_size(px(13.5))
                        .font_weight(FontWeight::MEDIUM),
                )
                .when_some(tags_preview, |el, tags| {
                    el.child(
                        div()
                            .flex_none()
                            .text_size(px(11.))
                            .text_color(t.faint)
                            .child(SharedString::from(tags)),
                    )
                })
                .when(show_group_col, |el| {
                    el.when_some(conn.group.clone(), |el, g| {
                        el.child(
                            div()
                                .flex_none()
                                .text_size(px(11.))
                                .text_color(t.faint)
                                .child(SharedString::from(g)),
                        )
                    })
                }),
        )
        .when_some(live.filter(|(_, count)| *count > 1), |el, (_, count)| {
            el.child(
                div()
                    .flex_none()
                    .text_size(px(11.))
                    .text_color(t.muted)
                    .child(SharedString::from(format!("{count} tabs"))),
            )
        })
        .child(
            div()
                .flex_none()
                .font_family(MONO_FONT)
                .text_size(px(11.5))
                .text_color(t.muted)
                .child(SharedString::from(addr)),
        )
        .child(
            div()
                .id(("ov-connect", slot))
                .flex_none()
                .h(px(24.))
                .px(px(10.))
                .rounded_full()
                .border_1()
                .border_color(t.glass_rim())
                .flex()
                .items_center()
                .gap(px(4.))
                .text_size(px(11.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.text)
                .invisible()
                .group_hover(group_id, |s| s.visible())
                .hover_fade(format!("ov-connect-{slot}"), t.popup, t.row_active)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |s, _, w, cx| {
                    cx.stop_propagation();
                    s.select_connection(&connect_alias, w, cx);
                }))
                .child("Connect"),
        )
        .into_any_element()
}
