// Adapted from zeron crates/ui/src/files/tree.rs (render_tree_row) (MIT) for the row shape, and
// from crates/ui/src/popover.rs (popover_card) (MIT) for the card.
//! The file browser's window: header, path bar, column titles, rows, footer. The state and the
//! transfers live in `shell_sftp.rs`.

use std::time::SystemTime;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, ClickEvent, Context, ExternalPaths, Focusable, FontWeight, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, SharedString, StatefulInteractiveElement, Styled,
    Window, div, px, uniform_list,
};

use super::State;
use crate::ds;
use crate::empty_state::{self, Listing};
use crate::hover::{Accessible as _, HoverFade as _};
use crate::icons::{self, icon};
use crate::sftp_paths;
use crate::shell::Shell;
use crate::shell::connections_ui::button;
use crate::theme::MONO_FONT;

const WIDTH: f32 = 360.0;
const ROW_HEIGHT: f32 = 27.0;

impl Shell {
    fn on_sftp_key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let typing = self
            .panels
            .sftp
            .as_ref()
            .is_some_and(|p| p.path.focus_handle(cx).is_focused(window));
        match (e.keystroke.key.as_str(), typing) {
            ("escape", _) => self.close_sftp(window, cx),
            ("enter", true) => {
                self.sftp_go_typed(cx);
                if let Some(panel) = self.panels.sftp.as_ref() {
                    window.focus(&panel.focus, cx);
                }
            }
            ("enter", false) => self.sftp_open_selected(cx),
            ("down", false) => self.sftp_step(1, cx),
            ("up", false) => self.sftp_step(-1, cx),
            ("backspace", false) => self.sftp_up(cx),
            ("/", false) => self.focus_sftp_path(window, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    pub(in crate::shell) fn render_sftp_panel(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let panel = self.panels.sftp.as_ref()?;
        let tab = self.tabs.iter().find(|t| t.id == panel.tab)?;
        let t = self.theme;
        let viewport = window.viewport_size();
        let label = tab.title.clone().unwrap_or_else(|| tab.alias.clone());
        let width = WIDTH.min((f32::from(viewport.width) * 0.45).max(260.0));
        let editing_path = panel.path.focus_handle(cx).is_focused(window) || panel.cwd.is_empty();
        let icon_button = |id: &'static str, glyph: &'static str| {
            div()
                .id(id)
                .flex_none()
                .size(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .hover_fade(
                    format!("sftp-btn-{id}"),
                    gpui::transparent_black(),
                    t.row_active,
                )
                .child(icon(glyph).size(px(13.5)).text_color(t.muted))
        };
        let item_count = matches!(panel.state, State::Ready).then_some(panel.entries.len());
        let header = div()
            .flex_none()
            .px(px(12.))
            .h(px(38.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .border_b_1()
            .border_color(t.hairline)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(SharedString::from(format!("Files · {label}"))),
                    )
                    .when_some(item_count, |el, n| {
                        let text = if n == 1 {
                            "1 item".to_owned()
                        } else {
                            format!("{n} items")
                        };
                        el.child(
                            div()
                                .flex_none()
                                .h(px(19.))
                                .px(px(7.))
                                .rounded_full()
                                .border_1()
                                .border_color(t.hairline)
                                .bg(t.chip())
                                .flex()
                                .items_center()
                                .font_family(MONO_FONT)
                                .text_size(px(10.))
                                .text_color(t.muted)
                                .child(SharedString::from(text)),
                        )
                    }),
            )
            .child(
                ds::circle_button(&t, "sftp-close", 24.)
                    .on_click(cx.listener(|s, _, w, cx| s.close_sftp(w, cx)))
                    .child(icon(icons::CLOSE).size(px(11.5)).text_color(t.muted)),
            );
        let path_control = if editing_path {
            div()
                .id("sftp-path")
                .flex_1()
                .min_w_0()
                .h(px(28.))
                .px(px(11.))
                .flex()
                .items_center()
                .rounded_full()
                .border_1()
                .border_color(t.glass_rim())
                .bg(t.chip())
                .overflow_hidden()
                .font_family(MONO_FONT)
                .text_size(px(11.5))
                .on_click(cx.listener(|s, _, w, cx| s.focus_sftp_path(w, cx)))
                .child(panel.path.clone())
        } else {
            let crumbs = sftp_paths::breadcrumbs(&panel.cwd);
            let last = crumbs.len().saturating_sub(1);
            let mut bar = div()
                .id("sftp-breadcrumbs")
                .flex_1()
                .min_w_0()
                .h(px(28.))
                .px(px(8.))
                .rounded_full()
                .border_1()
                .border_color(t.hairline)
                .bg(t.chip())
                .flex()
                .items_center()
                .gap(px(2.))
                .overflow_hidden()
                .cursor_text()
                .on_click(cx.listener(|s, _, w, cx| s.focus_sftp_path(w, cx)));
            for (ix, (name, full)) in crumbs.into_iter().enumerate() {
                if ix > 0 {
                    bar = bar.child(div().text_size(px(10.)).text_color(t.faint).child("›"));
                }
                let is_last = ix == last;
                bar = bar.child(
                    div()
                        .id(("sftp-crumb", ix))
                        .flex_none()
                        .px(px(5.))
                        .py(px(1.))
                        .rounded_full()
                        .cursor_pointer()
                        .font_family(MONO_FONT)
                        .text_size(px(11.))
                        .text_color(if is_last { t.text } else { t.muted })
                        .when(is_last, |el| el.font_weight(FontWeight::MEDIUM))
                        .hover_fade(
                            format!("sftp-crumb-{ix}"),
                            gpui::transparent_black(),
                            t.row_hover,
                        )
                        .on_click(cx.listener(move |s, _, _, cx| {
                            cx.stop_propagation();
                            s.sftp_go(full.clone(), cx);
                        }))
                        .child(SharedString::from(name)),
                );
            }
            bar
        };
        let path_bar = div()
            .flex_none()
            .px(px(8.))
            .py(px(7.))
            .border_b_1()
            .border_color(t.hairline)
            .flex()
            .items_center()
            .gap(px(6.))
            .child(
                ds::glass_pill(&t, 28.)
                    .child(
                        icon_button("sftp-home", icons::HOME)
                            .on_click(cx.listener(|s, _, _, cx| s.sftp_home(cx))),
                    )
                    .child(
                        icon_button("sftp-up", icons::ARROW_UP)
                            .on_click(cx.listener(|s, _, _, cx| s.sftp_up(cx))),
                    ),
            )
            .child(path_control)
            .child(
                ds::circle_button(&t, "sftp-upload", 28.)
                    .on_click(cx.listener(|s, _, _, cx| s.sftp_pick_upload(cx)))
                    .child(icon(icons::UPLOAD).size(px(13.5)).text_color(t.muted)),
            );
        let columns = div()
            .flex_none()
            .h(px(22.))
            .px(px(12.))
            .flex()
            .items_center()
            .gap(px(8.))
            .border_b_1()
            .border_color(t.hairline)
            .text_size(px(10.5))
            .text_color(t.faint)
            .child(div().w(px(15.)))
            .child(div().flex_1().child("Name"))
            .child(div().w(px(54.)).flex().justify_end().child("Size"))
            .child(div().w(px(76.)).flex().justify_end().child("Modified"));
        let now = SystemTime::now();
        let body = match &panel.state {
            State::Opening | State::Loading if panel.entries.is_empty() => {
                note_row(&t, "Loading…").into_any_element()
            }
            State::Failed(why) => div()
                .p(px(12.))
                .text_size(px(12.))
                .text_color(t.danger)
                .child(SharedString::from(why.clone()))
                .into_any_element(),
            _ if empty_state::listing(panel.entries.len(), panel.entries.len())
                == Listing::Empty =>
            {
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        empty_state::view(&t, empty_state::FOLDER, "This folder is empty.")
                            .gap(px(12.))
                            .child(
                                button("sftp-empty-upload", "Upload files", true, &t)
                                    .on_click(cx.listener(|s, _, _, cx| s.sftp_pick_upload(cx))),
                            ),
                    )
                    .into_any_element()
            }
            _ => {
                let count = panel.entries.len();
                let selected_ix = panel.selected;
                let theme = t;
                uniform_list(
                    "sftp-rows",
                    count,
                    cx.processor(move |shell, range: std::ops::Range<usize>, _, cx| {
                        let Some(panel) = shell.panels.sftp.as_ref() else {
                            return Vec::new();
                        };
                        range
                            .filter_map(|ix| {
                                let e = panel.entries.get(ix)?;
                                let selected = selected_ix == Some(ix);
                                let modified = e
                                    .modified
                                    .map(|m| sftp_paths::modified(m, now))
                                    .unwrap_or_default();
                                Some(
                                    div()
                                        .id(("sftp-row", ix))
                                        .w_full()
                                        .h(px(ROW_HEIGHT))
                                        .flex_none()
                                        .px(px(8.))
                                        .rounded(px(8.))
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .cursor_pointer()
                                        .text_size(px(12.))
                                        .when(selected, |el| el.bg(theme.row_active))
                                        .when(!selected, |el| {
                                            el.hover_fade(
                                                format!("sftp-row-{ix}"),
                                                gpui::transparent_black(),
                                                theme.row_hover,
                                            )
                                        })
                                        .on_click(cx.listener(move |s, ev: &ClickEvent, _, cx| {
                                            if ev.click_count() >= 2 {
                                                s.sftp_open_entry(ix, cx);
                                            } else {
                                                s.sftp_select(ix, cx);
                                            }
                                        }))
                                        .hint(e.name.clone(), &theme)
                                        .child(
                                            icon(if e.is_dir {
                                                icons::FOLDER
                                            } else {
                                                icons::DOCUMENT
                                            })
                                            .size(px(14.))
                                            .flex_none()
                                            .text_color(if e.is_dir {
                                                theme.muted
                                            } else {
                                                theme.faint
                                            }),
                                        )
                                        .child(div().flex_1().min_w_0().truncate().child(
                                            SharedString::from(crate::tabs::middle_ellipsis(
                                                &e.name, 28,
                                            )),
                                        ))
                                        .child(
                                            div()
                                                .w(px(54.))
                                                .flex_none()
                                                .flex()
                                                .justify_end()
                                                .font_family(MONO_FONT)
                                                .text_size(px(10.5))
                                                .text_color(theme.muted)
                                                .child(SharedString::from(if e.is_dir {
                                                    "—".to_owned()
                                                } else {
                                                    sftp_paths::human_size(e.size)
                                                })),
                                        )
                                        .child(
                                            div()
                                                .w(px(76.))
                                                .flex_none()
                                                .flex()
                                                .justify_end()
                                                .font_family(MONO_FONT)
                                                .text_size(px(10.5))
                                                .text_color(theme.faint)
                                                .child(SharedString::from(modified)),
                                        ),
                                )
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .track_scroll(&panel.scroll)
                .flex_1()
                .w_full()
                .h_full()
                .min_h_0()
                .p(px(4.))
                .into_any_element()
            }
        };
        let can_download = panel
            .selected
            .and_then(|ix| panel.entries.get(ix))
            .is_some_and(|e| !e.is_dir)
            && !panel.busy;
        let drop_hint = if panel.cwd.is_empty() {
            "Drop files to upload".to_owned()
        } else {
            format!("Drop files → {}/", sftp_paths::leaf_name(&panel.cwd))
        };
        let footer = div()
            .flex_none()
            .px(px(10.))
            .py(px(7.))
            .border_t_1()
            .border_color(t.hairline)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(11.))
                    .text_color(if panel.notice.is_some() {
                        t.danger
                    } else {
                        t.faint
                    })
                    .child(SharedString::from(
                        panel.notice.clone().unwrap_or(drop_hint),
                    )),
            )
            .child(
                button("sftp-download", "Download", false, &t)
                    .when(!can_download, |el| el.opacity(0.4).cursor_default())
                    .when(can_download, |el| {
                        el.on_click(cx.listener(|s, _, _, cx| s.sftp_download_selected(cx)))
                    }),
            );
        Some(
            div()
                .id("sftp-panel")
                .track_focus(&panel.focus)
                .w(px(width))
                .flex_none()
                .h_full()
                .flex()
                .flex_col()
                .border_l_1()
                .border_color(t.hairline)
                .bg(t.shell)
                .overflow_hidden()
                .text_color(t.text)
                .on_key_down(cx.listener(Self::on_sftp_key))
                .drag_over::<ExternalPaths>(move |s, _, _, _| s.border_color(t.accent))
                .on_drop(cx.listener(|s, paths: &ExternalPaths, _, cx| {
                    s.sftp_upload(paths.paths().to_vec(), cx)
                }))
                .child(header)
                .child(path_bar)
                .child(columns)
                .child(div().flex_1().min_h_0().flex().flex_col().child(body))
                .child(footer)
                .into_any_element(),
        )
    }
}

fn note_row(t: &crate::theme::Theme, text: &'static str) -> impl IntoElement + use<> {
    div()
        .px(px(12.))
        .py(px(10.))
        .text_size(px(12.))
        .text_color(t.muted)
        .child(text)
}
