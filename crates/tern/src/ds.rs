//! Unified Linear × `sar` Design System primitives for GPUI.
//! Every button, sheet, menu, pill bar, and chip across tern pulls from here so sidebar,
//! titlebar, directory, inspector, settings, SFTP, modals, and toasts share one quiet craft.

use gpui::{
    Div, ElementId, FontWeight, InteractiveElement, MouseButton, ParentElement, SharedString,
    Stateful, StatefulInteractiveElement, Styled, div, px,
};

use crate::hover::HoverFade as _;
use crate::theme::Theme;

pub const RADIUS_SHEET: f32 = 16.0;
pub const RADIUS_CARD: f32 = 12.0;
pub const RADIUS_ROW: f32 = 9.0;
pub const RADIUS_FIELD: f32 = 10.0;

/// Linear iPad tactile capsule button: high-contrast solid for primary, frosted glass with
/// specular `glass_rim()` edge for secondary.
pub fn pill_button(
    t: &Theme,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    primary: bool,
) -> Stateful<Div> {
    let id = id.into();
    let fade_key = format!("ds-btn-{id}");
    let el = div()
        .id(id)
        .h(px(30.))
        .px(px(14.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .font_weight(FontWeight::MEDIUM)
        .text_size(px(12.5))
        .cursor_pointer()
        .child(label.into());
    if primary {
        el.text_color(t.terminal_background)
            .hover_fade(fade_key, t.text, t.text.opacity(0.86))
    } else {
        el.border_1()
            .border_color(t.glass_rim())
            .text_color(t.text)
            .hover_fade(fade_key, t.popup, t.row_active)
    }
}

/// Linear iPad `GlassPill`: a paired floating capsule cluster (`TopPill` / titlebar controls).
pub fn glass_pill(t: &Theme, height: f32) -> Div {
    div()
        .flex_none()
        .h(px(height))
        .p(px(2.))
        .rounded_full()
        .border_1()
        .border_color(t.glass_rim())
        .bg(t.popup)
        .flex()
        .items_center()
        .gap(px(2.))
}

/// Linear iPad circular glass icon button (`GlassButton`).
pub fn circle_button(t: &Theme, id: impl Into<ElementId>, size: f32) -> Stateful<Div> {
    let id = id.into();
    let fade_key = format!("ds-circle-{id}");
    div()
        .id(id)
        .flex_none()
        .size(px(size))
        .rounded_full()
        .border_1()
        .border_color(t.glass_rim())
        .bg(t.popup)
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover_fade(fade_key, t.popup, t.row_active)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

/// Modal sheet / command palette container (`RADIUS_SHEET`, frosted specular rim, deep shadow).
pub fn sheet_card(t: &Theme, id: impl Into<ElementId>, width: f32) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(width))
        .flex()
        .flex_col()
        .rounded(px(RADIUS_SHEET))
        .border_1()
        .border_color(t.glass_rim())
        .bg(t.popup)
        .shadow_lg()
        .overflow_hidden()
        .text_color(t.text)
}

/// Context / dropdown menu surface (`sar` Linear popover geometry).
pub fn menu_card(t: &Theme, id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .occlude()
        .min_w(px(224.))
        .max_w(px(360.))
        .max_h(px(480.))
        .overflow_y_scroll()
        .p(px(5.))
        .flex()
        .flex_col()
        .rounded(px(RADIUS_CARD))
        .border_1()
        .border_color(t.glass_rim())
        .bg(t.popup)
        .shadow_lg()
        .text_size(px(12.5))
        .text_color(t.text)
}

/// Quiet dark capsule chip (`sar/Parts.swift::Chip`) for properties and tags — borderless in
/// standard mode so minor elements never fight for attention; outlined in High Contrast mode.
pub fn chip(t: &Theme) -> Div {
    let el = div()
        .h(px(25.))
        .px(px(9.))
        .rounded_full()
        .bg(t.chip())
        .flex()
        .items_center()
        .gap(px(5.));
    if t.high_contrast {
        el.border_1().border_color(t.hairline)
    } else {
        el
    }
}

/// Crisp borderless keycap badge for context menus, tooltips, and shortcut tables.
pub fn kbd_chip(t: &Theme, key: impl Into<SharedString>) -> Div {
    let el = div()
        .flex_none()
        .h(px(18.))
        .px(px(5.))
        .rounded(px(4.))
        .bg(t.chip())
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(10.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(t.muted)
        .child(key.into());
    if t.high_contrast {
        el.border_1().border_color(t.hairline)
    } else {
        el
    }
}
