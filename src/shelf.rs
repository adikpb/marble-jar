//! Shelf screen: the kitchen shelf at dusk. Shared by narrow (mobile/web)
//! and wide (desktop) compositions; only the arrangement differs.

use rune::{Align, El, ScrollSpec, Transition, col, el, row, text};

use crate::app::{State, TagTarget};
use crate::braving::BRAVING_GUIDE;
use crate::components;
use crate::dates::{day_label_shelf, now_ms};
use crate::model::{FreshSlip, JAR_CAPACITY, PersonRow, SortKey, remove_confirm_copy};
use crate::theme::{self, colors};

pub const WIDE_BREAKPOINT: f32 = 960.0;
const WIDE_RAIL_W: f32 = 300.0;
const WIDE_GAP: f32 = 24.0;
const WIDE_MAX: f32 = 1280.0;
const BOARD_GAP: f32 = 14.0;

pub fn view(s: &State, window_width: f32) -> El {
    let query = s.search.text.trim().to_owned();
    let rows = s.ledger.shelf_rows(&query, s.sort);
    let visible = s.visible_rows(&rows);
    let wide = window_width >= WIDE_BREAKPOINT;

    let content = if wide {
        wide_content(s, &rows, &visible, &query, window_width)
    } else {
        narrow_content(s, &rows, &visible, &query)
    };

    col()
        .key("shelf-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(content)
}

fn page_content(wide: bool) -> El {
    let cs = colors();
    let max_w = if wide { WIDE_MAX } else { 880.0 };
    let pad_x = if wide { 32.0 } else { 20.0 };
    let pt = if wide { 28.0 } else { 26.0 };
    col()
        .key("shelf-content")
        .w_full()
        .max_w(max_w)
        .self_center()
        .px(pad_x)
        .pt(pt)
        .pb(56.0)
        .fill(cs.ground)
}

fn title_block(s: &State) -> El {
    let cs = colors();
    let mut block = col().key("shelf-title-block").w_full();
    block = block.child(
        text("Whose jar are you filling?")
            .key("shelf-title")
            .font(theme::display_40())
            .color(cs.ink)
            .role("heading")
            .level(1)
            .wrap(),
    );
    block = block.child(
        text("Small moments, collected. Trust is a marble jar — every kept promise adds a marble, every broken one takes one away.")
            .key("shelf-lede")
            .font(theme::body_15())
            .color(cs.ink_soft)
            .mt(10.0)
            .wrap(),
    );
    if let Some(notice) = s.storage_notice() {
        block = block.child(
            text(notice)
                .key("storage-notice")
                .role("alert")
                .font(theme::body(13.0, 18.0))
                .color(cs.honey)
                .mt(10.0)
                .wrap(),
        );
    }
    block
}

// ---- Narrow (mobile/web) ---------------------------------------------------------

fn narrow_content(s: &State, rows: &[PersonRow], visible: &[&PersonRow], query: &str) -> El {
    let now = now_ms();
    let cs = colors();
    let is_first_run = s.ledger.people.is_empty() && query.is_empty();
    let has_person = !s.ledger.people.is_empty();
    let has_marble = s
        .ledger
        .people
        .iter()
        .any(|p| s.ledger.live_count(&p.id) > 0);
    let target = s.resolved_log_target(rows);
    let fresh = s.ledger.fresh_slips(rows, now);
    let quiet_week = has_person && fresh.is_empty() && has_marble && s.first_note.is_none();
    let show_composer = !is_first_run && (s.composer_expanded || s.first_note.is_some());
    let show_foot = !fresh.is_empty() || !is_first_run;

    let mut content = page_content(false)
        .child(title_block(s))
        .child(checklist(s));

    if is_first_run {
        content = content.child(composer_preview());
    } else {
        content = content.child(composer_compact(s));
        if show_composer {
            content = content.child(composer_full(
                s,
                rows,
                target.as_deref(),
                has_marble,
                quiet_week,
            ));
            if let Some(note) = &s.first_note {
                content = content.child(first_note_card(note));
            }
        }
        if quiet_week && !s.composer_expanded {
            content = content.child(quiet_line());
        }
    }

    if is_first_run {
        content = content.child(add_row(s).mt(12.0));
    }

    if let Some(undo) = undo_queue(s) {
        content = content.child(undo);
    }

    if visible.is_empty() {
        content = content.child(empty_state(s, query));
    } else {
        let mut boards = col().key("shelf-boards").w_full().mt(14.0);
        for (i, row_data) in visible.iter().enumerate() {
            boards = boards.child(board(s, row_data, i));
        }
        content = content.child(boards);
    }

    if show_foot {
        if !fresh.is_empty() {
            content = content.child(week_ribbon(s, &fresh, now).mt(22.0));
        }
        if !is_first_run {
            content = content.child(add_row(s).mt(if fresh.is_empty() { 0.0 } else { 22.0 }));
        }
        content = content.child(search_field(s).mt(10.0));
        if !rows.is_empty() || !query.is_empty() {
            content = content.child(sort_row(s));
        }
    }
    let _ = cs;
    content
}

// ---- Wide (desktop) --------------------------------------------------------------

fn wide_content(
    s: &State,
    rows: &[PersonRow],
    visible: &[&PersonRow],
    query: &str,
    window_width: f32,
) -> El {
    let now = now_ms();
    let is_first_run = s.ledger.people.is_empty() && query.is_empty();
    let has_person = !s.ledger.people.is_empty();
    let has_marble = s
        .ledger
        .people
        .iter()
        .any(|p| s.ledger.live_count(&p.id) > 0);
    let target = s.resolved_log_target(rows);
    let fresh = s.ledger.fresh_slips(rows, now);
    let quiet_week = has_person && fresh.is_empty() && has_marble && s.first_note.is_none();
    let show_composer = !is_first_run && (s.composer_expanded || s.first_note.is_some());

    let usable = window_width.min(WIDE_MAX) - 64.0 - WIDE_RAIL_W - WIDE_GAP;
    let main_w = usable.max(260.0);
    let cols = if main_w >= 640.0 { 2 } else { 1 };
    let board_w = if cols == 2 {
        (main_w - BOARD_GAP) / 2.0
    } else {
        main_w
    };

    let mut rail = col().key("shelf-rail").w(WIDE_RAIL_W).shrink().gap(0.0);
    rail = rail.child(checklist(s));
    rail = rail.child(add_row(s).mt(16.0));
    if !is_first_run {
        rail = rail.child(search_field(s).mt(14.0));
        if !rows.is_empty() || !query.is_empty() {
            rail = rail.child(sort_row(s));
        }
    }
    if !fresh.is_empty() {
        rail = rail.child(week_ribbon(s, &fresh, now).mt(18.0));
    }

    let mut main = col().key("shelf-main").grow(1.0).min_w(0.0).gap(0.0);
    if is_first_run {
        main = main.child(composer_preview());
    } else {
        main = main.child(composer_compact(s));
        if show_composer {
            main = main.child(composer_full(
                s,
                rows,
                target.as_deref(),
                has_marble,
                quiet_week,
            ));
            if let Some(note) = &s.first_note {
                main = main.child(first_note_card(note));
            }
        }
        if quiet_week && !s.composer_expanded {
            main = main.child(quiet_line());
        }
    }
    if let Some(undo) = undo_queue(s) {
        main = main.child(undo);
    }
    if visible.is_empty() {
        main = main.child(empty_state(s, query));
    } else {
        let mut boards = row()
            .key("shelf-boards")
            .w_full()
            .mt(14.0)
            .gap(BOARD_GAP)
            .flex_wrap();
        for (i, row_data) in visible.iter().enumerate() {
            boards = boards.child(board_with_width(s, row_data, i, board_w));
        }
        main = main.child(boards);
    }

    page_content(true).child(title_block(s)).child(
        row()
            .key("shelf-columns")
            .w_full()
            .mt(22.0)
            .gap(WIDE_GAP)
            .items_start()
            .child(rail)
            .child(main),
    )
}

// ---- Pieces ----------------------------------------------------------------------

fn checklist(s: &State) -> El {
    let cs = colors();
    if s.ledger.seen.checklist_dismissed {
        return col().key("checklist-hidden");
    }
    let has_person = !s.ledger.people.is_empty();
    let has_marble = s
        .ledger
        .people
        .iter()
        .any(|p| s.ledger.live_count(&p.id) > 0);
    let opened_jar = s.ledger.seen.checklist_opened;
    let all_done = has_person && has_marble && opened_jar;
    let done_count = [has_person, has_marble, opened_jar]
        .iter()
        .filter(|done| **done)
        .count();

    if all_done {
        return row()
            .key("checklist-rail")
            .w_full()
            .mt(12.0)
            .px(16.0)
            .py(10.0)
            .radius(99.0)
            .fill(cs.board)
            .items_center()
            .gap(10.0)
            .role("group")
            .label("All three beginnings done. The shelf is yours.")
            .child(done_mark(true))
            .child(
                text("All three done — the shelf is yours.")
                    .key("checklist-rail-text")
                    .font(theme::body_14())
                    .color(cs.ink_soft)
                    .grow(1.0)
                    .wrap(),
            )
            .child(quiet_text_button(
                "checklist-dismiss",
                "checklist-dismiss",
                "Dismiss the beginnings list",
                "Dismiss",
                |s: &mut State| s.dismiss_checklist(),
            ));
    }

    let open_step = s
        .ledger
        .shelf_rows("", SortKey::Recent)
        .first()
        .map(|r| (r.id.clone(), r.name.clone()));

    let mut card = col()
        .key("checklist-card")
        .w_full()
        .mt(12.0)
        .px(16.0)
        .py(14.0)
        .radius(20.0)
        .fill(cs.board)
        .border(1.0, cs.hairline)
        .box_shadow(theme::shadow_composer())
        .role("group")
        .label(format!("Begin here, {done_count} of 3 done"))
        .child(
            text("Begin here")
                .key("checklist-title")
                .font(theme::display_22())
                .color(cs.ink),
        )
        .child(check_row(
            "checklist-step-add",
            has_person,
            "Add someone to the shelf",
            if has_person {
                "Add someone, done".into()
            } else {
                "Add someone. Focus the name field".into()
            },
            None,
        ))
        .child(check_row(
            "checklist-step-log",
            has_marble,
            "Log a moment with its why",
            if has_marble {
                "Log a moment with its why, done".into()
            } else {
                "Log a moment with its why. Focus the composer".into()
            },
            Some(CheckAction::FocusComposer),
        ));
    if let Some((id, name)) = &open_step {
        let id_open = id.clone();
        let name_open = name.clone();
        card = card.child(
            row()
                .key("checklist-step-open")
                .test_id("checklist-step-open")
                .role("button")
                .label(if opened_jar {
                    "Open the jar and sit with it, done".to_owned()
                } else {
                    format!("Open the jar and sit with it. Open {name_open}'s jar")
                })
                .focusable(true)
                .press_on_return()
                .w_full()
                .items_center()
                .gap(10.0)
                .py(6.0)
                .on_press(move |s: &mut State, tx: &mut rune::Tx| {
                    s.open_room(&id_open, tx);
                })
                .child(done_mark(opened_jar))
                .child(
                    text("Open the jar and sit with it")
                        .font(theme::body_14())
                        .color(if opened_jar {
                            cs.ink_faint
                        } else {
                            cs.ink_soft
                        })
                        .grow(1.0)
                        .wrap(),
                ),
        );
    } else {
        card = card.child(
            row()
                .key("checklist-step-open-waiting")
                .w_full()
                .items_center()
                .gap(10.0)
                .py(6.0)
                .role("group")
                .label("Open the jar, waiting")
                .child(done_mark(false))
                .child(
                    text("Open the jar and sit with it")
                        .font(theme::body_14())
                        .color(cs.ink_soft)
                        .grow(1.0)
                        .wrap(),
                ),
        );
    }
    card.child(
        quiet_text_button(
            "checklist-dismiss",
            "checklist-dismiss",
            "Dismiss the beginnings list",
            "Dismiss",
            |s: &mut State| s.dismiss_checklist(),
        )
        .mt(4.0),
    )
}

enum CheckAction {
    FocusComposer,
}

fn check_row(
    key: &str,
    done: bool,
    tick_text: &str,
    label: String,
    action: Option<CheckAction>,
) -> El {
    let cs = colors();
    let text_color = if done { cs.ink_faint } else { cs.ink_soft };
    let mut row_el = row()
        .key(key)
        .test_id(key)
        .role("button")
        .label(label)
        .focusable(true)
        .press_on_return()
        .w_full()
        .items_center()
        .gap(10.0)
        .py(6.0)
        .child(done_mark(done))
        .child(
            text(tick_text.to_owned())
                .font(theme::body_14())
                .color(text_color)
                .grow(1.0)
                .wrap(),
        );
    match action {
        Some(CheckAction::FocusComposer) => {
            row_el = row_el.on_press(|s: &mut State, tx: &mut rune::Tx| {
                let is_first_run = s.ledger.people.is_empty() && s.search.text.trim().is_empty();
                if !is_first_run {
                    if !s.composer_expanded {
                        s.composer_expanded = true;
                    }
                    tx.focus_when_shown("quick-reason", true);
                }
            });
        }
        None => {
            row_el = row_el.on_press(|_s: &mut State, tx: &mut rune::Tx| {
                tx.focus("add-person-input", true);
            });
        }
    }
    row_el
}

fn done_mark(done: bool) -> El {
    let cs = colors();
    el().key("checklist-mark")
        .size(15.0, 15.0)
        .radius(7.5)
        .fill(if done {
            cs.ink
        } else {
            rune::Color::TRANSPARENT
        })
        .border(1.5, if done { cs.ink } else { cs.empty_ring })
}

fn quiet_text_button<F>(key: &str, test_id: &str, label: &str, text_label: &str, on_press: F) -> El
where
    F: Fn(&mut State) + 'static,
{
    let cs = colors();
    el().key(key)
        .test_id(test_id)
        .role("button")
        .label(label.to_owned())
        .focusable(true)
        .press_on_return()
        .px(6.0)
        .py(8.0)
        .radius(10.0)
        .press_fill(cs.ink_soft.alpha(0.08))
        .on_press(on_press)
        .child(
            text(text_label.to_owned())
                .font(theme::semi_13_5())
                .color(cs.ink_soft),
        )
}

fn composer_preview() -> El {
    let cs = colors();
    col()
        .key("composer-preview")
        .test_id("composer-preview")
        .w_full()
        .mt(18.0)
        .px(16.0)
        .py(16.0)
        .radius(20.0)
        .fill(cs.board)
        .border(1.0, cs.hairline)
        .box_shadow(theme::shadow_composer())
        .role("group")
        .label("Log a moment. First, add someone below — then this composer logs the moment.")
        .child(
            text("Log a moment")
                .key("composer-preview-title")
                .font(theme::display_22())
                .color(cs.ink),
        )
        .child(
            text("First, add someone below — then this composer logs the moment.")
                .key("composer-preview-line")
                .font(theme::body_14())
                .color(cs.ink_soft)
                .mt(8.0)
                .wrap(),
        )
}

fn composer_compact(s: &State) -> El {
    let cs = colors();
    el().key("composer-expand")
        .test_id("composer-expand")
        .role("button")
        .label(if s.composer_expanded {
            "Hide the composer".to_owned()
        } else {
            "Log a moment".to_owned()
        })
        .checked(s.composer_expanded)
        .expanded(s.composer_expanded)
        .focusable(true)
        .press_on_return()
        .self_start()
        .mt(18.0)
        .px(18.0)
        .py(10.0)
        .radius(99.0)
        .fill(cs.board)
        .border(1.0, cs.hairline)
        .hover(cs.ink.alpha(0.04))
        .press_fill(cs.board.alpha(0.75))
        .on_press(|s: &mut State| s.composer_expanded = !s.composer_expanded)
        .child(
            text("Log a moment")
                .font(theme::semi(15.0, 20.0))
                .color(cs.ink),
        )
}

fn quiet_line() -> El {
    let cs = colors();
    text("Quiet this week — the composer above is the way back in.")
        .key("quiet-week")
        .label("Quiet this week")
        .font(theme::body(13.5, 19.0))
        .color(cs.ink_faint)
        .mt(14.0)
        .wrap()
        .align(Align::Center)
        .w_full()
}

fn composer_full(
    s: &State,
    rows: &[PersonRow],
    target: Option<&str>,
    has_marble_any: bool,
    quiet_week: bool,
) -> El {
    let cs = colors();
    let target_row = target.and_then(|id| rows.iter().find(|r| r.id == id));
    let target_name = target_row.map(|r| r.name.clone());

    let mut card = col()
        .key("composer-live")
        .w_full()
        .mt(14.0)
        .px(16.0)
        .py(16.0)
        .radius(20.0)
        .fill(cs.board)
        .border(1.0, cs.hairline)
        .box_shadow(theme::shadow_composer())
        .child(
            text("Log a moment")
                .key("composer-title")
                .font(theme::display_22())
                .color(cs.ink),
        );

    if !rows.is_empty() {
        let mut picks: Vec<&PersonRow> = rows.iter().take(4).collect();
        if let Some(t) = target_row
            && !picks.iter().any(|r| r.id == t.id)
        {
            picks.push(t);
        }
        let mut picker = row()
            .key("quick-picker")
            .w_full()
            .mt(12.0)
            .gap(8.0)
            .flex_wrap();
        for pick in &picks {
            let on = target == Some(pick.id.as_str());
            let id = pick.id.clone();
            let name = pick.name.clone();
            picker = picker.child(
                el().key(format!("quick-pick-{}", pick.id))
                    .test_id(format!("quick-pick-{}", pick.id))
                    .role("button")
                    .label(format!("Log for {}", pick.name))
                    .checked(on)
                    .focusable(true)
                    .press_on_return()
                    .max_w(150.0)
                    .px(14.0)
                    .py(9.0)
                    .radius(99.0)
                    .border(1.5, if on { cs.cherry } else { cs.hairline })
                    .fill(if on {
                        cs.cherry
                    } else {
                        rune::Color::TRANSPARENT
                    })
                    .hover(if on {
                        rune::Color::TRANSPARENT
                    } else {
                        cs.ink.alpha(0.04)
                    })
                    .press_fill(if on {
                        cs.cherry.alpha(0.75)
                    } else {
                        cs.hairline.alpha(0.4)
                    })
                    .on_press(move |s: &mut State| {
                        s.log_person_id = Some(id.clone());
                        s.log_hint = None;
                    })
                    .child(
                        text(name)
                            .font(theme::semi_14())
                            .color(if on { cs.cream } else { cs.ink_soft })
                            .truncate(),
                    ),
            );
        }
        if rows.len() > picks.len() {
            let count = rows.len();
            picker = picker.child(
                el().key("quick-pick-overflow")
                    .test_id("quick-pick-overflow")
                    .role("button")
                    .label(format!("All {count} jars — focus search to find a jar"))
                    .description("Focuses the jar search")
                    .focusable(true)
                    .press_on_return()
                    .px(6.0)
                    .py(8.0)
                    .radius(10.0)
                    .press_fill(cs.ink_soft.alpha(0.08))
                    .on_press(|s: &mut State, tx: &mut rune::Tx| {
                        let _ = s;
                        tx.focus("search-person-input", true);
                    })
                    .child(text("All jars…").font(theme::semi_14()).color(cs.ink_soft)),
            );
        }
        card = card.child(picker);
    }

    let placeholder = match &target_name {
        Some(name) => format!("What happened with {name}?"),
        None => "What happened?".to_owned(),
    };
    card = card.child(
        components::field_base(
            &s.log_reason,
            "quick-reason",
            "What happened?",
            Some("A few words about the moment"),
            &placeholder,
            cs.ground,
            theme::body_16(),
        )
        .mt(12.0)
        .w_full()
        .on_edit(|s: &mut State| &mut s.log_reason)
        .on_input_change(|s: &mut State, _tx: &mut rune::Tx| {
            s.log_hint = None;
        }),
    );

    card = card.child(components::field_label("BRAVING tag"));
    if s.log_tag.is_empty() && !has_marble_any {
        card = card.child(
            text(BRAVING_GUIDE)
                .key("quick-guide")
                .font(theme::body_13())
                .color(cs.ink_soft)
                .mb(8.0)
                .wrap(),
        );
    }
    card = card.child(components::tag_field(
        s,
        TagTarget::Quick,
        &s.log_tag,
        s.log_carried,
        "quick-tag-",
    ));
    card = card.child(meanings_toggle(
        "quick-meanings-toggle",
        "quick-meanings",
        s.meanings_open_shelf,
        |s: &mut State| s.meanings_open_shelf = !s.meanings_open_shelf,
    ));

    let remove_btn = el()
        .key("quick-remove")
        .test_id("quick-remove")
        .role("button")
        .label("Log a broken promise")
        .focusable(true)
        .press_on_return()
        .grow(1.0)
        .py(15.0)
        .center()
        .radius(14.0)
        .fill(rune::Color::TRANSPARENT)
        .border(1.5, cs.hairline)
        .press_fill(cs.hairline.alpha(0.4))
        .on_press(|s: &mut State, tx: &mut rune::Tx| s.quick_log(-1, tx))
        .child(
            text("− Broke one")
                .font(theme::bold_16())
                .color(cs.ink_soft),
        );
    let add_btn = el()
        .key("quick-add")
        .test_id("quick-add")
        .role("button")
        .label("Log a kept promise")
        .focusable(true)
        .press_on_return()
        .grow(1.0)
        .py(15.0)
        .center()
        .radius(14.0)
        .fill(cs.cherry)
        .press_fill(cs.cherry.alpha(0.75))
        .on_press(|s: &mut State, tx: &mut rune::Tx| s.quick_log(1, tx))
        .child(text("+ Kept one").font(theme::bold_16()).color(cs.cream));
    card = card.child(
        row()
            .key("quick-actions")
            .w_full()
            .mt(12.0)
            .gap(10.0)
            .child(remove_btn)
            .child(add_btn),
    );

    let confirm_visible = format!(
        "For {} · {}",
        target_name
            .as_deref()
            .unwrap_or("no jar yet — pick one above"),
        if s.log_tag.is_empty() {
            "no tag yet".to_owned()
        } else if s.log_carried {
            format!("{} · last time", s.log_tag)
        } else {
            s.log_tag.clone()
        }
    );
    let confirm_label = match &target_name {
        Some(name) => format!(
            "Logging for {name} with tag {}{}",
            if s.log_tag.is_empty() {
                "none"
            } else {
                &s.log_tag
            },
            if s.log_carried && !s.log_tag.is_empty() {
                ", carried from last time"
            } else {
                ""
            }
        ),
        None => "No jar chosen yet — pick one above".to_owned(),
    };
    card = card.child(
        text(confirm_visible)
            .key("log-confirm")
            .test_id("log-confirm")
            .label(confirm_label)
            .font(theme::semi_13())
            .color(cs.ink_soft)
            .mt(10.0)
            .wrap(),
    );
    if let Some(hint) = s.log_hint {
        card = card.child(
            text(hint)
                .key("quick-hint")
                .test_id("quick-hint")
                .role("alert")
                .font(theme::body_13())
                .color(cs.honey)
                .mt(10.0)
                .wrap(),
        );
    }
    if quiet_week {
        card = card.child(
            text("Quiet this week — the composer above is the way back in.")
                .key("quiet-week-inline")
                .label("Quiet this week")
                .font(theme::body(13.5, 19.0))
                .color(cs.ink_faint)
                .mt(14.0)
                .wrap()
                .align(Align::Center)
                .w_full(),
        );
    }
    card
}

fn meanings_toggle(toggle_key: &str, body_key: &str, open: bool, on_press: fn(&mut State)) -> El {
    let cs = colors();
    let mut col_el = col()
        .key(format!("{toggle_key}-wrap"))
        .w_full()
        .items_start();
    col_el = col_el.child(
        el().key(toggle_key)
            .test_id(toggle_key)
            .role("button")
            .label(if open {
                "Hide what the seven mean".to_owned()
            } else {
                "What do the seven mean?".to_owned()
            })
            .expanded(open)
            .focusable(true)
            .press_on_return()
            .self_start()
            .px(6.0)
            .py(8.0)
            .radius(10.0)
            .press_fill(cs.ink_soft.alpha(0.08))
            .on_press(on_press)
            .child(
                text(if open {
                    "Hide the seven meanings"
                } else {
                    "What do the seven mean?"
                })
                .font(theme::semi_14())
                .color(cs.ink_soft),
            ),
    );
    if open {
        col_el = col_el.child(components::meanings_body(body_key));
    }
    col_el
}

fn first_note_card(note: &crate::app::FirstNote) -> El {
    let cs = colors();
    let id = note.id.clone();
    let name = note.name.clone();
    col()
        .key("first-note")
        .w_full()
        .mt(14.0)
        .px(16.0)
        .py(16.0)
        .radius(20.0)
        .fill(cs.board)
        .border(1.0, cs.hairline)
        .role("group")
        .label(format!("First marble in {}'s jar", note.name))
        .child(
            text(format!(
                "First marble in {name}’s jar — open it to see the dots answer how you’re doing."
            ))
            .key("first-note-text")
            .font(theme::body_14())
            .color(cs.ink_soft)
            .wrap(),
        )
        .child(
            row()
                .key("first-note-actions")
                .w_full()
                .mt(12.0)
                .gap(10.0)
                .items_center()
                .child(
                    el().key("first-note-open")
                        .test_id("first-note-open")
                        .role("button")
                        .label(format!("Open {name}'s jar"))
                        .focusable(true)
                        .press_on_return()
                        .px(22.0)
                        .py(12.0)
                        .radius(14.0)
                        .fill(cs.ink)
                        .press_fill(cs.ink.alpha(0.75))
                        .on_press(move |s: &mut State, tx: &mut rune::Tx| {
                            s.first_note = None;
                            s.open_room(&id, tx);
                        })
                        .child(text("Open the jar").font(theme::bold_15()).color(cs.ground)),
                )
                .child(quiet_text_button(
                    "first-note-dismiss",
                    "first-note-dismiss",
                    "Dismiss",
                    "Dismiss",
                    |s: &mut State| s.first_note = None,
                )),
        )
}

fn undo_queue(s: &State) -> Option<El> {
    if s.pending_jars.is_empty() {
        return None;
    }
    let cs = colors();
    let single = s.pending_jars.len() == 1;
    let mut list = col()
        .key("remove-undo")
        .test_id("remove-undo")
        .w_full()
        .gap(8.0)
        .mt(8.0);
    for p in &s.pending_jars {
        let id = p.id.clone();
        let name = p.name.clone();
        let secs = p.secs_left;
        let countdown_tid = if single {
            "remove-undo-countdown".to_owned()
        } else {
            format!("remove-undo-countdown-{}", p.id)
        };
        let button_tid = if single {
            "remove-undo-button".to_owned()
        } else {
            format!("remove-undo-button-{}", p.id)
        };
        let button_key = button_tid.clone();
        let row_tid = if single {
            None
        } else {
            Some(format!("remove-undo-{}", p.id))
        };
        let frac = f32::from(secs) / f32::from(crate::model::UNDO_SECONDS);
        let mut row_el = col()
            .key(format!("undo-jar-{}", p.id))
            .test_id(row_tid.unwrap_or_else(|| "remove-undo-row".into()))
            .w_full()
            .px(14.0)
            .py(8.0)
            .radius(14.0)
            .fill(cs.board)
            .border(1.0, cs.hairline)
            .role("alert")
            .label(format!(
                "{name} is leaving the shelf. Undo is available for {secs} more seconds."
            ));
        row_el = row_el.child(
            row()
                .key("undo-line")
                .w_full()
                .items_center()
                .gap(6.0)
                .child(
                    text(format!("Leaving the shelf — {name} · "))
                        .font(theme::body(13.5, 19.0))
                        .color(cs.ink_soft)
                        .truncate()
                        .grow(1.0),
                )
                .child(
                    text(format!("Undo within {secs}s"))
                        .key("undo-countdown")
                        .test_id(countdown_tid)
                        .font(theme::semi_13_5())
                        .color(cs.ink_soft),
                )
                .child(
                    el().key(button_key)
                        .test_id(button_tid)
                        .role("button")
                        .label(format!("Undo removing {name}"))
                        .focusable(true)
                        .press_on_return()
                        .px(6.0)
                        .py(8.0)
                        .radius(10.0)
                        .press_fill(cs.ink.alpha(0.06))
                        .on_press(move |s: &mut State, tx: &mut rune::Tx| {
                            s.undo_remove_person(&id, tx);
                        })
                        .child(text("Undo").font(theme::semi_13_5()).color(cs.ink)),
                ),
        );
        row_el = row_el.child(
            row()
                .key("undo-track")
                .w_full()
                .h(2.0)
                .mt(8.0)
                .radius(99.0)
                .fill(cs.empty_ring)
                .clip_rounded(99.0)
                .child(
                    el().key("undo-track-filled")
                        .h(2.0)
                        .grow(frac)
                        .fill(cs.ink_faint),
                )
                .child(
                    el().key("undo-track-rest")
                        .h(2.0)
                        .grow(1.0 - frac)
                        .fill(rune::Color::TRANSPARENT),
                ),
        );
        list = list.child(row_el);
    }
    Some(list)
}

fn add_row(s: &State) -> El {
    let cs = colors();
    let field = components::field_base(
        &s.add_name,
        "add-person-input",
        "Person name",
        Some("Type a name, then press Add"),
        "Add someone… e.g. Maya",
        cs.ground,
        theme::body_16(),
    )
    .grow(1.0)
    .min_w(0.0)
    .on_edit(|s: &mut State| &mut s.add_name)
    .on_submit(|s: &mut State, tx: &mut rune::Tx| {
        if s.add_person_action().is_some() {
            tx.announce("Added to the shelf", rune::LiveRegion::Polite);
        }
    });
    let button = el()
        .key("add-person-button")
        .test_id("add-person-button")
        .role("button")
        .label("Add person")
        .focusable(true)
        .press_on_return()
        .px(22.0)
        .py(14.0)
        .radius(14.0)
        .fill(cs.cherry)
        .press_fill(cs.cherry.alpha(0.75))
        .on_press(|s: &mut State, tx: &mut rune::Tx| {
            if s.add_person_action().is_some() {
                tx.announce("Added to the shelf", rune::LiveRegion::Polite);
            }
        })
        .child(text("Add").font(theme::bold_15()).color(cs.cream));
    row()
        .key("add-person-row")
        .w_full()
        .items_center()
        .gap(8.0)
        .child(field)
        .child(button)
}

fn search_field(s: &State) -> El {
    let cs = colors();
    components::field_base(
        &s.search,
        "search-person-input",
        "Search jars by name",
        Some("Filters the shelf as you type"),
        "Search jars…",
        cs.ground,
        theme::body_16(),
    )
    .w_full()
    .on_edit(|s: &mut State| &mut s.search)
    .on_input_change(|s: &mut State, _tx: &mut rune::Tx| s.sync_shelf_target())
}

fn sort_row(s: &State) -> El {
    let cs = colors();
    let mut row_el = row()
        .key("sort-row")
        .w_full()
        .mt(10.0)
        .mb(14.0)
        .gap(8.0)
        .flex_wrap();
    for key in SortKey::ALL {
        let on = s.sort == key;
        row_el = row_el.child(
            el().key(format!("sort-{}", key.id_suffix()))
                .test_id(format!("sort-{}", key.id_suffix()))
                .role("button")
                .label(key.label().to_owned())
                .checked(on)
                .focusable(true)
                .press_on_return()
                .px(15.0)
                .py(9.0)
                .radius(99.0)
                .border(1.5, if on { cs.ink } else { cs.hairline })
                .fill(if on { cs.ink } else { rune::Color::TRANSPARENT })
                .hover(if on {
                    rune::Color::TRANSPARENT
                } else {
                    cs.ink.alpha(0.04)
                })
                .press_fill(if on {
                    cs.ink.alpha(0.75)
                } else {
                    cs.hairline.alpha(0.4)
                })
                .on_press(move |s: &mut State| {
                    s.sort = key;
                    s.sync_shelf_target();
                })
                .child(text(key.short()).font(theme::semi_13_5()).color(if on {
                    cs.ground
                } else {
                    cs.ink_soft
                })),
        );
    }
    row_el
}

fn week_ribbon(s: &State, fresh: &[FreshSlip], now: i64) -> El {
    let cs = colors();
    let shown = if s.week_expanded {
        fresh.len()
    } else {
        fresh.len().min(3)
    };
    let mut card = col()
        .key("week-card")
        .w_full()
        .px(16.0)
        .py(16.0)
        .radius(20.0)
        .fill(cs.board)
        .border(1.0, cs.hairline)
        .box_shadow(theme::shadow_board())
        .child(
            text("This week on the shelf")
                .key("week-title")
                .font(theme::display_22())
                .color(cs.ink)
                .mb(10.0)
                .wrap(),
        );
    for (i, slip) in fresh.iter().take(shown).enumerate() {
        let tag_text = slip.marble.braving_tag.trim();
        let tag_display = if tag_text.is_empty() {
            "untagged"
        } else {
            tag_text
        };
        let meta = format!(
            "{} · {} · {}",
            slip.name,
            tag_display,
            day_label_shelf(slip.marble.ts, now)
        );
        card = card.child(
            col()
                .key(format!("week-slip-wrap-{}-{i}", slip.marble.id))
                .w_full()
                .mb(10.0)
                .child(components::slip(
                    format!("week-slip-{}", slip.marble.id),
                    &slip.marble.reason,
                    if slip.marble.delta > 0 {
                        "Marble added"
                    } else {
                        "Marble removed"
                    },
                    theme::tag_hue(tag_text),
                    slip.marble.delta < 0,
                    &meta,
                )),
        );
    }
    if fresh.len() > 3 {
        card = card.child(
            el().key("week-toggle")
                .test_id("week-toggle")
                .role("button")
                .label(if s.week_expanded {
                    "Show less".to_owned()
                } else {
                    "Show the week".to_owned()
                })
                .expanded(s.week_expanded)
                .focusable(true)
                .press_on_return()
                .self_start()
                .px(6.0)
                .py(8.0)
                .mt(2.0)
                .radius(10.0)
                .press_fill(cs.ink_soft.alpha(0.08))
                .on_press(|s: &mut State| s.week_expanded = !s.week_expanded)
                .child(
                    text(if s.week_expanded {
                        "Show less"
                    } else {
                        "Show the week"
                    })
                    .font(theme::semi_14())
                    .color(cs.ink_soft),
                ),
        );
    }
    card
}

fn empty_state(s: &State, query: &str) -> El {
    let cs = colors();
    let message = if !query.is_empty() {
        format!("No jars match “{query}”. Try another name.")
    } else if !s.ledger.people.is_empty() {
        "Every jar is waiting just off the shelf — Undo is above.".to_owned()
    } else {
        "The shelf is bare. Start a jar with a name — the first marble is a small kept promise away."
            .to_owned()
    };
    text(message)
        .key("empty-state")
        .test_id("empty-state")
        .font(theme::body_14())
        .color(cs.ink_faint)
        .mt(26.0)
        .align(Align::Center)
        .wrap()
        .w_full()
}

// ---- Shelf board -----------------------------------------------------------------

fn board(s: &State, row_data: &PersonRow, index: usize) -> El {
    board_with_width(s, row_data, index, 0.0)
}

fn board_with_width(s: &State, row_data: &PersonRow, index: usize, width: f32) -> El {
    let cs = colors();
    let id = row_data.id.clone();
    let name = row_data.name.clone();
    let count = row_data.count;
    let pct = crate::model::display_pct(count);
    let hues: Vec<rune::Color> = s
        .ledger
        .live_hues(&id, count)
        .iter()
        .map(|tag| theme::tag_hue(tag))
        .collect();

    let editing = s.editing_person_id.as_deref() == Some(id.as_str());
    let confirming = s.confirming_remove_id.as_deref() == Some(id.as_str());
    let error = s
        .card_error
        .as_ref()
        .filter(|(err_id, _)| err_id == &id)
        .map(|(_, msg)| *msg);

    let mut outer = col()
        .key(format!("shelf-board-{id}"))
        .w(if width > 0.0 { width } else { 100.0 })
        .fill(cs.shelf_edge)
        .radius(20.0)
        .clip_rounded(20.0)
        .box_shadow(theme::shadow_board())
        .mb(14.0)
        .transition(Transition::offset(0.0, 8.0).combined(Transition::opacity()))
        .enter_delay((index.min(6) as f32) * 0.06);
    if width <= 0.0 {
        outer = outer.w_full();
    }

    let mut face = col()
        .key("board-face")
        .w_full()
        .fill(cs.board)
        .radius(20.0)
        .border(1.0, cs.hairline)
        .px(18.0)
        .pt(18.0)
        .pb(18.0)
        .mb(5.0);

    if editing {
        let id_save = id.clone();
        let id_save_button = id.clone();
        let id_cancel = id.clone();
        let field = components::field_base(
            &s.rename_draft,
            "rename-person-input",
            &format!("Rename {name}"),
            Some("Edit the name, then press Save"),
            &name,
            cs.ground,
            theme::body_16(),
        )
        .mt(12.0)
        .w_full()
        .on_edit(|s: &mut State| &mut s.rename_draft)
        .on_submit(move |s: &mut State, _tx: &mut rune::Tx| s.save_rename(&id_save));
        let save_btn = el()
            .key("rename-save-button")
            .test_id("rename-save-button")
            .role("button")
            .label(format!("Save new name for {name}"))
            .focusable(true)
            .press_on_return()
            .px(20.0)
            .py(10.0)
            .radius(14.0)
            .fill(cs.cherry)
            .press_fill(cs.cherry.alpha(0.75))
            .on_press(move |s: &mut State| s.save_rename(&id_save_button))
            .child(text("Save").font(theme::bold_15()).color(cs.cream));
        let cancel_btn = quiet_text_button(
            "rename-cancel-button",
            "rename-cancel-button",
            &format!("Cancel renaming {name}"),
            "Cancel",
            move |s: &mut State| {
                let _ = &id_cancel;
                s.cancel_rename();
            },
        );
        face = face.child(field).child(
            row()
                .key("rename-actions")
                .w_full()
                .mt(12.0)
                .gap(12.0)
                .items_center()
                .child(save_btn)
                .child(cancel_btn),
        );
    } else {
        let id_open = id.clone();
        let body = col()
            .key(format!("person-row-{id}"))
            .test_id("person-row")
            .role("button")
            .label(format!("{name}, {count} of {JAR_CAPACITY} marbles"))
            .focusable(true)
            .press_on_return()
            .w_full()
            .on_press(move |s: &mut State, tx: &mut rune::Tx| s.open_room(&id_open, tx))
            .child(
                text(name.clone())
                    .key("board-name")
                    .font(theme::display_30())
                    .color(cs.ink)
                    .truncate(),
            )
            .child(
                text(format!("{count} of {JAR_CAPACITY} · {pct}%"))
                    .key("jar-count")
                    .test_id("jar-count")
                    .font(theme::semi_13_5())
                    .color(cs.ink_soft)
                    .mt(2.0),
            )
            .child(
                col()
                    .key("board-dots")
                    .w_full()
                    .mt(12.0)
                    .child(components::marble_dots(
                        &format!("shelf-{id}"),
                        count,
                        &hues,
                        15.0,
                        false,
                        None,
                    )),
            );
        face = face.child(body);

        if confirming {
            let id_confirm = id.clone();
            let id_keep = id.clone();
            let confirm_box = col()
                .key("remove-confirm-box")
                .w_full()
                .mt(12.0)
                .px(12.0)
                .py(12.0)
                .radius(14.0)
                .fill(cs.ground)
                .border(1.0, cs.hairline)
                .child(
                    text(remove_confirm_copy(&name, count))
                        .key("remove-confirm-copy")
                        .font(theme::body(13.5, 19.0))
                        .color(cs.ink_soft)
                        .wrap(),
                )
                .child(
                    row()
                        .key("remove-confirm-actions")
                        .w_full()
                        .mt(10.0)
                        .gap(10.0)
                        .items_center()
                        .child(
                            el().key("remove-confirm")
                                .test_id("remove-confirm")
                                .role("button")
                                .label(format!("Confirm removing {name}"))
                                .focusable(true)
                                .press_on_return()
                                .px(20.0)
                                .py(10.0)
                                .radius(14.0)
                                .fill(cs.cherry_deep)
                                .press_fill(cs.cherry_deep.alpha(0.75))
                                .on_press(move |s: &mut State, tx: &mut rune::Tx| {
                                    s.confirm_remove_person(&id_confirm, tx);
                                })
                                .child(text("Remove").font(theme::bold_15()).color(cs.cream)),
                        )
                        .child(quiet_text_button(
                            "remove-cancel",
                            "remove-cancel",
                            &format!("Cancel removing {name}"),
                            "Keep",
                            move |s: &mut State| {
                                let _ = &id_keep;
                                s.confirming_remove_id = None;
                            },
                        )),
                );
            face = face.child(confirm_box);
        } else {
            let id_rename = id.clone();
            let id_remove = id.clone();
            let actions = row()
                .key("board-actions")
                .w_full()
                .mt(12.0)
                .gap(14.0)
                .items_center()
                .child(quiet_text_button(
                    "rename-person-button",
                    "rename-person-button",
                    &format!("Rename {name}"),
                    "Rename",
                    move |s: &mut State| s.start_rename(&id_rename),
                ))
                .child(quiet_text_button(
                    "remove-person-button",
                    "remove-person-button",
                    &format!("Remove {name}"),
                    "Remove",
                    move |s: &mut State| {
                        s.confirming_remove_id = Some(id_remove.clone());
                        s.card_error = None;
                    },
                ));
            face = face.child(actions);
        }
    }

    if let Some(message) = error {
        face = face.child(
            text(message)
                .key("card-error")
                .test_id("card-error")
                .role("alert")
                .font(theme::body_13())
                .color(cs.honey)
                .mt(8.0)
                .wrap(),
        );
    }

    outer = outer.child(face);
    outer
}
