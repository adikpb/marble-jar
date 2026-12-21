//! Shared Lamplight visual components: marble dots, paper slips, tag fields,
//! meanings body, and field/typography helpers.

use rune::{Color, El, PointerEvent, TextEdit, TextStyle, col, el, row, text, text_input};

use crate::app::{State, TagTarget};
use crate::braving::{BRAVING_TAGS, TAG_GLOSSES, gloss};
use crate::model::JAR_CAPACITY;
use crate::theme::{self, colors};

/// Twenty marble slots. Shelf boards fill left-to-right; the jar vessel
/// fills bottom-up, its gloss dot catching the lamplight.
pub fn marble_dots(
    key_prefix: &str,
    count: i64,
    hues: &[Color],
    size: f32,
    bottom_up: bool,
    label: Option<String>,
) -> El {
    let cs = colors();
    let mut dots = row()
        .key(format!("{key_prefix}-dots"))
        .w_full()
        .gap(7.0)
        .flex_wrap();
    if let Some(label) = label {
        dots = dots.role("img").label(label);
    }
    for i in 0..JAR_CAPACITY {
        let filled = if bottom_up {
            i >= JAR_CAPACITY - count
        } else {
            i < count
        };
        let slot = if bottom_up { JAR_CAPACITY - 1 - i } else { i };
        let dot = if filled {
            let hue_index = count - 1 - slot;
            let hue = if hue_index >= 0 {
                hues.get(hue_index as usize).copied().unwrap_or(cs.honey)
            } else {
                cs.honey
            };
            let gloss = el()
                .absolute(size * 0.16, size * 0.12)
                .size(size * 0.34, size * 0.34)
                .radius(size * 0.17)
                .fill(cs.gloss);
            el().key(format!("{key_prefix}-dot-{i}"))
                .size(size, size)
                .radius(size / 2.0)
                .fill(hue)
                .clip_rounded(size / 2.0)
                .child(gloss)
        } else {
            el().key(format!("{key_prefix}-dot-{i}"))
                .size(size, size)
                .radius(size / 2.0)
                .fill(Color::TRANSPARENT)
                .border(1.5, cs.empty_ring)
        };
        dots = dots.child(dot);
    }
    dots
}

/// A paper slip pinned to the board: the only light surface in the product.
pub fn slip(
    key: String,
    reason: &str,
    fallback: &str,
    hue: Color,
    removed: bool,
    meta: &str,
) -> El {
    let cs = colors();
    let words = if reason.is_empty() { fallback } else { reason };
    let words_owned = words.to_owned();
    let words_len = words_owned.len();
    let mut words_el = text(words_owned)
        .key("slip-words")
        .font(theme::hand_20())
        .color(cs.paper_ink)
        .wrap();
    if removed {
        words_el = words_el.strike(0, words_len, Some(cs.struck));
    }
    let mut card = col()
        .key(key)
        .w_full()
        .fill(if removed { cs.paper_deep } else { cs.paper })
        .radius(6.0)
        .pt(10.0)
        .px(12.0)
        .pb(12.0)
        .role("group")
        .label(format!("{words}, {meta}"))
        .box_shadow(theme::shadow_slip())
        .child(
            el().key("slip-pin")
                .size(13.0, 13.0)
                .radius(6.5)
                .mb(6.0)
                .fill(hue)
                .box_shadow(theme::shadow_pin()),
        )
        .child(words_el)
        .child(
            text(meta.to_owned())
                .key("slip-meta")
                .font(theme::body(12.0, 16.0))
                .color(cs.paper_soft)
                .mt(4.0)
                .wrap(),
        );
    if removed {
        card = card.layer_opacity(0.82);
    }
    card
}

fn tag_peek_for(s: &State, target: TagTarget) -> Option<&str> {
    s.tag_peek(target)
}

/// The seven BRAVING tag pills with their shared gloss line, long-press/hover
/// peek, tap-to-clear, and carried-default mark.
pub fn tag_field(s: &State, target: TagTarget, value: &str, carried: bool, id_prefix: &str) -> El {
    let cs = colors();
    let peek = tag_peek_for(s, target).map(str::to_owned);
    let mut field = col().key(format!("{id_prefix}field")).w_full();

    let mut pills = row()
        .key(format!("{id_prefix}row"))
        .w_full()
        .gap(8.0)
        .flex_wrap();
    for tag in BRAVING_TAGS {
        let hue = theme::tag_hue(tag);
        let active = value == tag;
        let is_carried = carried && active && !value.is_empty();
        let gloss_text = gloss(tag).unwrap_or("");
        let mut a11y_label = if gloss_text.is_empty() {
            tag.to_owned()
        } else {
            format!("{tag}. {gloss_text}")
        };
        if is_carried {
            a11y_label.push_str(", carried from last time");
        }
        if active {
            a11y_label.push_str(", selected");
        }
        let fill = if active { hue } else { cs.board };
        let border = if active { hue } else { cs.hairline };
        let label_color = if active { cs.paper_ink } else { cs.ink_soft };
        let pin_color = if active { cs.paper_ink } else { hue };

        let tag_press = tag;
        let tag_hover = tag;
        let tag_focus = tag;
        let tag_long = tag;

        let mut pill = row()
            .key(format!("{id_prefix}{tag}"))
            .test_id(format!("{id_prefix}{tag}"))
            .role("button")
            .label(a11y_label)
            .checked(active)
            .focusable(true)
            .press_on_return()
            .items_center()
            .gap(7.0)
            .px(12.0)
            .py(8.0)
            .radius(99.0)
            .fill(fill)
            .border(2.0, border)
            .hover(cs.ink.alpha(0.04))
            .press_fill(fill.alpha(0.8))
            .on_press(move |s: &mut State| s.select_tag_value(target, tag_press))
            .on_long_press(
                move |s: &mut State, _ev: PointerEvent, _tx: &mut rune::Tx| {
                    s.set_tag_peek(target, Some(tag_long.to_owned()));
                },
            )
            .on_hover_change(move |s: &mut State, hovered: bool, _tx: &mut rune::Tx| {
                if hovered {
                    s.set_tag_peek(target, Some(tag_hover.to_owned()));
                } else {
                    s.clear_tag_peek(target, tag_hover);
                }
            })
            .on_focus_change(move |s: &mut State, focused: bool, _tx: &mut rune::Tx| {
                if focused {
                    s.set_tag_peek(target, Some(tag_focus.to_owned()));
                } else {
                    s.clear_tag_peek(target, tag_focus);
                }
            })
            .child(
                el().key("tag-pin")
                    .size(12.0, 12.0)
                    .radius(6.0)
                    .fill(pin_color),
            )
            .child(
                text(tag)
                    .key("tag-label")
                    .font(theme::semi_13_5())
                    .color(label_color)
                    .single_line(),
            );
        if !active && !gloss_text.is_empty() {
            pill = pill.description(format!("Long-press to hear what {tag} means"));
        }
        pills = pills.child(pill);
    }
    field = field.child(pills);

    let active_gloss = if value.is_empty() {
        String::new()
    } else {
        gloss(value).unwrap_or("").to_owned()
    };
    let peek_gloss = if value.is_empty() {
        peek.as_deref().and_then(gloss).unwrap_or("").to_owned()
    } else {
        String::new()
    };
    let show_carried = carried && !value.is_empty() && !active_gloss.is_empty();
    let gloss_line = if show_carried {
        format!("{value} · last time — {active_gloss}")
    } else if !active_gloss.is_empty() {
        active_gloss
    } else if let Some(peek_tag) = peek.as_deref() {
        if !peek_gloss.is_empty() {
            format!("{peek_tag} — {peek_gloss}")
        } else {
            String::new()
        }
    } else {
        String::new()
    };
    if !gloss_line.is_empty() {
        field = field.child(
            text(gloss_line.clone())
                .key(format!("{id_prefix}gloss"))
                .test_id(format!("{id_prefix}gloss"))
                .label(gloss_line)
                .font(theme::body(13.0, 18.0))
                .color(cs.ink_soft)
                .mt(8.0)
                .wrap(),
        );
    }
    field
}

pub fn meanings_body(key: &str) -> El {
    let cs = colors();
    let mut body = col()
        .key(key)
        .test_id(key)
        .role("group")
        .label("The seven BRAVING meanings")
        .w_full()
        .mt(4.0);
    for (tag, gloss_text) in TAG_GLOSSES {
        body = body.child(
            text(format!("{tag} — {gloss_text}"))
                .key(format!("meanings-{tag}"))
                .font(theme::body(13.0, 19.0))
                .color(cs.ink_soft)
                .mt(4.0)
                .wrap(),
        );
    }
    body
}

pub fn section_title(title: &str) -> El {
    let cs = colors();
    text(title.to_owned())
        .font(theme::display_22())
        .color(cs.ink)
        .role("heading")
        .level(2)
        .wrap()
}

pub fn field_label(title: &str) -> El {
    let cs = colors();
    text(title.to_owned())
        .font(theme::semi_13_5())
        .color(cs.ink_soft)
        .mt(12.0)
        .mb(8.0)
}

/// Shared single-line field chrome. The caller chains `.on_edit` / `.on_submit`.
pub fn field_base(
    edit: &TextEdit,
    key: &str,
    label: &str,
    hint: Option<&str>,
    placeholder: &str,
    fill: Color,
    style: TextStyle,
) -> El {
    let cs = colors();
    let mut field = text_input(edit, style)
        .key(key)
        .test_id(key)
        .label(label)
        .placeholder(placeholder, cs.ink_faint)
        .color(cs.ink)
        .caret(cs.ink, cs.ink.alpha(0.28))
        .single_line()
        .fill(fill)
        .border(1.0, cs.hairline)
        .radius(14.0)
        .px(14.0)
        .py(13.0)
        .h(48.0)
        .min_h(48.0)
        .no_focus_ring();
    if let Some(hint) = hint {
        field = field.description(hint);
    }
    field
}
