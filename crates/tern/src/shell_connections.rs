// Adapted from zeron crates/ui/src/shell/command_palette.rs (palette card and overlay) (MIT).
//! Adding, editing and removing connections: the form, its vault step, and the list changes.

use crate::hover::HoverFade as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext, Context, Entity, Focusable, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, SharedString, StatefulInteractiveElement, Styled, Subscription,
    Window, anchored, deferred, div, point, px,
};
use tern_ssh::SecretString;
use tern_vault::{Key, Vault, VaultError};

use super::{Shell, Toast, ToastKind};
use crate::connections::{self, Connection, DEFAULT_KEEP_ALIVE, Draft};
use crate::keeper::Keeper;
use crate::sidebar;
use crate::text_input::{InputColors, TextInput};
use crate::theme::Theme;

#[path = "shell_connection_advanced.rs"]
mod advanced;

/// Space kept free around the form sheet, per side.
const FORM_MARGIN: f32 = 24.;
const FORWARD_HINT: &str = "-L 8080:db:5432   (-R and -D too)";

pub(super) struct ConnectionForm {
    /// Index into the shell's connections when editing; `None` for a new one.
    editing: Option<usize>,
    name: Entity<TextInput>,
    host: Entity<TextInput>,
    port: Entity<TextInput>,
    user: Entity<TextInput>,
    key: Entity<TextInput>,
    group: Entity<TextInput>,
    tags: Entity<TextInput>,
    proxy_jump: Entity<TextInput>,
    keep_alive: Entity<TextInput>,
    forward_agent: bool,
    /// Whether the collapsed "Advanced" section is showing its fields.
    advanced_open: bool,
    /// Kept from an import; the form has no field for these.
    proxy_command: Option<String>,
    vault_key: Entity<TextInput>,
    password_command: Entity<TextInput>,
    sudo_password_command: Entity<TextInput>,
    agent_socket: Option<String>,
    /// One input per port forward, as `-L`/`-R`/`-D` text; blank rows are ignored on save.
    forwards: Vec<Entity<TextInput>>,
    password: Entity<TextInput>,
    vault_pass: Entity<TextInput>,
    vault_repeat: Entity<TextInput>,
    error: Option<String>,
    busy: bool,
    _repaint: Vec<Subscription>,
}

/// What the vault needs before a typed password can be stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VaultStep {
    None,
    Unlock,
    Create,
}

impl ConnectionForm {
    fn fields(&self) -> Vec<&Entity<TextInput>> {
        let mut all = vec![
            &self.name,
            &self.host,
            &self.port,
            &self.user,
            &self.key,
            &self.group,
            &self.tags,
            &self.proxy_jump,
            &self.keep_alive,
            &self.vault_key,
            &self.password_command,
            &self.sudo_password_command,
            &self.password,
            &self.vault_pass,
            &self.vault_repeat,
        ];
        all.extend(&self.forwards);
        all
    }
}

fn read(input: &Entity<TextInput>, cx: &gpui::App) -> String {
    input.read(cx).text().to_owned()
}

impl Shell {
    /// Opens the form: empty for a new connection, filled for an edit or a duplicate.
    pub(crate) fn open_form(
        &mut self,
        editing: Option<usize>,
        draft: Option<Connection>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let t = self.theme;
        let colors = InputColors {
            text: t.text,
            placeholder: t.faint,
            cursor: t.accent,
            selection: t.accent.opacity(0.35),
        };
        let mut field = |placeholder: &str, masked: bool, value: String| {
            cx.new(|cx| {
                let mut input = TextInput::new(placeholder.to_owned(), masked, colors, cx);
                if !value.is_empty() {
                    input.set_text(value, cx);
                }
                input
            })
        };
        let d = draft.unwrap_or(Connection {
            port: 22,
            user: std::env::var("USER").unwrap_or_default(),
            ..Connection::default()
        });
        let password_hint = if editing.is_some() {
            "Unchanged"
        } else {
            "Optional, saved to the vault"
        };
        let advanced_open = advanced::in_use(&d);
        let form = ConnectionForm {
            editing,
            advanced_open,
            name: field("production-web", false, d.name),
            host: field("10.0.0.5 or example.com", false, d.host),
            // A default port stays blank so the field looks like its neighbours; blank saves as 22.
            port: field(
                "22",
                false,
                if d.port == 22 {
                    String::new()
                } else {
                    d.port.to_string()
                },
            ),
            user: field("deploy", false, d.user),
            key: field(
                "~/.ssh/id_ed25519 (optional)",
                false,
                d.identity_file.unwrap_or_default(),
            ),
            group: field("No group", false, d.group.unwrap_or_default()),
            tags: field("comma separated, e.g. eu, db", false, d.tags.join(", ")),
            proxy_jump: field("bastion, or user@host:port (optional)", false, d.proxy_jump),
            keep_alive: field(
                "30",
                false,
                d.keep_alive.unwrap_or(DEFAULT_KEEP_ALIVE).to_string(),
            ),
            forward_agent: d.forward_agent,
            proxy_command: d.proxy_command,
            vault_key: field(
                "Name of a key in the vault (optional)",
                false,
                d.vault_key.unwrap_or_default(),
            ),
            password_command: field(
                "Prints the password, e.g. gopass show -o …",
                false,
                d.password_command.unwrap_or_default(),
            ),
            sudo_password_command: field(
                "e.g. gopass show -o …",
                false,
                d.sudo_password_command.unwrap_or_default(),
            ),
            agent_socket: d.agent_socket,
            forwards: d
                .forwards
                .iter()
                .map(|f| field(FORWARD_HINT, false, f.clone()))
                .collect(),
            password: field(password_hint, true, String::new()),
            vault_pass: field("Vault passphrase", true, String::new()),
            vault_repeat: field("Repeat vault passphrase", true, String::new()),
            error: None,
            busy: false,
            _repaint: Vec::new(),
        };
        // Typing changes which vault fields show, so the shell re-renders on every edit.
        let mut repaint: Vec<_> = form
            .fields()
            .into_iter()
            .map(|f| {
                cx.observe(f, |shell, _, cx| {
                    if let Some(form) = shell.form.as_mut() {
                        form.error = None;
                    }
                    cx.notify();
                })
            })
            .collect();
        // The vault is first needed when a password is typed; the Keychain gets its one try then.
        repaint.push(cx.observe(&form.password, |shell, password, cx| {
            if wants_keychain(password.read(cx).text()) {
                shell.unlock_from_keychain(cx);
            }
        }));
        let first = form.name.focus_handle(cx);
        self.intro_entered = true;
        self.form = Some(ConnectionForm {
            _repaint: repaint,
            ..form
        });
        self.picker = None;
        window.focus(&first, cx);
        cx.notify();
    }

    /// A blank port-forward row, focused.
    fn add_forward_row(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let t = self.theme;
        let colors = InputColors {
            text: t.text,
            placeholder: t.faint,
            cursor: t.accent,
            selection: t.accent.opacity(0.35),
        };
        let input = cx.new(|cx| TextInput::new(FORWARD_HINT.to_owned(), false, colors, cx));
        window.focus(&input.focus_handle(cx), cx);
        if let Some(form) = self.form.as_mut() {
            form._repaint
                .push(cx.observe(&input, |_, _, cx| cx.notify()));
            form.forwards.push(input);
        }
        cx.notify();
    }

    fn remove_forward_row(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(form) = self.form.as_mut()
            && ix < form.forwards.len()
        {
            form.forwards.remove(ix);
        }
        cx.notify();
    }

    pub(crate) fn connection(&self, ix: usize) -> Option<Connection> {
        self.connections.get(ix).cloned()
    }

    pub(super) fn close_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.form.take().is_some() {
            self.restore_focus(window, cx);
        }
    }

    fn vault_step(&self, cx: &gpui::App) -> VaultStep {
        let Some(form) = &self.form else {
            return VaultStep::None;
        };
        if read(&form.password, cx).is_empty() {
            VaultStep::None
        } else if Keeper::locked(cx) {
            VaultStep::Unlock
        } else if Keeper::exists(cx) {
            VaultStep::None
        } else {
            VaultStep::Create
        }
    }

    fn visible_fields(&self) -> Vec<Entity<TextInput>> {
        let Some(form) = &self.form else {
            return Vec::new();
        };
        let mut fields = vec![
            form.name.clone(),
            form.host.clone(),
            form.port.clone(),
            form.user.clone(),
            form.key.clone(),
            form.group.clone(),
            form.tags.clone(),
            form.password.clone(),
        ];
        // A collapsed section is skipped; its fields are not on screen to land on.
        if form.advanced_open {
            fields.extend([form.proxy_jump.clone(), form.keep_alive.clone()]);
            fields.extend(form.forwards.iter().cloned());
            fields.extend([
                form.vault_key.clone(),
                form.password_command.clone(),
                form.sudo_password_command.clone(),
            ]);
        }
        fields
    }

    fn visible_fields_with_vault(&self, cx: &gpui::App) -> Vec<Entity<TextInput>> {
        let Some(form) = &self.form else {
            return Vec::new();
        };
        let step = self.vault_step(cx);
        let mut fields = self.visible_fields();
        if step != VaultStep::None {
            fields.push(form.vault_pass.clone());
        }
        if step == VaultStep::Create {
            fields.push(form.vault_repeat.clone());
        }
        fields
    }

    fn on_form_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "escape" => self.close_form(window, cx),
            "enter" => self.submit_form(window, cx),
            "tab" => {
                let fields = self.visible_fields_with_vault(cx);
                let at = fields
                    .iter()
                    .position(|f| f.focus_handle(cx).is_focused(window))
                    .unwrap_or(0);
                let delta = if event.keystroke.modifiers.shift {
                    -1
                } else {
                    1
                };
                let next = crate::tabs::step(at, fields.len(), delta);
                if let Some(f) = fields.get(next) {
                    let handle = f.focus_handle(cx);
                    window.focus(&handle, cx);
                    f.update(cx, |input, cx| input.select_everything(cx));
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    fn submit_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let step = self.vault_step(cx);
        let Some(form) = self.form.as_mut() else {
            return;
        };
        if form.busy {
            return;
        }
        if let Some(e) = &self.store_error {
            form.error = Some(e.clone());
            return cx.notify();
        }
        let draft = Draft {
            name: read(&form.name, cx),
            host: read(&form.host, cx),
            port: read(&form.port, cx),
            user: read(&form.user, cx),
            identity_file: read(&form.key, cx),
            group: read(&form.group, cx),
            tags: read(&form.tags, cx),
            vault_key: read(&form.vault_key, cx),
            password_command: read(&form.password_command, cx),
            sudo_password_command: read(&form.sudo_password_command, cx),
            proxy_jump: read(&form.proxy_jump, cx),
            forward_agent: form.forward_agent,
            keep_alive: read(&form.keep_alive, cx),
            forwards: form.forwards.iter().map(|f| read(f, cx)).collect(),
        };
        let editing = form.editing;
        let others: Vec<&str> = self
            .connections
            .iter()
            .enumerate()
            .filter(|(ix, _)| Some(*ix) != editing)
            .map(|(_, c)| c.name.as_str())
            .collect();
        let connection = match connections::validate(&draft, &others, &self.connections) {
            Ok(c) => Connection {
                proxy_command: form.proxy_command.clone(),
                agent_socket: form.agent_socket.clone(),
                ..c
            },
            Err(e) => {
                form.error = Some(e);
                return cx.notify();
            }
        };
        let password = read(&form.password, cx);
        let vault_pass = read(&form.vault_pass, cx);
        if step != VaultStep::None && vault_pass.is_empty() {
            form.error = Some("Enter the vault passphrase to save the password.".into());
            return cx.notify();
        }
        if step == VaultStep::Create && vault_pass != read(&form.vault_repeat, cx) {
            form.error = Some("The vault passphrases differ.".into());
            return cx.notify();
        }
        let key = Key::Password {
            user: connection.user.clone(),
            host: connection.host.clone(),
            port: connection.port,
        };
        if let Err(e) = self.store_connection(editing, connection) {
            if let Some(form) = self.form.as_mut() {
                form.error = Some(e);
            }
            return cx.notify();
        }
        if password.is_empty() {
            self.notify_toast(
                ToastKind::Positive,
                format!("Saved {}", draft.name.trim()),
                cx,
            );
            return self.close_form(window, cx);
        }
        if let Some(form) = self.form.as_mut() {
            form.busy = true;
            // The connection itself is saved; from here on the form stays open only for the
            // vault, and can be re-submitted after a wrong passphrase.
            form.editing = self
                .connections
                .iter()
                .position(|c| c.name == read(&form.name, cx).trim());
        }
        cx.notify();
        self.save_password(
            key,
            SecretString::from(password),
            SecretString::from(vault_pass),
            cx,
        );
    }

    /// Unlocks or creates the vault as needed, stores the password and saves, all off the UI
    /// thread (scrypt takes about a second).
    fn save_password(
        &mut self,
        key: Key,
        password: SecretString,
        vault_pass: SecretString,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = Keeper::path(cx) else {
            return;
        };
        let open = Keeper::take(cx);
        let exists = path.exists();
        let work = cx.background_spawn(async move {
            let mut vault = match open {
                Some(v) => v,
                None if exists => match Vault::unlock(&path, vault_pass) {
                    Ok(v) => v,
                    Err(e) => return (None, Err(e)),
                },
                None => Vault::new(vault_pass),
            };
            vault.set(key, password);
            let saved = vault.save(&path);
            (Some(vault), saved)
        });
        cx.spawn(async move |this, cx| {
            let (vault, result) = work.await;
            let _ = this.update_in(cx, |shell, window, cx| {
                if let Some(v) = vault {
                    Keeper::put(v, cx);
                }
                match result {
                    Ok(()) => {
                        shell.notify_toast(ToastKind::Positive, "Password saved in the vault", cx);
                        shell.close_form(window, cx);
                    }
                    Err(e) => {
                        if let Some(form) = shell.form.as_mut() {
                            form.busy = false;
                            form.error = Some(match e {
                                VaultError::WrongPassphrase => {
                                    "Wrong vault passphrase. The connection is saved; the \
                                     password is not."
                                        .into()
                                }
                                other => format!("Vault: {other}"),
                            });
                        }
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    /// First click asks, second click removes. Saved passwords stay in the vault.
    pub(crate) fn delete_connection(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.confirm_delete != Some(ix) {
            self.confirm_delete = Some(ix);
            return cx.notify();
        }
        self.confirm_delete = None;
        let mut next = self.connections.clone();
        if ix < next.len() {
            next.remove(ix);
        }
        let saved = match crate::settings::dir() {
            Some(dir) => connections::save(&dir, &next).map_err(|e| e.to_string()),
            None => Ok(()),
        };
        match saved {
            Ok(()) => {
                let removed = self.connections.get(ix).cloned();
                self.connections = next;
                self.refresh_hosts();
                if let Some(c) = removed {
                    let name = c.name.clone();
                    self.toast(
                        Toast::new(ToastKind::Default, format!("Removed {name}")).action(
                            "Undo",
                            move |s, _, cx| {
                                let at = ix.min(s.connections.len());
                                let mut next = s.connections.clone();
                                next.insert(at, c.clone());
                                if let Some(dir) = crate::settings::dir()
                                    && connections::save(&dir, &next).is_ok()
                                {
                                    s.connections = next;
                                    s.refresh_hosts();
                                    cx.notify();
                                }
                            },
                        ),
                        cx,
                    );
                }
            }
            Err(e) => self.notify_toast(ToastKind::Critical, e, cx),
        }
        cx.notify();
    }

    pub(super) fn render_form(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let form = self.form.as_ref()?;
        let t = &self.theme;
        let step = self.vault_step(cx);
        let viewport = window.viewport_size();
        let title = if form.editing.is_some() {
            "Edit connection"
        } else {
            "New connection"
        };
        let current_group = read(&form.group, cx);
        // Existing groups, one click to reuse a spelling instead of typing it again.
        let groups = div().flex().flex_wrap().gap(px(6.)).children(
            sidebar::group_names(&self.connections)
                .into_iter()
                .enumerate()
                .map(|(n, name)| {
                    let selected = current_group.eq_ignore_ascii_case(&name);
                    let pick = if selected {
                        String::new()
                    } else {
                        name.clone()
                    };
                    div()
                        .id(("group-chip", n))
                        .h(px(24.))
                        .px(px(10.))
                        .rounded_full()
                        .when(selected || t.high_contrast, |el| {
                            el.border_1().border_color(t.glass_rim())
                        })
                        .flex()
                        .items_center()
                        .text_xs()
                        .when(selected, |el| {
                            el.font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(t.text)
                                .bg(t.row_active)
                        })
                        .when(!selected, |el| {
                            el.text_color(t.muted).hover_fade(
                                format!("group-chip-{n}"),
                                t.chip(),
                                t.row_active,
                            )
                        })
                        .cursor_pointer()
                        .on_click(cx.listener(move |shell, _, _, cx| {
                            if let Some(form) = shell.form.as_ref() {
                                let group = form.group.clone();
                                group.update(cx, |i, cx| i.set_text(pick.clone(), cx));
                            }
                        }))
                        .child(SharedString::from(name))
                }),
        );
        let mut body = div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .px(px(16.))
            .py(px(12.))
            .child(row("Name", &form.name, t))
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .child(div().flex_1().child(row("Host", &form.host, t)))
                    .child(div().w(px(96.)).child(row("Port", &form.port, t))),
            )
            .child(row("User", &form.user, t))
            .child(row("Key file", &form.key, t))
            .child(row("Group", &form.group, t))
            .child(groups)
            .child(row("Tags", &form.tags, t))
            .child(row("Password", &form.password, t))
            .child(self.advanced_section(form, cx));
        match step {
            VaultStep::None => {}
            VaultStep::Unlock => body = body.child(row("Vault passphrase", &form.vault_pass, t)),
            VaultStep::Create => {
                body = body
                    .child(note(
                        "No vault yet: this creates one, locked with this passphrase.",
                        t,
                    ))
                    .child(row("New vault passphrase", &form.vault_pass, t))
                    .child(row("Repeat passphrase", &form.vault_repeat, t));
            }
        }
        let busy = form.busy;
        let card = crate::ds::sheet_card(
            t,
            "connection-form",
            460.0_f32.min(f32::from(viewport.width) - 2. * FORM_MARGIN),
        )
        // The sheet never outgrows the window: the body scrolls between a header and
        // a footer that stay put, so Save is always reachable.
        .max_h(viewport.height - px(2. * FORM_MARGIN))
        .on_key_down(cx.listener(Self::on_form_key))
        .child(
            div()
                .flex_none()
                .px(px(18.))
                .py(px(13.))
                .border_b_1()
                .border_color(t.hairline)
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(title),
                )
                .child(
                    crate::ds::circle_button(t, "form-close", 26.)
                        .on_click(cx.listener(|shell, _, window, cx| shell.close_form(window, cx)))
                        .child(
                            crate::icons::icon(crate::icons::CLOSE)
                                .size(px(12.))
                                .text_color(t.muted),
                        ),
                ),
        )
        .child(
            div()
                .id("connection-form-body")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(body),
        )
        .child(
            div()
                .flex_none()
                .px(px(16.))
                .py(px(10.))
                .border_t_1()
                .border_color(t.hairline)
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_xs()
                        .text_color(t.danger)
                        .children(form.error.clone().map(SharedString::from)),
                )
                .child(
                    button("form-cancel", "Cancel", false, t)
                        .on_click(cx.listener(|shell, _, window, cx| shell.close_form(window, cx))),
                )
                .child(
                    button("form-save", if busy { "Saving…" } else { "Save" }, true, t).on_click(
                        cx.listener(|shell, _, window, cx| shell.submit_form(window, cx)),
                    ),
                ),
        );
        Some(
            deferred(
                anchored().position(point(px(0.), px(0.))).child(
                    div()
                        .occlude()
                        .w(viewport.width)
                        .h(viewport.height)
                        .bg(t.scrim(0.35))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(card),
                ),
            )
            .priority(2)
            .into_any_element(),
        )
    }
}

pub(super) fn row(
    label: &'static str,
    input: &Entity<TextInput>,
    t: &Theme,
) -> impl IntoElement + use<> {
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(div().text_xs().text_color(t.muted).child(label))
        .child(
            div()
                .h(px(32.))
                .px(px(11.))
                .flex()
                .items_center()
                .rounded(px(crate::ds::RADIUS_FIELD))
                .border_1()
                .border_color(t.hairline)
                .bg(t.chip())
                .overflow_hidden()
                .text_sm()
                .child(input.clone()),
        )
}

pub(super) fn note(text: &'static str, t: &Theme) -> impl IntoElement + use<> {
    div().text_xs().text_color(t.muted).child(text)
}

pub(crate) fn button(
    id: &'static str,
    label: impl Into<SharedString>,
    primary: bool,
    t: &Theme,
) -> gpui::Stateful<gpui::Div> {
    crate::settings_widgets::action_button(t, id, label, primary)
}

/// A typed password is what makes the form need the vault; an empty field never asks the Keychain.
fn wants_keychain(password: &str) -> bool {
    !password.is_empty()
}

#[cfg(test)]
mod keychain_tests {
    use super::wants_keychain;

    #[test]
    fn only_a_typed_password_makes_the_form_ask_the_keychain() {
        assert!(!wants_keychain(""));
        assert!(wants_keychain("x"));
    }
}
