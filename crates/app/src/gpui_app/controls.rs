use super::*;

pub(super) fn panel(colors: Colors) -> Div {
    div()
        .flex()
        .flex_col()
        .rounded(px(8.))
        .border_1()
        .border_color(rgb(colors.border))
        .bg(rgb(colors.panel))
        .p_3()
}

pub(super) fn modal() -> Div {
    div()
        .absolute()
        .inset_0()
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgba(0x00000080))
}

pub(super) fn heading(label: &str, size: f32) -> Div {
    div()
        .text_size(px(size))
        .font_weight(gpui::FontWeight::BOLD)
        .child(i18n::tr_simple(label))
}

pub(super) fn separator(color: u32) -> Div {
    div().h(px(1.)).flex_shrink_0().bg(rgb(color))
}

pub(super) fn chevron(colors: Colors) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let mut path = gpui::PathBuilder::stroke(px(1.));
            path.move_to(bounds.origin);
            path.line_to(bounds.origin + gpui::point(px(5.), px(5.)));
            path.line_to(bounds.origin + gpui::point(px(10.), px(0.)));
            if let Ok(path) = path.build() {
                window.paint_path(path, rgb(colors.muted));
            }
        },
    )
    .w(px(11.))
    .h(px(6.))
    .mr_1()
    .flex_shrink_0()
}

pub(super) fn control_surface(colors: Colors) -> Div {
    div()
        .flex()
        .items_center()
        .h(px(32.))
        .flex_shrink_0()
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(colors.control_border))
        .bg(rgb(colors.field))
}

pub(super) fn button(
    id: &'static str,
    label: &str,
    enabled: bool,
    colors: Colors,
) -> Stateful<Div> {
    control_surface(colors)
        .id(id)
        .justify_center()
        .px(px(10.))
        .when(enabled, |button| {
            button
                .cursor_pointer()
                .hover(|style| style.bg(rgb(colors.hover)))
        })
        .when(!enabled, |button| button.opacity(0.55))
        .child(label.to_owned())
}

pub(super) fn field_label(colors: Colors, label: &str) -> Div {
    div()
        .flex_shrink_0()
        .truncate()
        .text_size(px(13.))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(rgb(colors.text))
        .child(label.to_owned())
}

pub(super) fn entry_box(entry: Entity<TextEntry>, colors: Colors, enabled: bool) -> Stateful<Div> {
    control_surface(colors)
        .id(("text-entry", entry.entity_id()))
        .flex_1()
        .min_w(px(0.))
        .overflow_hidden()
        .px(px(10.))
        .child(entry)
        .when(!enabled, |field| {
            field
                .opacity(0.55)
                .child(div().occlude().absolute().inset_0())
        })
}

pub(super) fn form_row(label: &str, colors: Colors) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(field_label(colors, label).w(px(112.)))
}

pub(super) fn path_row(
    label: &str,
    entry: Entity<TextEntry>,
    picker: Stateful<Div>,
    colors: Colors,
    enabled: bool,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(field_label(colors, label).w(px(125.)))
        .child(entry_box(entry, colors, enabled))
        .child(picker)
}

pub(super) fn output_row<F>(
    label: &str,
    checked: bool,
    entry: Entity<TextEntry>,
    picker: Stateful<Div>,
    colors: Colors,
    enabled: bool,
    on_toggle: F,
) -> Div
where
    F: Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
{
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(
            checkbox(label, checked, enabled, colors)
                .w(px(125.))
                .when(enabled, |item| item.on_click(on_toggle)),
        )
        .child(entry_box(entry, colors, enabled))
        .child(picker)
}

pub(super) fn checkmark(color: u32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let mut path = gpui::PathBuilder::stroke(px(1.8));
            if let gpui::PathStyle::Stroke(style) = &mut path.style {
                style.line_cap = gpui::LineCap::Round;
                style.line_join = gpui::LineJoin::Round;
            }
            path.move_to(bounds.origin + gpui::point(px(1.), px(6.)));
            path.line_to(bounds.origin + gpui::point(px(4.5), px(9.5)));
            path.line_to(bounds.origin + gpui::point(px(11.), px(2.5)));
            if let Ok(path) = path.build() {
                window.paint_path(path, rgb(color));
            }
        },
    )
    .size(px(12.))
    .flex_shrink_0()
}

pub(super) fn checkbox(label: &str, checked: bool, enabled: bool, colors: Colors) -> Stateful<Div> {
    div()
        .id(format!("check-{label}"))
        .flex()
        .items_center()
        .flex_shrink_0()
        .gap_3()
        .when(enabled, |checkbox| {
            checkbox
                .cursor_pointer()
                .hover(|style| style.text_color(rgb(colors.muted)))
        })
        .child(
            div()
                .size(px(18.))
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .rounded(px(2.))
                .border_1()
                .border_color(rgb(if checked {
                    colors.accent
                } else {
                    colors.check_border
                }))
                .when(checked, |mark| {
                    mark.bg(rgb(colors.accent)).child(checkmark(if colors.dark {
                        0x161616
                    } else {
                        0xffffff
                    }))
                }),
        )
        .child(label.to_owned())
        .when(!enabled, |item| item.opacity(0.55))
}

pub(super) fn popup(colors: Colors) -> Div {
    div()
        .occlude()
        .flex()
        .flex_col()
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(colors.control_border))
        .bg(rgb(colors.panel))
        .shadow_md()
        .p_1()
}

pub(super) fn dropdown(
    contents: Div,
    on_outside: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    canvas(
        move |trigger, window, cx| {
            let mut popup = gpui::anchored()
                .attach(trigger, gpui::Anchor::BottomLeft)
                .offset(gpui::point(px(0.), px(2.)))
                .child(contents.w(trigger.size.width).on_mouse_down_out(
                    move |event, window, cx| {
                        if !trigger.contains(&event.position) {
                            on_outside(event, window, cx);
                        }
                    },
                ))
                .into_any_element();
            popup.layout_as_root(gpui::AvailableSpace::min_size(), window, cx);
            window.defer_draw(popup, gpui::point(px(0.), px(0.)), 1, None);
        },
        |_, (), _, _| (),
    )
    .absolute()
    .inset_0()
}

pub(super) fn menu_item(index: usize, label: String, colors: Colors) -> Stateful<Div> {
    div()
        .id(index)
        .w_full()
        .min_w(px(0.))
        .h(px(28.))
        .flex()
        .items_center()
        .rounded(px(4.))
        .px_2()
        .cursor_pointer()
        .hover(|style| style.bg(rgb(colors.hover)))
        .child(div().truncate().child(label))
}

pub(super) fn table_row(codec: String, kind: String) -> Div {
    div()
        .h(px(30.))
        .flex()
        .items_center()
        .gap_1()
        .px(px(10.))
        .child(div().flex_1().min_w(px(0.)).truncate().child(codec))
        .child(div().w(px(110.)).flex_shrink_0().truncate().child(kind))
}

pub(super) struct TextTooltip(pub(super) String, pub(super) Colors);

impl Render for TextTooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .rounded(px(4.))
            .border_1()
            .border_color(rgb(self.1.border))
            .bg(rgb(self.1.panel))
            .text_color(rgb(self.1.text))
            .text_size(px(12.))
            .px_2()
            .py_1()
            .child(self.0.clone())
    }
}
