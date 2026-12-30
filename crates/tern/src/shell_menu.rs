// Adapted from zeron crates/ui/src/popover.rs (popover_card, menu_row, menu_separator) (MIT).
//! The right-click menu for host rows and tabs: every action on a host in one place, opened
//! at the pointer. A click outside, Escape or choosing an item closes it.

use crate::hover::HoverFade as _;
use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    Pixels, Point, SharedString, StatefulInteractiveElement, Styled, Window, anchored, deferred,
    div, px,
};
use tern_ssh::{ConnectSpec, HostEntry};

use super::{Shell, ThemeTarget};
use crate::icons::{self, icon};

#[derive(Clone, Copy)]
pub(super) enum FontTarget {
    Interface,
    Terminal,
}

#[path = "font_families.rs"]
mod font_families;
#[path = "shell_font_picker.rs"]
mod font_picker;

type Run = Rc<dyn Fn(&mut Shell, &mut Window, &mut Context<Shell>)>;

enum Item {
    Action {
        icon: &'static str,
        label: SharedString,
        shortcut: Option<SharedString>,
        destructive: bool,
        run: Run,
    },
    Separator,
}

fn action(
    icon: &'static str,
    label: impl Into<SharedString>,
    run: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
) -> Item {
    Item::Action {
        icon,
        label: label.into(),
        shortcut: None,
        destructive: false,
        run: Rc::new(run),
    }
}

fn action_key(
    icon: &'static str,
    label: impl Into<SharedString>,
    shortcut: impl Into<SharedString>,
    run: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
) -> Item {
    let shortcut = shortcut.into();
    Item::Action {
        icon,
        label: label.into(),
        shortcut: (!shortcut.is_empty()).then_some(shortcut),
        destructive: false,
        run: Rc::new(run),
    }
}

fn destructive(
    icon: &'static str,
    label: impl Into<SharedString>,
    run: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
) -> Item {
    Item::Action {
        icon,
        label: label.into(),
        shortcut: None,
        destructive: true,
        run: Rc::new(run),
    }
}

fn destructive_key(
    icon: &'static str,
    label: impl Into<SharedString>,
    shortcut: impl Into<SharedString>,
    run: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
) -> Item {
    let shortcut = shortcut.into();
    Item::Action {
        icon,
        label: label.into(),
        shortcut: (!shortcut.is_empty()).then_some(shortcut),
        destructive: true,
        run: Rc::new(run),
    }
}

pub(super) enum ContextMenu {
    Actions(ActionMenu),
    Fonts(font_picker::FontMenu),
}

pub(super) struct ActionMenu {
    position: Point<Pixels>,
    items: Vec<Item>,
    focus: FocusHandle,
    active: usize,
}

impl ActionMenu {
    fn new(position: Point<Pixels>, items: Vec<Item>, cx: &mut Context<Shell>) -> Self {
        let active = items
            .iter()
            .position(|item| matches!(item, Item::Action { .. }))
            .unwrap_or(0);
        Self {
            position,
            items,
            focus: cx.focus_handle(),
            active,
        }
    }

    fn step(&mut self, delta: isize) {
        let action_indices: Vec<usize> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(ix, item)| matches!(item, Item::Action { .. }).then_some(ix))
            .collect();
        if action_indices.is_empty() {
            return;
        }
        let pos = action_indices
            .iter()
            .position(|&ix| ix == self.active)
            .unwrap_or(0);
        let next = crate::tabs::step(pos, action_indices.len(), delta);
        self.active = action_indices[next];
    }
}

impl Shell {
    /// Right-click on a host row; `editable` is its index among tern's connections.
    pub(crate) fn open_host_menu(
        &mut self,
        host: &HostEntry,
        editable: usize,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let alias = host.alias.clone();
        let connect = host.clone();
        let new_tab_key = if cfg!(target_os = "macos") {
            "⌘↵"
        } else {
            "Ctrl+↵"
        };
        let mut items = vec![action_key(
            icons::TERMINAL,
            "Connect",
            "↵",
            move |s, w, cx| s.connect_host(connect.clone(), w, cx),
        )];
        let fresh = host.clone();
        items.push(action_key(
            icons::PLUS,
            "Open in new tab",
            new_tab_key,
            move |s, w, cx| s.open_new_tab(&fresh, w, cx),
        ));
        items.push(action_key(
            icons::COPY,
            "Copy SSH command",
            "C",
            move |s, _, cx| s.copy_ssh_command(editable, cx),
        ));
        items.push(Item::Separator);
        items.push(action_key(icons::PEN, "Edit…", "E", move |s, w, cx| {
            let draft = s.connection(editable);
            s.open_form(Some(editable), draft, w, cx);
        }));
        let theme_alias = alias.clone();
        items.push(action(icons::PALETTE, "Theme…", move |s, w, cx| {
            s.open_theme_picker(ThemeTarget::Host(theme_alias.clone()), w, cx)
        }));
        items.push(Item::Separator);
        // The menu is already a deliberate second step, so remove at once; Undo covers it.
        items.push(destructive(icons::TRASH, "Remove", move |s, _, cx| {
            s.confirm_delete = Some(editable);
            s.delete_connection(editable, cx);
        }));
        self.context_menu = Some(ContextMenu::Actions(ActionMenu::new(position, items, cx)));
        cx.notify();
    }

    /// Right-click on a tab.
    pub(crate) fn open_tab_menu(
        &mut self,
        ix: usize,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tabs.get(ix) else {
            return;
        };
        let alias = tab.alias.clone();
        let closed = tab.session().read(cx).status.is_dormant();
        let logging = tab.session().read(cx).is_logging();
        let broadcasting = self.is_broadcasting(tab.id);
        let mut items = Vec::new();
        if closed {
            items.push(action(icons::RESTART, "Reconnect", move |s, w, cx| {
                if let Some(tab) = s.tabs.get(ix) {
                    let session = tab.session().clone();
                    session.update(cx, |s, cx| s.reconnect(cx));
                }
                s.show_tab(ix, w, cx);
            }));
        }
        let again = alias.clone();
        items.push(action(
            icons::PLUS,
            "New tab to this host",
            move |s, w, cx| s.new_session_for(&again, w, cx),
        ));
        items.push(action(icons::PEN, "Rename…", move |s, w, cx| {
            s.start_rename(ix, w, cx)
        }));
        if broadcasting {
            items.push(action(icons::CLOSE, "Stop broadcasting", |s, _, cx| {
                s.stop_broadcast(cx)
            }));
        }
        items.push(action(
            icons::KEYBOARD,
            "Broadcast input to…",
            move |s, _, cx| s.open_broadcast_picker(ix, position, cx),
        ));
        if logging {
            items.push(action(icons::INFO, "Stop logging", move |s, _, cx| {
                s.stop_logging(ix, cx)
            }));
        } else {
            items.push(action(icons::INFO, "Start logging…", move |s, _, cx| {
                s.start_logging(ix, cx)
            }));
        }
        let keymap = cx.global::<crate::keymap::Keymap>();
        let sftp_key = crate::keymap::badge(keymap.combo(crate::keymap::ShortcutId::BrowseFiles));
        let close_key = crate::keymap::badge(keymap.combo(crate::keymap::ShortcutId::CloseTab));
        items.push(action_key(
            icons::FOLDER,
            "Browse files",
            sftp_key,
            move |s, w, cx| s.open_sftp(ix, w, cx),
        ));
        items.push(action(icons::GLOBE, "Port forwards…", move |s, w, cx| {
            s.open_forwards_panel(ix, position, w, cx)
        }));
        let theme_alias = alias.clone();
        items.push(action(icons::PALETTE, "Theme…", move |s, w, cx| {
            s.open_theme_picker(ThemeTarget::Host(theme_alias.clone()), w, cx)
        }));
        items.push(Item::Separator);
        items.push(destructive_key(
            icons::CLOSE,
            "Close tab",
            close_key,
            move |s, w, cx| s.close_tab_at(ix, w, cx),
        ));
        if self.tabs.iter().filter(|tab| tab.alias == alias).count() > 1 {
            items.push(destructive(
                icons::CLOSE,
                "Close other tabs",
                move |s, w, cx| s.close_other_tabs(ix, w, cx),
            ));
        }
        self.context_menu = Some(ContextMenu::Actions(ActionMenu::new(position, items, cx)));
        cx.notify();
    }

    /// Right-click on an entry in Settings → Vault.
    pub(crate) fn open_vault_menu(
        &mut self,
        key: tern_vault::Key,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let mut items = Vec::new();
        if matches!(key, tern_vault::Key::SshKey { .. }) {
            let copy = key.clone();
            items.push(action(icons::COPY, "Copy public key", move |s, _, cx| {
                s.copy_public_key(&copy, cx)
            }));
            items.push(Item::Separator);
        }
        items.push(destructive(icons::TRASH, "Delete", move |s, _, cx| {
            s.delete_secret(&key, cx)
        }));
        self.context_menu = Some(ContextMenu::Actions(ActionMenu::new(position, items, cx)));
        cx.notify();
    }

    /// A second session to the same host, even when one is already open.
    pub(crate) fn open_new_tab(
        &mut self,
        host: &HostEntry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match ConnectSpec::from_host_entry(host) {
            Ok(spec) => self.open_tab(super::Launch::Ssh(spec), host.alias.clone(), window, cx),
            Err(e) => self.notify_toast(super::ToastKind::Critical, e.to_string(), cx),
        }
    }

    fn close_other_tabs(&mut self, keep: usize, window: &mut Window, cx: &mut Context<Self>) {
        if keep >= self.tabs.len() {
            return;
        }
        let id = self.tabs[keep].id;
        let alias = self.tabs[keep].alias.clone();
        self.tabs.retain(|tab| tab.id == id || tab.alias != alias);
        let index = self.tabs.iter().position(|tab| tab.id == id).unwrap_or(0);
        self.sync_broadcast(cx);
        self.activate_tab(index, window, cx);
    }

    fn close_menu(&mut self, cx: &mut Context<Self>) {
        if self.context_menu.take().is_some() {
            cx.notify();
        }
    }

    fn on_menu_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ContextMenu::Actions(menu)) = &mut self.context_menu else {
            return;
        };
        match event.keystroke.key.as_str() {
            "escape" => {
                self.close_menu(cx);
                self.restore_focus(window, cx);
            }
            "down" => {
                menu.step(1);
                cx.notify();
            }
            "up" => {
                menu.step(-1);
                cx.notify();
            }
            "enter" => {
                let run = match menu.items.get(menu.active) {
                    Some(Item::Action { run, .. }) => Some(run.clone()),
                    _ => None,
                };
                self.context_menu = None;
                if let Some(run) = run {
                    run(self, window, cx);
                } else {
                    self.restore_focus(window, cx);
                }
                cx.notify();
            }
            _ => {}
        }
        // Always stop propagation while a context menu is open so typing never leaks into the
        // live remote SSH shell underneath.
        cx.stop_propagation();
    }

    pub(super) fn render_menu(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = match self.context_menu.as_ref()? {
            ContextMenu::Actions(menu) => menu,
            ContextMenu::Fonts(menu) => return Some(self.render_font_menu(menu, cx)),
        };
        if !menu.focus.is_focused(window) {
            window.focus(&menu.focus, cx);
        }
        let t = self.theme;
        let mut card = crate::ds::menu_card(&t, "context-menu")
            .track_focus(&menu.focus)
            .on_key_down(cx.listener(Self::on_menu_key))
            .on_mouse_down_out(cx.listener(|s, _, w, cx| {
                s.close_menu(cx);
                s.restore_focus(w, cx);
            }));
        for (ix, item) in menu.items.iter().enumerate() {
            card = match item {
                Item::Separator => {
                    card.child(div().h(px(1.)).mx(px(-5.)).my(px(4.)).bg(t.hairline))
                }
                Item::Action {
                    icon: glyph,
                    label,
                    shortcut,
                    destructive,
                    run,
                } => {
                    let run = run.clone();
                    let active = ix == menu.active;
                    card.child(
                        div()
                            .id(("menu-item", ix))
                            .px(px(9.))
                            .min_h(px(28.))
                            .rounded(px(7.))
                            .flex()
                            .items_center()
                            .gap(px(9.))
                            .cursor_pointer()
                            .text_color(t.text.opacity(0.92))
                            .when(*destructive, |el| el.text_color(t.danger))
                            .hover_fade(
                                format!("menu-item-{ix}"),
                                gpui::transparent_black(),
                                t.row_active,
                            )
                            .when(active, |el| el.bg(t.row_active))
                            .on_click(cx.listener(move |s, _, w, cx| {
                                s.context_menu = None;
                                run(s, w, cx);
                                cx.notify();
                            }))
                            .child(icon(glyph).size(px(14.)).text_color(if *destructive {
                                t.danger
                            } else {
                                t.muted
                            }))
                            .child(div().flex_1().min_w_0().child(label.clone()))
                            .when_some(shortcut.clone(), |el, key| {
                                el.child(crate::ds::kbd_chip(&t, key))
                            }),
                    )
                }
            };
        }
        Some(
            deferred(
                anchored()
                    .position(menu.position)
                    .snap_to_window_with_margin(px(8.))
                    .child(card),
            )
            .priority(2)
            .into_any_element(),
        )
    }
}
