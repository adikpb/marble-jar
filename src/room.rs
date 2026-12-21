//! Jar room: one person's trust in lamplight. Shared by narrow (mobile/web)
//! and wide (desktop) compositions.

use rune::{Align, Color, El, ScrollSpec, Transition, col, el, row, text};

use crate::app::{State, TagTarget};
use crate::braving::BRAVING_GUIDE;
use crate::components;
use crate::dates::{day_label_room, now_ms, start_of_week, trend_bar_date, week_label};
use crate::model::{
    Chapter, DEFAULT_TREND_WEEKS, JAR_CAPACITY, Marble, Person, TREND_WEEKS_SHOWN, TagBreakdownRow,
    WeekPoint, chapter_banner_copy, display_pct, vessel_hint,
};
use crate::theme::{self, colors};

const WIDE_BREAKPOINT: f32 = 960.0;
const WIDE_STAGE_W: f32 = 360.0;
const WIDE_GAP: f32 = 28.0;
const WIDE_MAX: f32 = 1320.0;

pub fn view(s: &State, person_id: &str, window_width: f32) -> El {
    let wide = window_width >= WIDE_BREAKPOINT;
    let max_w = if wide { WIDE_MAX } else { 880.0 };
    let pad_x = if wide { 32.0 } else { 20.0 };

    let header = col()
        .key("jar-header-wrap")
        .w_full()
        .px(pad_x)
        .pt(8.0)
        .pb(2.0)
        .child(
            row()
                .key("jar-header")
                .w_full()
                .max_w(max_w)
                .self_center()
                .items_center()
                .gap(4.0)
                .role("group")
                .label("Jar")
                .child(back_button())
                .child(
                    text("Jar")
                        .key("jar-header-title")
                        .font(theme::display_19())
                        .color(colors().ink)
                        .role("heading")
                        .level(2),
                ),
        );

    let now = now_ms();
    let body = match s.ledger.person(person_id) {
        None => missing_block(),
        Some(person) => {
            let (chapters, live, selected, viewing_past) = chapter_context(s, person_id);
            let selected_id = selected.map(|c| c.id.as_str());
            let (count, pct) = s.ledger.jar_stats(person_id, selected_id);
            let jar_pct = display_pct(count);
            let _ = pct;

            let mut marbles =
                s.ledger
                    .list_marbles(person_id, selected_id, Some(s.room.page_limit + 1), 0);
            let has_more = marbles.len() > s.room.page_limit;
            marbles.truncate(s.room.page_limit);

            let trend = s.ledger.weekly_trend(person_id, DEFAULT_TREND_WEEKS, now);
            let breakdown = s.ledger.tag_breakdown(person_id, selected_id);
            let split_rows = s.ledger.split_rows(person_id, selected_id);
            let has_tagged_marble = marbles.iter().any(|m| !m.braving_tag.trim().is_empty())
                || breakdown.iter().any(|r| r.added + r.removed > 0);

            let mut glass: Vec<Color> = marbles
                .iter()
                .rev()
                .map(|m| theme::tag_hue(&m.braving_tag))
                .collect();
            while (glass.len() as i64) < count {
                glass.insert(0, colors().honey);
            }
            let vessel_hues: Vec<Color> = glass.into_iter().rev().collect();

            let first_in_active = s
                .room
                .just_logged
                .as_deref()
                .is_some_and(|id| marbles.len() == 1 && marbles[0].id == id);

            let tip = !viewing_past && marbles.is_empty() && !s.ledger.seen.jar_tip_dismissed;

            let stage = stage_block(
                s,
                person,
                count,
                jar_pct,
                viewing_past,
                wide,
                &vessel_hues,
                &chapters,
                live,
                selected,
            );
            let trend_el = trend_block(&trend, &split_rows, now);
            let composer = if viewing_past {
                None
            } else {
                Some(log_composer(s, person, has_tagged_marble))
            };
            let history = history_block(
                s,
                person,
                &marbles,
                has_more,
                viewing_past,
                first_in_active,
                now,
            );

            let content = if wide {
                let mut right = col().key("room-stream").grow(1.0).min_w(0.0);
                right = right.child(trend_el);
                if tip {
                    right = right.child(jar_tip_card());
                }
                if let Some(composer) = composer {
                    right = right.child(composer);
                }
                right = right.child(history);
                page_content_wide(wide, pad_x, max_w).child(
                    row()
                        .key("room-columns")
                        .w_full()
                        .gap(WIDE_GAP)
                        .items_start()
                        .child(stage)
                        .child(right),
                )
            } else {
                let mut content = page_content_wide(false, pad_x, max_w).child(stage);
                content = content.child(trend_el);
                if tip {
                    content = content.child(jar_tip_card());
                }
                if let Some(composer) = composer {
                    content = content.child(composer);
                }
                content.child(history)
            };
            content
        }
    };

    let scroll = col()
        .key("room-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(body);

    col()
        .key("room-root")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(header)
        .child(scroll)
}

fn page_content_wide(wide: bool, pad_x: f32, max_w: f32) -> El {
    let cs = colors();
    let pt = if wide { 14.0 } else { 8.0 };
    col()
        .key("room-content")
        .w_full()
        .max_w(max_w)
        .self_center()
        .px(pad_x)
        .pt(pt)
        .pb(56.0)
        .fill(cs.ground)
}

fn back_button() -> El {
    let cs = colors();
    el().key("jar-back")
        .test_id("jar-back")
        .role("button")
        .label("Back to jars")
        .focusable(true)
        .press_on_return()
        .px(6.0)
        .py(4.0)
        .radius(10.0)
        .press_fill(cs.ink.alpha(0.06))
        .on_press(|s: &mut State, tx: &mut rune::Tx| s.go_back_to_shelf(tx))
        .child(text("‹").font(theme::body(34.0, 34.0)).color(cs.ink))
}

fn missing_block() -> El {
    let cs = colors();
    let pad_x = 20.0;
    let mut content = col()
        .key("missing-content")
        .w_full()
        .max_w(880.0)
        .self_center()
        .px(pad_x)
        .pt(8.0)
        .pb(56.0);
    content = content
        .child(
            text("No jar here")
                .key("missing-title")
                .font(theme::display_20())
                .color(cs.ink)
                .role("heading")
                .level(1)
                .mt(8.0),
        )
        .child(
            text("This jar isn't on the shelf. It may have been removed — the shelf still holds the rest.")
                .key("missing-body")
                .font(theme::body_14())
                .color(cs.ink_soft)
                .mt(10.0)
                .wrap(),
        )
        .child(
            el()
                .key("missing-back")
                .test_id("missing-back")
                .role("button")
                .label("Back to jars")
                .focusable(true)
                .press_on_return()
                .self_start()
                .mt(14.0)
                .px(6.0)
                .py(8.0)
                .radius(10.0)
                .press_fill(cs.ink.alpha(0.06))
                .on_press(|s: &mut State, tx: &mut rune::Tx| s.go_back_to_shelf(tx))
                .child(
                    text("‹ Back to jars")
                        .font(theme::semi(15.0, 20.0))
                        .color(cs.ink),
                ),
        );
    content
}

fn chapter_context<'a>(
    s: &'a State,
    person_id: &str,
) -> (
    Vec<&'a Chapter>,
    Option<&'a Chapter>,
    Option<&'a Chapter>,
    bool,
) {
    let chapters = s.ledger.chapters_for(person_id);
    let live = s.ledger.live_chapter(person_id);
    let selected = s
        .room
        .selected_chapter_id
        .as_deref()
        .and_then(|id| chapters.iter().find(|c| c.id == id).copied())
        .or(live);
    let viewing_past = matches!((selected, live), (Some(sel), Some(live)) if sel.id != live.id);
    (chapters, live, selected, viewing_past)
}

fn stage_block(
    s: &State,
    person: &Person,
    count: i64,
    jar_pct: i32,
    viewing_past: bool,
    wide: bool,
    vessel_hues: &[Color],
    chapters: &[&Chapter],
    live: Option<&Chapter>,
    selected: Option<&Chapter>,
) -> El {
    let cs = colors();
    let mut stage = col().key("room-stage").shrink().gap(0.0);
    stage = if wide {
        stage.w(WIDE_STAGE_W)
    } else {
        stage.w_full()
    };
    stage = stage
        .child(
            text(person.name.clone())
                .key("jar-name")
                .font(theme::display_44())
                .color(cs.ink)
                .role("heading")
                .level(1)
                .wrap(),
        )
        .child(
            text(format!("{count} of {JAR_CAPACITY} marbles · {jar_pct}%"))
                .key("jar-count")
                .test_id("jar-count")
                .label(format!("{count} of {JAR_CAPACITY} marbles"))
                .font(theme::semi(14.5, 20.0))
                .color(cs.ink_soft)
                .mt(4.0),
        );

    if !viewing_past {
        stage = stage.child(
            el().key("jump-to-composer")
                .test_id("jump-to-composer")
                .role("button")
                .label("Log a moment. Jump to the composer.")
                .description("Moves focus to the log form below")
                .focusable(true)
                .press_on_return()
                .self_start()
                .mt(12.0)
                .px(18.0)
                .py(12.0)
                .radius(99.0)
                .fill(cs.board)
                .border(1.0, cs.hairline)
                .hover(cs.ink.alpha(0.04))
                .press_fill(cs.board.alpha(0.75))
                .on_press(|_s: &mut State, tx: &mut rune::Tx| {
                    tx.focus("marble-reason", true);
                    tx.scroll_into_view("marble-reason");
                })
                .child(
                    text("Log a moment")
                        .font(theme::semi(15.0, 20.0))
                        .color(cs.ink),
                ),
        );
    }

    // Vessel
    let vessel = col()
        .key("vessel")
        .w(208.0)
        .radius(26.0)
        .border(3.0, cs.ink)
        .fill(cs.ink.alpha(0.05))
        .clip_rounded(26.0)
        .box_shadow(theme::shadow_vessel())
        .pt(0.0)
        .px(16.0)
        .pb(16.0)
        .role("img")
        .label(format!("Jar {jar_pct} percent full"))
        .child(
            el().key("vessel-neck")
                .self_center()
                .w(120.0)
                .h(12.0)
                .mb(14.0)
                .border(3.0, cs.ink)
                .corners([0.0, 0.0, 10.0, 10.0])
                .fill(Color::TRANSPARENT),
        )
        .child(
            col()
                .key("vessel-dots")
                .w_full()
                .min_h(120.0)
                .justify_end()
                .child(components::marble_dots(
                    "vessel",
                    count,
                    vessel_hues,
                    21.0,
                    true,
                    None,
                )),
        );

    let hint_text = vessel_hint(count);
    stage = stage.child(
        col()
            .key("vessel-wrap")
            .w_full()
            .items_center()
            .my(20.0)
            .child(vessel)
            .child(
                text(hint_text)
                    .key("vessel-hint")
                    .font(theme::body(13.5, 19.0))
                    .color(cs.ink_soft)
                    .mt(12.0)
                    .max_w(300.0)
                    .wrap()
                    .align(Align::Center),
            ),
    );

    // Chapters
    if let Some(sel) = selected {
        let mut chapters_col = col().key("chapters").w_full().child(
            text(format!(
                "Jar no. {} · {}",
                sel.index + 1,
                if viewing_past { "closed" } else { "collecting" }
            ))
            .key("chapter-line")
            .font(theme::display_22())
            .color(cs.ink)
            .wrap(),
        );
        if chapters.len() > 1 {
            let mut strip = row().key("chapter-strip-row").gap(8.0).py(10.0).pr(20.0);
            for c in chapters {
                let active = sel.id == c.id;
                let is_live = live.is_some_and(|l| l.id == c.id);
                let cid = c.id.clone();
                let label = if is_live {
                    format!("View live jar number {}", c.index + 1)
                } else {
                    format!(
                        "Revisit jar number {}, closed with {} marbles",
                        c.index + 1,
                        c.final_count
                    )
                };
                let pill_text = if is_live {
                    format!("No. {} · live", c.index + 1)
                } else {
                    format!("No. {} · {}", c.index + 1, c.final_count)
                };
                strip = strip.child(
                    el().key(format!("chapter-{}", c.index + 1))
                        .test_id(format!("chapter-{}", c.index + 1))
                        .role("button")
                        .label(label)
                        .checked(active)
                        .focusable(true)
                        .press_on_return()
                        .px(16.0)
                        .py(11.0)
                        .radius(99.0)
                        .border(1.5, if active { cs.ink } else { cs.hairline })
                        .fill(if active { cs.ink } else { Color::TRANSPARENT })
                        .hover(if active {
                            Color::TRANSPARENT
                        } else {
                            cs.ink.alpha(0.04)
                        })
                        .press_fill(if active {
                            cs.ink.alpha(0.75)
                        } else {
                            cs.hairline.alpha(0.4)
                        })
                        .on_press(move |s: &mut State| s.select_chapter(&cid))
                        .child(
                            text(pill_text)
                                .font(theme::semi_13_5())
                                .color(if active { cs.ground } else { cs.ink_soft })
                                .single_line(),
                        ),
                );
            }
            chapters_col =
                chapters_col.child(row().key("chapter-scroll").w_full().scroll_x().child(strip));
        }
        if viewing_past {
            chapters_col = chapters_col.child(
                col()
                    .key("chapter-banner")
                    .test_id("chapter-banner")
                    .w_full()
                    .mb(4.0)
                    .px(14.0)
                    .py(12.0)
                    .radius(14.0)
                    .fill(cs.board)
                    .border(1.0, cs.hairline)
                    .role("group")
                    .label(format!(
                        "Jar number {} is closed. Revisiting for reflection only.",
                        sel.index + 1
                    ))
                    .child(
                        text(chapter_banner_copy(sel.index, sel.final_count))
                            .font(theme::body_14())
                            .color(cs.ink_soft)
                            .wrap(),
                    ),
            );
        }
        stage = stage.child(chapters_col);
    }
    let _ = s;
    stage
}

fn trend_block(trend: &[WeekPoint], split_rows: &[TagBreakdownRow], now: i64) -> El {
    let cs = colors();
    let start = trend.len().saturating_sub(TREND_WEEKS_SHOWN);
    let bars: Vec<WeekPoint> = trend[start..].to_vec();
    let active_weeks = bars.iter().filter(|w| w.count != 0).count();
    let show_bars = active_weeks >= 2;
    let max_abs = bars.iter().map(|w| w.count.abs()).max().unwrap_or(0).max(1) as f32;

    let mut board = col()
        .key("trend-board")
        .test_id("trends")
        .w_full()
        .px(16.0)
        .py(16.0)
        .radius(20.0)
        .fill(cs.board)
        .border(1.0, cs.hairline)
        .role("group")
        .label(if show_bars {
            format!("Trust trend over recent weeks, {active_weeks} active weeks")
        } else {
            "Not enough trend data yet".to_owned()
        });

    if show_bars {
        let mut bars_row = row()
            .key("weekly-bars")
            .test_id("weekly-bars")
            .w_full()
            .items_end();
        for w in &bars {
            let date = trend_bar_date(w.week_start);
            let height = if w.count == 0 {
                4.0
            } else {
                10.0_f32.max((w.count.abs() as f32 / max_abs * 96.0).round())
            };
            let mut bar = el()
                .key(format!("bar-{}", w.week_start))
                .w(20.0)
                .h(height)
                .radius(10.0)
                .fill(if w.count > 0 {
                    cs.honey
                } else if w.count < 0 {
                    cs.cherry
                } else {
                    cs.ink_faint
                });
            if w.count == 0 {
                bar = bar.layer_opacity(0.3);
            }
            bars_row = bars_row.child(
                col()
                    .key(format!("bar-col-{}", w.week_start))
                    .grow(1.0)
                    .items_center()
                    .justify_end()
                    .min_h(120.0)
                    .role("group")
                    .label(format!("Week of {date}: {} marbles", w.count))
                    .child(bar)
                    .child(
                        text(date)
                            .key(format!("bar-label-{}", w.week_start))
                            .font(theme::body(12.0, 16.0))
                            .color(cs.ink_faint)
                            .mt(6.0)
                            .h(16.0),
                    ),
            );
        }
        board = board.child(bars_row);
    } else {
        board = board.child(
            text("Not enough yet — the weeks appear after a couple of moments.")
                .key("trends-empty")
                .test_id("trends-empty")
                .font(theme::body_14())
                .color(cs.ink_faint)
                .wrap(),
        );
    }

    board = board
        .child(
            el().key("trend-divider")
                .w_full()
                .h(1.0)
                .fill(cs.hairline)
                .my(14.0),
        )
        .child(
            text("BRAVING split · this jar")
                .key("split-label")
                .font(theme::semi_13_5())
                .color(cs.ink_soft)
                .mb(10.0),
        );

    if split_rows.is_empty() {
        board = board.child(
            text("No tagged moments yet — tags gather here once you log them.")
                .key("split-empty")
                .font(theme::body_14())
                .color(cs.ink_faint)
                .wrap(),
        );
    } else {
        let mut track = row()
            .key("split-track")
            .w_full()
            .h(10.0)
            .radius(99.0)
            .fill(cs.ground)
            .clip_rounded(99.0);
        for r in split_rows {
            let total = (r.added + r.removed) as f32;
            track = track.child(
                el().key(format!("split-seg-{}", r.tag))
                    .h(10.0)
                    .grow(total)
                    .min_w(10.0)
                    .fill(theme::tag_hue(&r.tag))
                    .role("img")
                    .label(format!(
                        "{}: {} added, {} removed",
                        r.tag, r.added, r.removed
                    )),
            );
        }
        let mut legend = row()
            .key("split-legend")
            .w_full()
            .mt(12.0)
            .gap(6.0)
            .flex_wrap();
        for r in split_rows {
            legend = legend.child(
                row()
                    .key(format!("legend-{}", r.tag))
                    .gap(5.0)
                    .items_center()
                    .mr(10.0)
                    .mb(4.0)
                    .role("group")
                    .label(format!(
                        "{}: {} added, {} removed",
                        r.tag, r.added, r.removed
                    ))
                    .child(
                        el().key("legend-dot")
                            .size(11.0, 11.0)
                            .radius(5.5)
                            .fill(theme::tag_hue(&r.tag)),
                    )
                    .child(
                        text(r.tag.clone())
                            .font(theme::semi_13())
                            .color(cs.ink_soft),
                    )
                    .child(
                        text(format!("+{} · −{}", r.added, r.removed))
                            .font(theme::body(12.5, 16.0))
                            .color(cs.ink_faint),
                    ),
            );
        }
        board = board.child(
            col()
                .key("tag-breakdown")
                .test_id("tag-breakdown")
                .w_full()
                .child(track)
                .child(legend),
        );
    }
    let _ = now;

    col()
        .key("trend-section")
        .w_full()
        .child(
            components::section_title("How the weeks read")
                .mt(18.0)
                .mb(10.0),
        )
        .child(board)
}

fn jar_tip_card() -> El {
    let cs = colors();
    col()
        .key("jar-tip")
        .w_full()
        .mt(18.0)
        .px(16.0)
        .py(16.0)
        .radius(20.0)
        .fill(cs.board)
        .border(1.0, cs.hairline)
        .role("group")
        .label("The first marble: what to log")
        .child(
            text("The first marble")
                .key("jar-tip-title")
                .font(theme::display_22())
                .color(cs.ink),
        )
        .child(
            text("Give the moment a few words and pick one tag below — that pair is the why every marble carries. Start small; a remembered detail counts.")
                .key("jar-tip-body")
                .font(theme::body_14())
                .color(cs.ink_soft)
                .mt(8.0)
                .wrap(),
        )
        .child(
            quiet_btn(
                "jar-tip-dismiss",
                "jar-tip-dismiss",
                "Dismiss",
                "Got it",
                |s: &mut State| s.dismiss_jar_tip(),
            )
            .mt(4.0),
        )
}

fn log_composer(s: &State, person: &Person, has_tagged_marble: bool) -> El {
    let cs = colors();
    let mut block = col()
        .key("log-section")
        .w_full()
        .child(components::section_title("Log a moment").mt(18.0).mb(10.0));

    let field = components::field_base(
        &s.room.reason,
        "marble-reason",
        "Reason",
        Some("What happened? e.g. remembered the small thing I mentioned"),
        "What happened?",
        cs.board,
        theme::body_16(),
    )
    .w_full()
    .on_edit(|s: &mut State| &mut s.room.reason)
    .on_input_change(|s: &mut State, _tx: &mut rune::Tx| {
        s.room.form_hint = None;
    });
    block = block.child(field);

    block = block.child(components::field_label("BRAVING tag"));
    if s.room.tag.is_empty() && !has_tagged_marble {
        block = block.child(
            text(BRAVING_GUIDE)
                .key("braving-guide")
                .font(theme::body_13())
                .color(cs.ink_soft)
                .mb(8.0)
                .wrap(),
        );
    }
    block = block.child(components::tag_field(
        s,
        TagTarget::Room,
        &s.room.tag,
        s.room.tag_carried,
        "braving-",
    ));

    // Meanings expander
    let open = s.room.meanings_open;
    let mut meanings = col().key("jar-meanings-wrap").w_full().items_start();
    meanings = meanings.child(
        el().key("jar-meanings-toggle")
            .test_id("jar-meanings-toggle")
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
            .on_press(|s: &mut State| s.room.meanings_open = !s.room.meanings_open)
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
        meanings = meanings.child(components::meanings_body("jar-meanings"));
    }
    block = block.child(meanings);

    let remove_btn = action_half(
        "remove-marble",
        "Remove a marble",
        "− Broke one",
        false,
        |s: &mut State, tx: &mut rune::Tx| s.room_log(-1, tx),
    );
    let add_btn = action_half(
        "add-marble",
        "Add a marble",
        "+ Kept one",
        true,
        |s: &mut State, tx: &mut rune::Tx| s.room_log(1, tx),
    );
    block = block.child(
        row()
            .key("jar-log-actions")
            .w_full()
            .mt(14.0)
            .gap(10.0)
            .child(remove_btn)
            .child(add_btn),
    );

    let confirm_visible = format!(
        "For {} · {}",
        person.name,
        if s.room.tag.is_empty() {
            "no tag yet".to_owned()
        } else if s.room.tag_carried {
            format!("{} · last time", s.room.tag)
        } else {
            s.room.tag.clone()
        }
    );
    let confirm_label = format!(
        "Logging for {} with tag {}{}",
        person.name,
        if s.room.tag.is_empty() {
            "none"
        } else {
            &s.room.tag
        },
        if s.room.tag_carried && !s.room.tag.is_empty() {
            ", carried from last time"
        } else {
            ""
        }
    );
    block = block.child(
        text(confirm_visible)
            .key("jar-log-confirm")
            .test_id("jar-log-confirm")
            .label(confirm_label)
            .font(theme::semi_13())
            .color(cs.ink_soft)
            .mt(10.0)
            .wrap(),
    );
    if let Some(hint) = s.room.form_hint {
        block = block.child(
            text(hint)
                .key("jar-form-hint")
                .role("alert")
                .font(theme::body_13())
                .color(cs.honey)
                .mt(10.0)
                .wrap(),
        );
    }
    block
}

fn action_half<F>(key: &str, label: &str, text_label: &str, primary: bool, on_press: F) -> El
where
    F: Fn(&mut State, &mut rune::Tx) + 'static,
{
    let cs = colors();
    let mut b = el()
        .key(key)
        .test_id(key)
        .role("button")
        .label(label.to_owned())
        .focusable(true)
        .press_on_return()
        .grow(1.0)
        .py(15.0)
        .center()
        .radius(14.0)
        .on_press(on_press)
        .child(
            text(text_label.to_owned())
                .font(theme::bold_16())
                .color(if primary { cs.cream } else { cs.ink_soft }),
        );
    if primary {
        b = b.fill(cs.cherry).press_fill(cs.cherry.alpha(0.75));
    } else {
        b = b
            .fill(Color::TRANSPARENT)
            .border(1.5, cs.hairline)
            .press_fill(cs.hairline.alpha(0.4));
    }
    b
}

fn history_block(
    s: &State,
    _person: &Person,
    marbles: &[Marble],
    has_more: bool,
    viewing_past: bool,
    first_in_active: bool,
    now: i64,
) -> El {
    let cs = colors();
    let mut block = col().key("history-section").w_full().child(
        components::section_title("Moments, by week")
            .mt(18.0)
            .mb(10.0),
    );

    if first_in_active {
        block = block.child(
            row()
                .key("first-in-note")
                .w_full()
                .mt(10.0)
                .mb(4.0)
                .px(14.0)
                .py(10.0)
                .radius(14.0)
                .fill(cs.board)
                .border(1.0, cs.hairline)
                .items_center()
                .gap(10.0)
                .role("group")
                .label("First marble logged")
                .child(
                    text("First marble in this jar — the weeks and tag split grow from here as moments gather.")
                        .key("first-in-text")
                        .font(theme::body(13.5, 19.0))
                        .color(cs.ink_soft)
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap(),
                )
                .child(quiet_btn(
                    "first-in-dismiss",
                    "first-in-dismiss",
                    "Dismiss",
                    "Dismiss",
                    |s: &mut State| s.dismiss_first_in(),
                )),
        );
    }

    if marbles.is_empty() {
        block = block.child(
            text("Nothing logged yet — the first marble is a few words and one tag away.")
                .key("history-empty")
                .font(theme::body_14())
                .color(cs.ink_faint)
                .mt(8.0)
                .wrap(),
        );
    } else {
        let mut list = col().key("history-list").test_id("history-list").w_full();
        let pending_single = s.room.pending_marbles.len() == 1;
        let mut cursor = 0usize;
        while cursor < marbles.len() {
            let ws = start_of_week(marbles[cursor].ts);
            let mut end = cursor + 1;
            while end < marbles.len() && start_of_week(marbles[end].ts) == ws {
                end += 1;
            }
            let items = &marbles[cursor..end];
            let count = items.len();
            let label = week_label(ws, now);
            let unit = if count == 1 { "moment" } else { "moments" };
            list = list.child(
                row()
                    .key(format!("week-staff-row-{ws}"))
                    .w_full()
                    .mt(14.0)
                    .mb(8.0)
                    .gap(10.0)
                    .child(
                        el().key(format!("week-staff-{ws}"))
                            .w(3.0)
                            .self_stretch()
                            .fill(cs.honey)
                            .radius(2.0)
                            .role("img")
                            .label(format!("{label}, {count} moments")),
                    )
                    .child(
                        text(format!("{label} · {count} {unit}"))
                            .key(format!("week-heading-{ws}"))
                            .font(theme::display_18())
                            .color(cs.ink)
                            .role("heading")
                            .level(3)
                            .wrap(),
                    ),
            );

            for item in items {
                let hue = theme::tag_hue(&item.braving_tag);
                let delta = item.delta;
                let id = item.id.clone();
                let removed = delta < 0;
                let tag_trim = item.braving_tag.trim();
                let tag_display = if tag_trim.is_empty() {
                    "untagged".to_owned()
                } else {
                    tag_trim.to_owned()
                };
                let meta = format!(
                    "{} · {} · {}",
                    if removed { "−1" } else { "+1" },
                    tag_display,
                    day_label_room(item.ts)
                );

                let mark = if removed {
                    el().key("feed-mark")
                        .size(15.0, 15.0)
                        .radius(7.5)
                        .fill(Color::TRANSPARENT)
                        .border(2.5, hue)
                        .mt(14.0)
                } else {
                    el().key("feed-mark")
                        .size(15.0, 15.0)
                        .radius(7.5)
                        .fill(hue)
                        .mt(14.0)
                };
                let rail = col()
                    .key(format!("feed-rail-{id}"))
                    .w(18.0)
                    .items_center()
                    .child(mark)
                    .child(
                        el().key("feed-stem")
                            .w(2.0)
                            .grow(1.0)
                            .min_h(8.0)
                            .mt(4.0)
                            .fill(cs.hairline),
                    );

                let pending = s.room.pending_marbles.iter().find(|p| p.id == id);
                let mut body = col().key(format!("feed-body-{id}")).grow(1.0).min_w(0.0);

                if let Some(p) = pending {
                    let secs = p.secs_left;
                    let countdown_tid = if pending_single {
                        "marble-undo-countdown".to_owned()
                    } else {
                        format!("marble-undo-countdown-{id}")
                    };
                    let button_tid = if pending_single {
                        "marble-undo-button".to_owned()
                    } else {
                        format!("marble-undo-button-{id}")
                    };
                    let button_key = button_tid.clone();
                    let box_tid = if pending_single {
                        "marble-undo".to_owned()
                    } else {
                        format!("marble-undo-{id}")
                    };
                    let id_undo = id.clone();
                    body = body.child(
                        row()
                            .key(box_tid.clone())
                            .test_id(box_tid)
                            .w_full()
                            .px(14.0)
                            .py(8.0)
                            .gap(8.0)
                            .radius(14.0)
                            .fill(cs.board)
                            .border(1.0, cs.hairline)
                            .items_center()
                            .role("alert")
                            .label(format!(
                                "Marble leaving the jar. Undo is available for {secs} more seconds."
                            ))
                            .child(
                                text("Lifting off the slip · ")
                                    .font(theme::body(13.5, 19.0))
                                    .color(cs.ink_soft)
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .truncate(),
                            )
                            .child(
                                text(format!("Undo within {secs}s"))
                                    .key("marble-undo-countdown")
                                    .test_id(countdown_tid)
                                    .font(theme::semi_13_5())
                                    .color(cs.ink_soft),
                            )
                            .child(
                                el().key(button_key.clone())
                                    .test_id(button_tid)
                                    .role("button")
                                    .label("Undo removing this marble")
                                    .focusable(true)
                                    .press_on_return()
                                    .px(6.0)
                                    .py(8.0)
                                    .radius(10.0)
                                    .press_fill(cs.ink.alpha(0.06))
                                    .on_press(move |s: &mut State, tx: &mut rune::Tx| {
                                        s.undo_remove_marble(&id_undo, tx);
                                    })
                                    .child(text("Undo").font(theme::semi_13_5()).color(cs.ink)),
                            ),
                    );
                } else {
                    let just_logged = s.room.just_logged.as_deref() == Some(id.as_str());
                    let mut slip_wrap =
                        col()
                            .key(format!("slip-wrap-{id}"))
                            .w_full()
                            .child(components::slip(
                                format!("slip-{id}"),
                                &item.reason,
                                if removed {
                                    "Marble removed"
                                } else {
                                    "Marble added"
                                },
                                hue,
                                removed,
                                &meta,
                            ));
                    if just_logged {
                        slip_wrap = slip_wrap
                            .transition(Transition::scale(0.92).combined(Transition::opacity()));
                    }
                    body = body.child(slip_wrap);

                    if !viewing_past {
                        let editing = s.room.editing_marble_id.as_deref() == Some(id.as_str());
                        if editing {
                            body = body.child(edit_card(s, &id, item));
                        } else {
                            let id_edit = id.clone();
                            let id_remove = id.clone();
                            body = body.child(
                                row()
                                    .key(format!("slip-actions-{id}"))
                                    .w_full()
                                    .mt(4.0)
                                    .gap(14.0)
                                    .items_center()
                                    .child(quiet_btn(
                                        &format!("marble-edit-{id}"),
                                        &format!("marble-edit-{id}"),
                                        "Edit this marble's words, tag, or mark",
                                        "Edit",
                                        move |s: &mut State| s.open_editor(&id_edit),
                                    ))
                                    .child(quiet_btn_tx(
                                        &format!("marble-remove-{id}"),
                                        &format!("marble-remove-{id}"),
                                        "Remove this marble from the jar",
                                        "Remove",
                                        move |s: &mut State, tx: &mut rune::Tx| {
                                            s.request_removal_marble(&id_remove, tx);
                                        },
                                    )),
                            );
                        }
                    }
                }

                list = list.child(
                    row()
                        .key(format!("feed-{id}"))
                        .w_full()
                        .gap(12.0)
                        .mb(12.0)
                        .child(rail)
                        .child(body),
                );
            }
            cursor = end;
        }
        block = block.child(list);

        if has_more {
            block = block.child(
                el().key("history-more")
                    .test_id("history-more")
                    .role("button")
                    .label("Show more history")
                    .focusable(true)
                    .press_on_return()
                    .w_full()
                    .mt(6.0)
                    .py(15.0)
                    .center()
                    .radius(14.0)
                    .fill(Color::TRANSPARENT)
                    .border(1.5, cs.hairline)
                    .press_fill(cs.hairline.alpha(0.4))
                    .on_press(|s: &mut State| s.show_more_history())
                    .child(text("Show more").font(theme::bold_15()).color(cs.ink)),
            );
        }
    }

    block.child(
        text("Small moments, collected.")
            .key("signoff")
            .font(theme::hand_24())
            .color(cs.ink_soft)
            .mt(30.0)
            .w_full()
            .align(Align::Center),
    )
}

fn edit_card(s: &State, id: &str, item: &Marble) -> El {
    let cs = colors();
    let mut card = col().key("edit-card").w_full().mt(10.0).gap(0.0);
    card = card.child(
        components::field_base(
            &s.room.edit_reason,
            "marble-edit-reason",
            "Edit what happened",
            Some("A few words about the moment"),
            "What happened?",
            cs.board,
            theme::body_16(),
        )
        .w_full()
        .on_edit(|s: &mut State| &mut s.room.edit_reason)
        .on_input_change(|s: &mut State, _tx: &mut rune::Tx| {
            s.room.edit_hint = None;
        }),
    );
    card = card.child(components::field_label("BRAVING tag"));
    card = card.child(components::tag_field(
        s,
        TagTarget::Edit,
        &s.room.edit_tag,
        false,
        "edit-tag-",
    ));

    let current = item.delta;
    let kept_on = s.room.edit_delta > 0;
    let broke_on = s.room.edit_delta < 0;
    let kept = flip_pill(
        "marble-edit-kept",
        "Mark this marble kept",
        "+ Kept",
        kept_on,
        move |s: &mut State| s.tap_flip(1, current),
    );
    let broke = flip_pill(
        "marble-edit-broke",
        "Mark this marble broke",
        "− Broke",
        broke_on,
        move |s: &mut State| s.tap_flip(-1, current),
    );
    card = card.child(
        row()
            .key("flip-row")
            .w_full()
            .mt(12.0)
            .gap(8.0)
            .child(kept)
            .child(broke),
    );
    if s.room.flip_armed {
        card = card.child(
            text(format!(
                "Tap {} again to confirm — the count shifts with it.",
                if s.room.edit_delta > 0 {
                    "Kept"
                } else {
                    "Broke"
                }
            ))
            .key("marble-edit-flip-confirm")
            .test_id("marble-edit-flip-confirm")
            .font(theme::body_13())
            .color(cs.honey)
            .mt(10.0)
            .wrap(),
        );
    }

    let cancel = el()
        .key("marble-edit-cancel")
        .test_id("marble-edit-cancel")
        .role("button")
        .label("Cancel editing this marble")
        .focusable(true)
        .press_on_return()
        .grow(1.0)
        .py(12.0)
        .center()
        .radius(14.0)
        .fill(Color::TRANSPARENT)
        .press_fill(cs.ink_soft.alpha(0.08))
        .on_press(|s: &mut State| s.cancel_editor())
        .child(text("Cancel").font(theme::bold_15()).color(cs.ink_soft));
    let save = el()
        .key("marble-edit-save")
        .test_id("marble-edit-save")
        .role("button")
        .label("Save changes to this marble")
        .focusable(true)
        .press_on_return()
        .grow(1.0)
        .py(12.0)
        .center()
        .radius(14.0)
        .fill(cs.cherry)
        .press_fill(cs.cherry.alpha(0.75))
        .on_press(|s: &mut State| s.save_editor())
        .child(text("Save changes").font(theme::bold_15()).color(cs.cream));
    card = card.child(
        row()
            .key("edit-actions")
            .w_full()
            .mt(14.0)
            .gap(10.0)
            .child(cancel)
            .child(save),
    );
    if let Some(hint) = s.room.edit_hint {
        card = card.child(
            text(hint)
                .key("marble-edit-hint")
                .test_id("marble-edit-hint")
                .role("alert")
                .font(theme::body_13())
                .color(cs.honey)
                .mt(10.0)
                .wrap(),
        );
    }
    let _ = id;
    card
}

fn flip_pill<F>(key: &str, label: &str, text_label: &str, on: bool, on_press: F) -> El
where
    F: Fn(&mut State) + 'static,
{
    let cs = colors();
    el().key(key)
        .test_id(key)
        .role("button")
        .label(label.to_owned())
        .checked(on)
        .focusable(true)
        .press_on_return()
        .grow(1.0)
        .py(9.0)
        .center()
        .radius(99.0)
        .border(1.5, if on { cs.ink } else { cs.hairline })
        .fill(if on { cs.ink } else { Color::TRANSPARENT })
        .hover(if on {
            Color::TRANSPARENT
        } else {
            cs.ink.alpha(0.04)
        })
        .press_fill(if on {
            cs.ink.alpha(0.75)
        } else {
            cs.hairline.alpha(0.4)
        })
        .on_press(on_press)
        .child(
            text(text_label.to_owned())
                .font(theme::semi_13_5())
                .color(if on { cs.ground } else { cs.ink_soft }),
        )
}

fn quiet_btn<F>(key: &str, test_id: &str, label: &str, text_label: &str, on_press: F) -> El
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
        .self_start()
        .px(6.0)
        .py(8.0)
        .radius(10.0)
        .press_fill(cs.ink_soft.alpha(0.08))
        .on_press(on_press)
        .child(
            text(text_label.to_owned())
                .font(theme::semi_14())
                .color(cs.ink_soft),
        )
}

fn quiet_btn_tx<F>(key: &str, test_id: &str, label: &str, text_label: &str, on_press: F) -> El
where
    F: Fn(&mut State, &mut rune::Tx) + 'static,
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
                .font(theme::semi_14())
                .color(cs.ink_soft),
        )
}
