// Adapted from zeron crates/ui/src/app_menus.rs (MIT).
// Adapted from zeron crates/ui/src/shell.rs (traffic-light-aware titlebar layout) (MIT).
// Adapted from zeron crates/ui/src/shell.rs (WidthTween, sidebar resize handle, DragGhost) (MIT).
//! The window's chrome: the macOS menu bar and its app-wide shortcuts (without `set_menus` macOS
//! shows no menu and ⌘Q does nothing), the custom titlebar (app name, tabs, and an empty strip
//! that drags the window), and the sidebar width animation with the drag that resizes it.

use std::time::{Duration, Instant};

use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Context, Empty, InteractiveElement, IntoElement, KeyBinding, MouseButton, ParentElement,
    Render, StatefulInteractiveElement, Styled, Window, WindowControlArea, actions, div, px,
};
#[cfg(target_os = "macos")]
use gpui::{Menu, MenuItem};

use crate::ds;
use crate::hover::{Accessible as _, HoverFade as _};
use crate::settings::{SIDEBAR_MAX, SIDEBAR_MIN};
use crate::theme::{SPACE_SM, TITLEBAR_HEIGHT, TITLEBAR_TOP_PAD, Theme, titlebar_content_start};

actions!(
    tern,
    [
        Quit, Hide, HideOthers, ShowAll, Minimize, Zoom, GoBack, GoForward
    ]
);

pub fn init_menus(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
    cx.on_action(|_: &Minimize, cx| with_active_window(cx, |w| w.minimize_window()));
    cx.on_action(|_: &Zoom, cx| with_active_window(cx, |w| w.zoom_window()));
    // Only macOS has an application menu bar; elsewhere the chords below are all there is.
    #[cfg(target_os = "macos")]
    cx.set_menus([
        Menu {
            name: "tern".into(),
            items: vec![
                MenuItem::action("Settings…", crate::shell::OpenSettings),
                MenuItem::separator(),
                MenuItem::action("Hide tern", Hide),
                MenuItem::action("Hide Others", HideOthers),
                MenuItem::action("Show All", ShowAll),
                MenuItem::separator(),
                MenuItem::action("Quit tern", Quit),
            ],
            disabled: false,
        },
        Menu {
            name: "Window".into(),
            items: vec![
                MenuItem::action("Minimize", Minimize),
                MenuItem::action("Zoom", Zoom),
            ],
            disabled: false,
        },
    ]);
}

/// The menu's own chords; not rebindable, as in every macOS app. Windows and Linux have only
/// Quit (Ctrl+Shift+Q); there is no Hide, and the window manager minimises.
#[cfg(not(target_os = "macos"))]
pub fn menu_bindings() -> Vec<KeyBinding> {
    vec![KeyBinding::new("ctrl-shift-q", Quit, None)]
}

/// The menu's own chords; not rebindable, as in every macOS app.
#[cfg(target_os = "macos")]
pub fn menu_bindings() -> Vec<KeyBinding> {
    vec![
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-h", Hide, None),
        KeyBinding::new("alt-cmd-h", HideOthers, None),
        KeyBinding::new("cmd-m", Minimize, None),
        KeyBinding::new("cmd-[", GoBack, None),
        KeyBinding::new("cmd-]", GoForward, None),
    ]
}

fn with_active_window(cx: &mut App, f: impl FnOnce(&mut Window)) {
    if let Some(window) = cx.active_window() {
        window.update(cx, |_, window, _| f(window)).ok();
    }
}

/// Zeron ds/title_bar.luau: sidebar toggle, Back and Forward, followed by the app action and tabs.
pub fn render_titlebar(
    t: &Theme,
    window: &Window,
    sidebar_open: bool,
    navigation: (bool, bool),
    tabs: impl IntoElement,
    tint: Option<gpui::Hsla>,
    cx: &mut gpui::Context<crate::shell::Shell>,
) -> impl IntoElement {
    let fullscreen = window.is_fullscreen();
    let windows_caption = cfg!(windows) && !fullscreen;
    let keymap = cx.global::<crate::keymap::Keymap>();
    let k_sidebar = crate::keymap::badge(keymap.combo(crate::keymap::ShortcutId::ToggleSidebar));
    let k_picker = crate::keymap::badge(keymap.combo(crate::keymap::ShortcutId::HostPicker));
    let k_sftp = crate::keymap::badge(keymap.combo(crate::keymap::ShortcutId::BrowseFiles));
    let k_snippets = crate::keymap::badge(keymap.combo(crate::keymap::ShortcutId::Snippets));
    let (k_back, k_fwd) = if cfg!(target_os = "macos") {
        ("⌘[", "⌘]")
    } else {
        ("Alt+←", "Alt+→")
    };
    div()
        .h(px(TITLEBAR_HEIGHT))
        .flex_none()
        .when_some(tint, |el, c| el.bg(c))
        .pt(px(TITLEBAR_TOP_PAD))
        .pl(px(titlebar_content_start(fullscreen)))
        .when(!windows_caption, |bar| bar.pr(px(SPACE_SM)))
        .flex()
        .items_center()
        .gap(px(SPACE_SM))
        .child(
            ds::glass_pill(t, 28.)
                .gap(px(4.))
                .child(
                    control("toggle-sidebar", t)
                        .icon_button_shortcut("Toggle sidebar", k_sidebar, t)
                        .on_click(cx.listener(|s, _, _, cx| s.toggle_sidebar(true, cx)))
                        .child(crate::icons::sidebar_glyph(sidebar_open, 14.5, t.muted)),
                )
                .children(
                    [
                        (
                            "nav-previous",
                            "Back",
                            k_back,
                            crate::icons::ARROW_LEFT,
                            false,
                            navigation.0,
                        ),
                        (
                            "nav-next",
                            "Forward",
                            k_fwd,
                            crate::icons::ARROW_RIGHT,
                            true,
                            navigation.1,
                        ),
                    ]
                    .into_iter()
                    .map(|(id, label, shortcut, glyph, forward, enabled)| {
                        control(id, t)
                            .icon_button_shortcut(label, shortcut, t)
                            .when(!enabled, |el| el.opacity(0.32).cursor_default())
                            .when(enabled, |el| {
                                el.on_click(
                                    cx.listener(move |s, _, w, cx| s.navigate(forward, w, cx)),
                                )
                            })
                            .child(crate::icons::icon(glyph).size(px(15.)).text_color(t.muted))
                    }),
                ),
        )
        .child(tabs)
        .child(
            ds::circle_button(t, "new-workspace-session", 26.)
                .icon_button("New terminal", t)
                .on_click(cx.listener(|s, _, w, cx| s.new_workspace_session(w, cx)))
                .child(
                    crate::icons::icon(crate::icons::PLUS)
                        .size(px(13.5))
                        .text_color(t.muted),
                ),
        )
        .child(
            div()
                // The drag strip keeps a grab area even when the tabs fill the bar.
                .flex_1()
                .min_w(px(48.))
                .h_full()
                .window_control_area(WindowControlArea::Drag)
                .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move()),
        )
        .child(
            ds::glass_pill(t, 28.)
                .child(
                    control("titlebar-picker", t)
                        .icon_button_shortcut("Quick switch", k_picker, t)
                        .on_click(cx.listener(|s, _, w, cx| s.toggle_picker(w, cx)))
                        .child(
                            crate::icons::icon(crate::icons::SEARCH)
                                .size(px(13.5))
                                .text_color(t.muted),
                        ),
                )
                .child(
                    control("titlebar-sftp", t)
                        .icon_button_shortcut("Browse remote files", k_sftp, t)
                        .on_click(cx.listener(|s, _, w, cx| s.toggle_sftp(w, cx)))
                        .child(
                            crate::icons::icon(crate::icons::FOLDER)
                                .size(px(13.5))
                                .text_color(t.muted),
                        ),
                )
                .child(
                    control("titlebar-snippets", t)
                        .icon_button_shortcut("Snippets", k_snippets, t)
                        .on_click(cx.listener(|s, _, w, cx| s.toggle_snippet_picker(w, cx)))
                        .child(
                            crate::icons::icon(crate::icons::FILE_CODE)
                                .size(px(13.5))
                                .text_color(t.muted),
                        ),
                ),
        )
        .when(windows_caption, |bar| {
            let (zoom, glyph) = if window.is_maximized() {
                ("Restore", "\u{e923}")
            } else {
                ("Maximize", "\u{e922}")
            };
            bar.child(
                div().flex().h_full().flex_none().children(
                    [
                        ("Minimize", "\u{e921}", WindowControlArea::Min),
                        (zoom, glyph, WindowControlArea::Max),
                        ("Close", "\u{e8bb}", WindowControlArea::Close),
                    ]
                    .into_iter()
                    .map(|(label, glyph, area)| {
                        div()
                            .id(label)
                            .icon_button(label, t)
                            .w(px(46.))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .font_family("Segoe MDL2 Assets")
                            .text_size(px(10.))
                            .text_color(t.text)
                            .hover(|button| button.bg(t.row_hover))
                            .window_control_area(area)
                            .child(glyph)
                    }),
                ),
            )
        })
}

fn control(id: &'static str, t: &Theme) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .size(px(24.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .hover_fade(
            format!("titlebar-{id}"),
            gpui::transparent_black(),
            t.row_hover,
        )
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

/// zeron's pane transition: 200 ms ease-out.
pub const TWEEN: Duration = Duration::from_millis(200);
/// Half the width of the invisible grab strip centred on the sidebar edge.
pub const HANDLE_HALF_WIDTH: f32 = 10.0;

#[derive(Debug, Clone, Copy)]
pub struct WidthTween {
    pub from: f32,
    pub to: f32,
    pub started: Instant,
}

impl WidthTween {
    pub fn new(from: f32, to: f32) -> Self {
        Self {
            from,
            to,
            started: Instant::now(),
        }
    }

    /// The width now, or `None` once the tween has finished.
    pub fn sample(&self, now: Instant) -> Option<f32> {
        let elapsed = now.saturating_duration_since(self.started);
        (elapsed < TWEEN).then(|| width_at(self.from, self.to, elapsed))
    }
}

/// Ease-out cubic from `from` to `to` over [`TWEEN`].
pub fn width_at(from: f32, to: f32, elapsed: Duration) -> f32 {
    let t = (elapsed.as_secs_f32() / TWEEN.as_secs_f32()).clamp(0.0, 1.0);
    let eased = 1.0 - (1.0 - t).powi(3);
    from + (to - from) * eased
}

/// Sidebar width for a pointer at window x `x`: the sidebar starts at the window's left edge.
pub fn dragged_width(x: f32) -> f32 {
    x.clamp(SIDEBAR_MIN, SIDEBAR_MAX)
}

/// Drag payload for the sidebar handle.
pub struct SidebarResize;

/// gpui needs a view to show under the pointer while dragging; the resize shows nothing.
pub struct DragGhost;

impl Render for DragGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tween_starts_at_from_ends_at_to_and_is_front_loaded() {
        assert_eq!(width_at(256.0, 0.0, Duration::ZERO), 256.0);
        assert_eq!(width_at(256.0, 0.0, TWEEN), 0.0);
        // Ease-out covers more than half the distance in the first half of the time.
        let half = width_at(0.0, 100.0, TWEEN / 2);
        assert!(half > 50.0 && half < 100.0, "{half}");
    }

    #[test]
    fn finished_tween_samples_none() {
        let tween = WidthTween::new(0.0, 256.0);
        assert!(tween.sample(tween.started).is_some());
        assert!(tween.sample(tween.started + TWEEN).is_none());
    }

    #[test]
    fn drag_is_clamped_to_the_sidebar_range() {
        assert_eq!(dragged_width(50.0), SIDEBAR_MIN);
        assert_eq!(dragged_width(300.0), 300.0);
        assert_eq!(dragged_width(1200.0), SIDEBAR_MAX);
    }
}
