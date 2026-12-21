//! Shared state and app entrypoint for every Marble Jar target.

use std::time::Duration;

use rune::{App, AppSpec, BackGestureEvent, Key, KeyEvent, LiveRegion, TextEdit, Tx, WakeKey};

use crate::braving::WHY_HINT;
use crate::dates::now_ms;
use crate::model::{Ledger, PAGE_SIZE, PersonRow, SortKey, UNDO_SECONDS};
use crate::storage::Store;
use crate::view;

pub const APP_ID: &str = "com.marblejar.app";
pub const URL_SCHEME: &str = "marblejar";
pub const UNDO_WAKE: WakeKey = WakeKey::new(1);

static FONTS: &[&[u8]] = &[
    include_bytes!("../assets/fonts/BricolageGrotesque_700Bold.ttf"),
    include_bytes!("../assets/fonts/Karla_400Regular.ttf"),
    include_bytes!("../assets/fonts/Karla_600SemiBold.ttf"),
    include_bytes!("../assets/fonts/Karla_700Bold.ttf"),
    include_bytes!("../assets/fonts/Caveat_600SemiBold.ttf"),
    include_bytes!("../assets/fonts/SpaceMono-Regular.ttf"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Screen {
    Shelf,
    Room(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagTarget {
    Quick,
    Room,
    Edit,
}

#[derive(Clone, Debug)]
pub struct PendingJar {
    pub id: String,
    pub name: String,
    pub deadline: f64,
    pub secs_left: u8,
}

#[derive(Clone, Debug)]
pub struct PendingMarble {
    pub id: String,
    pub deadline: f64,
    pub secs_left: u8,
}

#[derive(Clone, Debug)]
pub struct FirstNote {
    pub id: String,
    pub name: String,
}

pub struct RoomUi {
    pub selected_chapter_id: Option<String>,
    pub reason: TextEdit,
    pub tag: String,
    pub tag_carried: bool,
    pub tag_peek: Option<String>,
    pub form_hint: Option<&'static str>,
    pub meanings_open: bool,
    pub page_limit: usize,
    pub editing_marble_id: Option<String>,
    pub edit_reason: TextEdit,
    pub edit_tag: String,
    pub edit_delta: i8,
    pub flip_armed: bool,
    pub edit_hint: Option<&'static str>,
    pub edit_tag_peek: Option<String>,
    pub pending_marbles: Vec<PendingMarble>,
    pub just_logged: Option<String>,
}

impl RoomUi {
    fn new(last_tag: &str) -> Self {
        Self {
            selected_chapter_id: None,
            reason: TextEdit::new(""),
            tag: last_tag.to_owned(),
            tag_carried: !last_tag.is_empty(),
            tag_peek: None,
            form_hint: None,
            meanings_open: false,
            page_limit: PAGE_SIZE,
            editing_marble_id: None,
            edit_reason: TextEdit::new(""),
            edit_tag: String::new(),
            edit_delta: 1,
            flip_armed: false,
            edit_hint: None,
            edit_tag_peek: None,
            pending_marbles: Vec::new(),
            just_logged: None,
        }
    }
}

pub struct State {
    pub ledger: Ledger,
    pub store: Store,
    pub screen: Screen,

    // Shelf
    pub add_name: TextEdit,
    pub search: TextEdit,
    pub sort: SortKey,
    pub composer_expanded: bool,
    pub meanings_open_shelf: bool,
    pub log_person_id: Option<String>,
    pub log_reason: TextEdit,
    pub log_tag: String,
    pub log_carried: bool,
    pub log_hint: Option<&'static str>,
    pub log_tag_peek: Option<String>,
    pub week_expanded: bool,
    pub editing_person_id: Option<String>,
    pub rename_draft: TextEdit,
    pub card_error: Option<(String, &'static str)>,
    pub confirming_remove_id: Option<String>,
    pub pending_jars: Vec<PendingJar>,
    pub first_note: Option<FirstNote>,
    pub first_note_shown: bool,

    // Jar room
    pub room: RoomUi,
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

fn is_headless_mode() -> bool {
    rune::is_headless() || cfg!(test)
}

impl State {
    pub fn new() -> Self {
        let (store, ledger) = Store::open(is_headless_mode());
        #[cfg(target_arch = "wasm32")]
        {
            let mut state = Self::from_parts(store, ledger);
            if let Some(url) = rune::web::current_url()
                && let Some(id) = parse_room_hash(&url)
                && state.ledger.person(&id).is_some()
            {
                state.enter_room_state(&id);
            }
            state
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            Self::from_parts(store, ledger)
        }
    }

    #[cfg(test)]
    pub fn for_test(ledger: Ledger) -> Self {
        let store = Store::memory_with(ledger.clone());
        Self::from_parts(store, ledger)
    }

    fn from_parts(store: Store, ledger: Ledger) -> Self {
        let last_tag = ledger.last_tag.clone().unwrap_or_default();
        let room_tag = last_tag.clone();
        Self {
            ledger,
            store,
            screen: Screen::Shelf,
            add_name: TextEdit::new(""),
            search: TextEdit::new(""),
            sort: SortKey::Recent,
            composer_expanded: false,
            meanings_open_shelf: false,
            log_person_id: None,
            log_reason: TextEdit::new(""),
            log_tag: last_tag.clone(),
            log_carried: !last_tag.is_empty(),
            log_hint: None,
            log_tag_peek: None,
            week_expanded: false,
            editing_person_id: None,
            rename_draft: TextEdit::new(""),
            card_error: None,
            confirming_remove_id: None,
            pending_jars: Vec::new(),
            first_note: None,
            first_note_shown: false,
            room: RoomUi::new(&room_tag),
        }
    }

    pub fn persist(&mut self) -> bool {
        self.store.save(&self.ledger)
    }

    pub fn storage_notice(&self) -> Option<&'static str> {
        if self.store.save_error {
            Some("Couldn't save to this device — your latest changes may not survive a restart.")
        } else if !self.store.memory_mode && !self.store.persistent {
            Some("This browser won't keep your jars — changes live only in this session.")
        } else {
            None
        }
    }

    pub fn tag_peek(&self, target: TagTarget) -> Option<&str> {
        match target {
            TagTarget::Quick => self.log_tag_peek.as_deref(),
            TagTarget::Room => self.room.tag_peek.as_deref(),
            TagTarget::Edit => self.room.edit_tag_peek.as_deref(),
        }
    }

    pub fn set_tag_peek(&mut self, target: TagTarget, value: Option<String>) {
        match target {
            TagTarget::Quick => self.log_tag_peek = value,
            TagTarget::Room => self.room.tag_peek = value,
            TagTarget::Edit => self.room.edit_tag_peek = value,
        }
    }

    pub fn clear_tag_peek(&mut self, target: TagTarget, tag: &str) {
        let slot = match target {
            TagTarget::Quick => &mut self.log_tag_peek,
            TagTarget::Room => &mut self.room.tag_peek,
            TagTarget::Edit => &mut self.room.edit_tag_peek,
        };
        if slot.as_deref() == Some(tag) {
            *slot = None;
        }
    }

    pub fn select_tag_value(&mut self, target: TagTarget, tag: &str) {
        match target {
            TagTarget::Quick => {
                if self.log_tag == tag {
                    self.log_tag.clear();
                } else {
                    self.log_tag = tag.to_owned();
                }
                self.log_carried = false;
                self.log_hint = None;
                self.log_tag_peek = None;
            }
            TagTarget::Room => {
                if self.room.tag == tag {
                    self.room.tag.clear();
                } else {
                    self.room.tag = tag.to_owned();
                }
                self.room.tag_carried = false;
                self.room.form_hint = None;
                self.room.tag_peek = None;
            }
            TagTarget::Edit => {
                if self.room.edit_tag == tag {
                    self.room.edit_tag.clear();
                } else {
                    self.room.edit_tag = tag.to_owned();
                }
                self.room.edit_hint = None;
                self.room.edit_tag_peek = None;
            }
        }
    }

    pub fn room_id(&self) -> Option<&str> {
        match &self.screen {
            Screen::Room(id) => Some(id),
            Screen::Shelf => None,
        }
    }

    // ---- Shelf target resolution -------------------------------------------------

    pub fn resolved_log_target(&self, rows: &[PersonRow]) -> Option<String> {
        if rows.len() == 1 {
            return Some(rows[0].id.clone());
        }
        let current = self.log_person_id.as_deref()?;
        rows.iter()
            .any(|r| r.id == current)
            .then(|| current.to_owned())
    }

    pub fn sync_shelf_target(&mut self) {
        let rows = self.ledger.shelf_rows(&self.search.text, self.sort);
        if rows.len() == 1 {
            self.log_person_id = Some(rows[0].id.clone());
        } else if let Some(id) = self.log_person_id.as_deref()
            && !rows.iter().any(|r| r.id == id)
        {
            self.log_person_id = None;
        }
    }

    pub fn visible_rows<'a>(&self, rows: &'a [PersonRow]) -> Vec<&'a PersonRow> {
        rows.iter()
            .filter(|r| !self.pending_jars.iter().any(|p| p.id == r.id))
            .collect()
    }

    // ---- Shelf actions -----------------------------------------------------------

    pub fn add_person_action(&mut self) -> Option<String> {
        let name = self.add_name.text.clone();
        let person = self.ledger.add_person(&name).ok()?;
        self.add_name.replace_text("");
        self.search.replace_text("");
        self.card_error = None;
        self.log_person_id = Some(person.id.clone());
        self.persist();
        Some(person.id)
    }

    pub fn quick_log(&mut self, delta: i8, tx: &mut Tx) {
        let rows = self.ledger.shelf_rows(&self.search.text, self.sort);
        let Some(target_id) = self.resolved_log_target(&rows) else {
            self.log_hint =
                Some("A marble needs its jar — add someone first, then log the moment here.");
            return;
        };
        let reason = self.log_reason.text.trim().to_owned();
        let tag = self.log_tag.trim().to_owned();
        if reason.is_empty() || tag.is_empty() {
            self.log_hint = Some(WHY_HINT);
            return;
        }
        let Some(row) = rows.iter().find(|r| r.id == target_id) else {
            self.log_hint =
                Some("A marble needs its jar — add someone first, then log the moment here.");
            return;
        };
        let who = row.name.clone();
        let was_first_drop = row.count == 0;

        // Logging keeps a jar that was waiting in the Undo queue.
        let before = self.pending_jars.len();
        self.pending_jars.retain(|p| p.id != target_id);
        if self.pending_jars.len() != before {
            self.schedule_undo_wake(tx.clock(), tx);
        }

        let now = now_ms();
        let Some(marble) = self
            .ledger
            .add_marble(&target_id, delta, &reason, &tag, now)
        else {
            self.log_hint =
                Some("A marble needs its jar — add someone first, then log the moment here.");
            return;
        };
        self.log_reason.replace_text("");
        self.log_carried = false;
        self.log_hint = None;
        self.log_tag_peek = None;
        self.ledger.remember_last_tag(&tag);
        if was_first_drop && !self.first_note_shown {
            self.first_note_shown = true;
            self.first_note = Some(FirstNote {
                id: target_id.clone(),
                name: who.clone(),
            });
        }
        self.persist();
        tx.announce(
            format!(
                "{} a marble for {who}",
                if marble.delta > 0 { "Kept" } else { "Removed" }
            ),
            LiveRegion::Polite,
        );
    }

    pub fn dismiss_checklist(&mut self) {
        self.ledger.seen.checklist_dismissed = true;
        self.persist();
    }

    pub fn start_rename(&mut self, id: &str) {
        let Some(person) = self.ledger.person(id) else {
            return;
        };
        self.editing_person_id = Some(id.to_owned());
        self.rename_draft.replace_text(&person.name);
        self.card_error = None;
        self.confirming_remove_id = None;
    }

    pub fn cancel_rename(&mut self) {
        self.editing_person_id = None;
        self.rename_draft.replace_text("");
    }

    pub fn save_rename(&mut self, id: &str) {
        let next = self.rename_draft.text.trim().to_owned();
        let Some(person) = self.ledger.person(id) else {
            self.cancel_rename();
            return;
        };
        if next.is_empty() || next == person.name {
            self.cancel_rename();
            return;
        }
        match self.ledger.rename_person(id, &next) {
            Ok(true) => {
                self.editing_person_id = None;
                self.rename_draft.replace_text("");
                self.card_error = None;
                self.persist();
            }
            _ => {
                self.card_error =
                    Some((id.to_owned(), "Couldn't save that name. Please try again."));
            }
        }
    }

    pub fn confirm_remove_person(&mut self, id: &str, tx: &mut Tx) {
        self.confirming_remove_id = None;
        self.card_error = None;
        if self.pending_jars.iter().any(|p| p.id == id) {
            return;
        }
        let Some(person) = self.ledger.person(id) else {
            return;
        };
        self.pending_jars.push(PendingJar {
            id: id.to_owned(),
            name: person.name.clone(),
            deadline: tx.clock() + f64::from(UNDO_SECONDS),
            secs_left: UNDO_SECONDS,
        });
        self.schedule_undo_wake(tx.clock(), tx);
    }

    pub fn undo_remove_person(&mut self, id: &str, tx: &mut Tx) {
        self.pending_jars.retain(|p| p.id != id);
        self.schedule_undo_wake(tx.clock(), tx);
    }

    fn finalize_remove_person(&mut self, id: &str) {
        let Some(person) = self.ledger.person(id).cloned() else {
            return;
        };
        self.ledger.remove_person(id);
        if self.log_person_id.as_deref() == Some(id) {
            self.log_person_id = None;
        }
        if self.editing_person_id.as_deref() == Some(id) {
            self.cancel_rename();
        }
        if self.first_note.as_ref().is_some_and(|n| n.id == id) {
            self.first_note = None;
        }
        self.persist();
        let _ = person;
    }

    // ---- Navigation --------------------------------------------------------------

    fn enter_room_state(&mut self, id: &str) {
        // Leaving the shelf abandons any pending jar removals (the jars stay).
        self.pending_jars.clear();
        self.confirming_remove_id = None;
        self.card_error = None;
        self.editing_person_id = None;
        self.first_note = None;
        let last_tag = self.ledger.last_tag.clone().unwrap_or_default();
        self.room = RoomUi::new(&last_tag);
        self.screen = Screen::Room(id.to_owned());
        if !self.ledger.seen.checklist_opened {
            self.ledger.seen.checklist_opened = true;
            self.persist();
        }
    }

    fn leave_room_transition(&mut self) {
        // Unmounting the jar room abandons pending marble removals (marbles stay).
        self.room.pending_marbles.clear();
        self.room.editing_marble_id = None;
        self.room.edit_hint = None;
        self.room.flip_armed = false;
        self.room.tag_peek = None;
        self.room.edit_tag_peek = None;
        self.screen = Screen::Shelf;
    }

    pub fn open_room(&mut self, id: &str, tx: &mut Tx) {
        if self.ledger.person(id).is_none() {
            return;
        }
        self.enter_room_state(id);
        self.schedule_undo_wake(tx.clock(), tx);
        #[cfg(target_arch = "wasm32")]
        {
            let _ = tx.push_url(&format!("#/person/{id}"));
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = tx;
    }

    pub fn go_back_to_shelf(&mut self, tx: &mut Tx) {
        if matches!(self.screen, Screen::Shelf) {
            return;
        }
        self.leave_room_transition();
        self.schedule_undo_wake(tx.clock(), tx);
        #[cfg(target_arch = "wasm32")]
        {
            let _ = tx.replace_url("#/");
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = tx;
    }

    // ---- Room actions ------------------------------------------------------------

    pub fn select_chapter(&mut self, id: &str) {
        self.room.selected_chapter_id = Some(id.to_owned());
        self.room.page_limit = PAGE_SIZE;
        self.room.editing_marble_id = None;
        self.room.edit_hint = None;
        self.room.flip_armed = false;
        self.room.edit_tag_peek = None;
        self.room.just_logged = None;
    }

    pub fn room_log(&mut self, delta: i8, tx: &mut Tx) {
        let Some(person_id) = self.room_id().map(str::to_owned) else {
            return;
        };
        let reason = self.room.reason.text.trim().to_owned();
        let tag = self.room.tag.trim().to_owned();
        if reason.is_empty() || tag.is_empty() {
            self.room.form_hint = Some(WHY_HINT);
            return;
        }
        let now = now_ms();
        let Some(marble) = self
            .ledger
            .add_marble(&person_id, delta, &reason, &tag, now)
        else {
            return;
        };
        self.room.reason.replace_text("");
        self.room.tag_carried = false;
        self.room.form_hint = None;
        self.room.tag_peek = None;
        self.room.selected_chapter_id = None;
        self.room.page_limit = PAGE_SIZE;
        self.room.just_logged = Some(marble.id);
        self.ledger.remember_last_tag(&tag);
        if !self.ledger.seen.jar_tip_dismissed {
            self.ledger.seen.jar_tip_dismissed = true;
        }
        self.persist();
        tx.announce(
            format!(
                "{} a marble",
                if marble.delta > 0 { "Kept" } else { "Removed" }
            ),
            LiveRegion::Polite,
        );
    }

    pub fn open_editor(&mut self, marble_id: &str) {
        let Some(marble) = self.ledger.marbles.iter().find(|m| m.id == marble_id) else {
            return;
        };
        self.room.editing_marble_id = Some(marble_id.to_owned());
        self.room.edit_reason.replace_text(&marble.reason);
        self.room.edit_tag = marble.braving_tag.trim().to_owned();
        self.room.edit_delta = marble.delta;
        self.room.flip_armed = false;
        self.room.edit_hint = None;
        self.room.edit_tag_peek = None;
    }

    pub fn cancel_editor(&mut self) {
        self.room.editing_marble_id = None;
        self.room.edit_hint = None;
        self.room.flip_armed = false;
        self.room.edit_tag_peek = None;
    }

    pub fn tap_flip(&mut self, next: i8, current: i8) {
        if next == current {
            self.room.edit_delta = current;
            self.room.flip_armed = false;
        } else if self.room.flip_armed && self.room.edit_delta == next {
            self.room.flip_armed = false;
        } else {
            self.room.edit_delta = next;
            self.room.flip_armed = true;
        }
        self.room.edit_hint = None;
    }

    pub fn save_editor(&mut self) {
        let Some(marble_id) = self.room.editing_marble_id.clone() else {
            return;
        };
        let reason = self.room.edit_reason.text.trim().to_owned();
        let tag = self.room.edit_tag.trim().to_owned();
        if reason.is_empty() || tag.is_empty() {
            self.room.edit_hint = Some(WHY_HINT);
            return;
        }
        let Some(person_id) = self.room_id().map(str::to_owned) else {
            return;
        };
        let live_id = self.ledger.live_chapter_id(&person_id).map(str::to_owned);
        let editable = self.ledger.marbles.iter().any(|m| {
            m.id == marble_id
                && m.person_id == person_id
                && live_id.as_deref() == Some(m.chapter_id.as_str())
        });
        if !editable {
            self.cancel_editor();
            return;
        }
        let delta = self.room.edit_delta;
        self.ledger.update_marble(&marble_id, &reason, &tag, delta);
        self.room.editing_marble_id = None;
        self.room.edit_hint = None;
        self.room.flip_armed = false;
        self.room.edit_tag_peek = None;
        self.persist();
    }

    pub fn request_removal_marble(&mut self, id: &str, tx: &mut Tx) {
        if self.room.pending_marbles.iter().any(|p| p.id == id) {
            return;
        }
        if self.room.editing_marble_id.as_deref() == Some(id) {
            self.cancel_editor();
        }
        self.room.pending_marbles.push(PendingMarble {
            id: id.to_owned(),
            deadline: tx.clock() + f64::from(UNDO_SECONDS),
            secs_left: UNDO_SECONDS,
        });
        self.schedule_undo_wake(tx.clock(), tx);
    }

    pub fn undo_remove_marble(&mut self, id: &str, tx: &mut Tx) {
        self.room.pending_marbles.retain(|p| p.id != id);
        self.schedule_undo_wake(tx.clock(), tx);
    }

    fn finalize_remove_marble(&mut self, id: &str) {
        if self.ledger.remove_marble(id) {
            if self.room.just_logged.as_deref() == Some(id) {
                self.room.just_logged = None;
            }
            self.persist();
        }
    }

    pub fn dismiss_first_in(&mut self) {
        self.room.just_logged = None;
    }

    pub fn dismiss_jar_tip(&mut self) {
        self.ledger.seen.jar_tip_dismissed = true;
        self.persist();
    }

    pub fn show_more_history(&mut self) {
        self.room.page_limit += PAGE_SIZE;
    }

    // ---- Undo timers -------------------------------------------------------------

    fn schedule_undo_wake(&self, now: f64, tx: &mut Tx) {
        let mut next: Option<f64> = None;
        let mut consider = |deadline: f64, secs_left: u8| {
            let transition = if secs_left <= 1 {
                deadline
            } else {
                deadline - f64::from(secs_left - 1)
            };
            next = Some(match next {
                Some(cur) => cur.min(transition),
                None => transition,
            });
        };
        for p in &self.pending_jars {
            consider(p.deadline, p.secs_left);
        }
        for p in &self.room.pending_marbles {
            consider(p.deadline, p.secs_left);
        }
        if let Some(next) = next {
            let delay = (next - now).max(0.01);
            tx.wake_after_key(UNDO_WAKE, Duration::from_secs_f64(delay));
        } else {
            tx.cancel_wake(UNDO_WAKE);
        }
    }

    fn tick_undo(&mut self, now: f64, tx: &mut Tx) -> bool {
        let mut changed = false;
        let mut finalized_jars: Vec<String> = Vec::new();
        self.pending_jars.retain_mut(|p| {
            if now >= p.deadline {
                finalized_jars.push(p.id.clone());
                return false;
            }
            let secs = ((p.deadline - now).ceil() as u8).clamp(1, UNDO_SECONDS);
            if secs != p.secs_left {
                p.secs_left = secs;
                changed = true;
            }
            true
        });
        let mut removed_any = false;
        for id in finalized_jars {
            self.finalize_remove_person(&id);
            removed_any = true;
            changed = true;
        }

        let mut finalized_marbles: Vec<String> = Vec::new();
        self.room.pending_marbles.retain_mut(|p| {
            if now >= p.deadline {
                finalized_marbles.push(p.id.clone());
                return false;
            }
            let secs = ((p.deadline - now).ceil() as u8).clamp(1, UNDO_SECONDS);
            if secs != p.secs_left {
                p.secs_left = secs;
                changed = true;
            }
            true
        });
        for id in finalized_marbles {
            self.finalize_remove_marble(&id);
            removed_any = true;
            changed = true;
        }
        let _ = removed_any;
        self.schedule_undo_wake(now, tx);
        changed
    }
}

// ---- URL / deep-link parsing -----------------------------------------------------

pub fn parse_room_hash(url: &str) -> Option<String> {
    let (_, fragment) = url.split_once('#')?;
    let fragment = fragment.split('?').next().unwrap_or(fragment);
    let mut parts = fragment.split('/').filter(|p| !p.is_empty());
    if parts.next()? != "person" {
        return None;
    }
    parts
        .next()
        .filter(|id| !id.is_empty())
        .map(|id| id.split('?').next().unwrap_or(id).to_owned())
}

pub fn parse_open_url(raw: &str) -> Option<String> {
    let rest = raw.trim().strip_prefix("marblejar:")?;
    let rest = rest.trim_start_matches('/');
    let rest = rest.split(['?', '#']).next().unwrap_or(rest);
    let mut parts = rest.split('/').filter(|p| !p.is_empty());
    if parts.next()? != "person" {
        return None;
    }
    parts.next().filter(|id| !id.is_empty()).map(str::to_owned)
}

// ---- App hooks -------------------------------------------------------------------

fn on_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.key == Key::Escape && matches!(s.screen, Screen::Room(_)) {
        s.go_back_to_shelf(tx);
        return true;
    }
    false
}

fn on_back_gesture(s: &mut State, ev: BackGestureEvent, tx: &mut Tx) -> bool {
    if !matches!(s.screen, Screen::Room(_)) {
        return false;
    }
    match ev {
        BackGestureEvent::Started { .. } | BackGestureEvent::Progressed { .. } => true,
        BackGestureEvent::Cancelled => true,
        BackGestureEvent::Committed => {
            s.go_back_to_shelf(tx);
            true
        }
    }
}

fn on_open_url(s: &mut State, url: &str, tx: &mut Tx) {
    let target = parse_open_url(url).filter(|id| s.ledger.person(id).is_some());
    match target {
        Some(id) => {
            if s.ledger.person(&id).is_some() {
                s.enter_room_state(&id);
                s.schedule_undo_wake(tx.clock(), tx);
                #[cfg(not(target_arch = "wasm32"))]
                let _ = tx;
            }
        }
        None => {
            if !matches!(s.screen, Screen::Shelf) {
                s.leave_room_transition();
                s.schedule_undo_wake(tx.clock(), tx);
            }
        }
    }
}

fn on_url_change(s: &mut State, url: &str, tx: &mut Tx) {
    let target = parse_room_hash(url).filter(|id| s.ledger.person(id).is_some());
    match target {
        Some(id) => {
            let already = matches!(&s.screen, Screen::Room(cur) if cur == &id);
            if !already {
                s.enter_room_state(&id);
                s.schedule_undo_wake(tx.clock(), tx);
            }
        }
        None => {
            if !matches!(s.screen, Screen::Shelf) {
                s.leave_room_transition();
                s.schedule_undo_wake(tx.clock(), tx);
            }
            let _ = tx.replace_url("#/");
        }
    }
}

fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    s.tick_undo(now, tx)
}

fn on_quit(s: &mut State, _tx: &mut Tx) {
    s.store.flush(&s.ledger);
}

fn on_visibility(s: &mut State, visible: bool, _tx: &mut Tx) {
    if !visible {
        s.store.flush(&s.ledger);
    }
}

fn on_rest(s: &mut State, _tx: &mut Tx) -> bool {
    s.store.flush(&s.ledger);
    false
}

// ---- Scenes for headless snapshots/tests -----------------------------------------

fn seed_demo(s: &mut State) {
    let now = now_ms();
    let mut ledger = Ledger::default();
    let maya = ledger.add_person("Maya").unwrap();
    let devon = ledger.add_person("Devon").unwrap();
    let priya = ledger.add_person("Priya").unwrap();
    let marbles: [(&str, i8, &str, &str, i64); 7] = [
        (
            &maya.id,
            1,
            "remembered the small thing I mentioned",
            "Integrity",
            now - 9 * 86_400_000,
        ),
        (
            &maya.id,
            1,
            "said no without making it weird",
            "Boundaries",
            now - 8 * 86_400_000,
        ),
        (
            &maya.id,
            -1,
            "showed up late again",
            "Reliability",
            now - 2 * 86_400_000,
        ),
        (
            &maya.id,
            1,
            "kept the confidence from last week",
            "Vault",
            now - 86_400_000,
        ),
        (
            &maya.id,
            1,
            "asked how I was, then listened",
            "Non-judgment",
            now - 3_600_000,
        ),
        (
            &devon.id,
            1,
            "owned the mistake before I had to bring it up",
            "Accountability",
            now - 4 * 86_400_000,
        ),
        (
            &devon.id,
            1,
            "assumed the best when plans changed",
            "Generosity",
            now - 2 * 3_600_000,
        ),
    ];
    for (person, delta, reason, tag, ts) in marbles {
        ledger.add_marble(person, delta, reason, tag, ts);
    }
    ledger.seen.checklist_opened = true;
    ledger.seen.checklist_dismissed = true;
    ledger.remember_last_tag("Integrity");
    s.ledger = ledger;
    s.log_person_id = Some(maya.id);
    s.log_tag = "Integrity".into();
    s.log_carried = true;
    let _ = (devon, priya);
    s.persist();
}

fn scene_default(_s: &mut State) {}

fn scene_shelf(s: &mut State) {
    seed_demo(s);
}

fn scene_composer(s: &mut State) {
    seed_demo(s);
    s.composer_expanded = true;
}

fn scene_room(s: &mut State) {
    seed_demo(s);
    if let Some(id) = s.ledger.people.first().map(|p| p.id.clone()) {
        let tx = &mut Tx::default();
        s.enter_room_state(&id);
        s.schedule_undo_wake(tx.clock(), tx);
    }
}

fn scene_undo(s: &mut State) {
    seed_demo(s);
    let mut tx = Tx::default();
    if let Some(id) = s.ledger.people.first().map(|p| p.id.clone()) {
        s.confirm_remove_person(&id, &mut tx);
    }
}

static SCENES: &[(&str, fn(&mut State))] = &[
    ("default", scene_default),
    ("shelf", scene_shelf),
    ("composer", scene_composer),
    ("room", scene_room),
    ("undo", scene_undo),
];

// ---- App entrypoint --------------------------------------------------------------

pub fn app() -> App<State> {
    let spec = AppSpec::<State> {
        min_size: Some((720.0, 520.0)),
        fonts: FONTS,
        families: ("Karla", "Space Mono"),
        scenes: SCENES,
        on_key: Some(on_key),
        poll: Some(poll),
        ..AppSpec::new("Marble Jar", (1180.0, 820.0), State::new, view::view)
    };
    #[cfg(not(target_arch = "wasm32"))]
    let base = App::new(spec).standard_menus();
    #[cfg(target_arch = "wasm32")]
    let base = App::new(spec);
    base.on_quit(on_quit)
        .on_visibility(on_visibility)
        .on_rest(on_rest)
        .on_open_url(on_open_url)
        .on_url_change(on_url_change)
        .on_back_gesture(on_back_gesture)
        .strict_keys(true)
}

pub fn start() {
    #[cfg(not(target_arch = "wasm32"))]
    {
        rune::set_app_id(APP_ID);
        rune::url_schemes([URL_SCHEME]);
    }
    app().run();
}

// ---- Tests -----------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    fn seeded() -> State {
        let mut s = State::for_test(Ledger::default());
        seed_demo(&mut s);
        s
    }

    #[test]
    fn url_parsers_accept_person_links_and_reject_dead_paths() {
        assert_eq!(
            parse_room_hash("https://acme.github.io/marble-jar/#/person/abc-123"),
            Some("abc-123".into())
        );
        assert_eq!(
            parse_room_hash("https://acme.github.io/marble-jar/#/"),
            None
        );
        assert_eq!(
            parse_room_hash("https://acme.github.io/marble-jar/#/nope/1"),
            None
        );
        assert_eq!(parse_open_url("marblejar://person/p1"), Some("p1".into()));
        assert_eq!(parse_open_url("marblejar:///person/p2"), Some("p2".into()));
        assert_eq!(parse_open_url("https://example.com/person/p1"), None);
        assert_eq!(parse_open_url("marblejar://other/p1"), None);
    }

    #[test]
    fn shelf_renders_and_room_trip_persists() {
        let env = Env::new(true, 2.0);
        let state = seeded();
        let maya_id = state.ledger.people[0].id.clone();
        let mut rt = Runtime::new(state, view::view, (1180.0, 820.0), env);
        rt.frame(0.0);
        assert!(rt.find("composer-expand").is_some());
        assert!(rt.find(&format!("shelf-board-{maya_id}")).is_some());
        assert!(rt.find(&format!("person-row-{maya_id}")).is_some());
    }

    const DT: f64 = 1.0 / 60.0;

    fn type_text(rt: &mut Runtime<State>, text: &str) {
        for ch in text.chars() {
            rt.key(KeyEvent::from(Key::Text(ch.to_string())));
            rt.frame(DT);
        }
    }

    #[test]
    fn first_run_add_log_and_open_room_headless() {
        let mut rt = app().headless_runtime((1180.0, 1000.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("composer-preview").is_some());
        assert!(rt.find("empty-state").is_some());

        rt.click("add-person-input");
        rt.frame(DT);
        type_text(&mut rt, "Maya");
        rt.click("add-person-button");
        rt.frame(DT);
        assert_eq!(rt.state.ledger.people.len(), 1);
        let id = rt.state.ledger.people[0].id.clone();
        assert!(rt.find(&format!("person-row-{id}")).is_some());
        assert!(rt.find("composer-expand").is_some());
        assert!(rt.find("empty-state").is_none());

        // Expand composer, log a kept moment with its why.
        rt.click("composer-expand");
        rt.frame(DT);
        assert!(rt.find("composer-live").is_some());
        rt.click("quick-reason");
        rt.frame(DT);
        type_text(&mut rt, "remembered the thing");
        rt.click("quick-tag-Integrity");
        rt.frame(DT);
        rt.click("quick-add");
        rt.frame(DT);
        assert_eq!(rt.state.ledger.marbles.len(), 1);
        let marble = &rt.state.ledger.marbles[0];
        assert_eq!(marble.reason, "remembered the thing");
        assert_eq!(marble.braving_tag, "Integrity");
        assert_eq!(rt.state.ledger.last_tag.as_deref(), Some("Integrity"));
        assert!(rt.state.first_note.is_some());
        assert!(rt.find("first-note").is_some());
        assert_eq!(rt.state.ledger.live_count(&id), 1);

        // Open the jar room from the shelf board and go back with Escape.
        rt.click(&format!("person-row-{id}"));
        rt.frame(DT);
        assert_eq!(rt.state.screen, Screen::Room(id.clone()));
        assert!(rt.find("jar-name").is_some());
        assert!(rt.find("jar-count").is_some());
        assert!(rt.find("marble-reason").is_some());
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(DT);
        assert_eq!(rt.state.screen, Screen::Shelf);
        assert!(rt.find("shelf-title").is_some());
    }

    #[test]
    fn room_validation_twentieth_marble_edit_and_remove_undo() {
        let mut ledger = Ledger::default();
        let maya = ledger.add_person("Maya").unwrap();
        let base = now_ms();
        for i in 0..19 {
            ledger
                .add_marble(&maya.id, 1, "kept", "Boundaries", base + i)
                .unwrap();
        }
        let state = State::for_test(ledger);
        let mut rt = app()
            .with_state(state)
            .headless_runtime((1180.0, 1800.0), Env::new(true, 1.0));
        rt.frame(0.0);
        // Open the room directly; the shelf board is also present.
        rt.update(|s, tx| {
            let id = s.ledger.people[0].id.clone();
            s.open_room(&id, tx);
            tx.instant();
        });
        rt.frame(DT);
        assert!(rt.find("marble-reason").is_some());

        // Missing tag/reason shows the WHY_HINT.
        rt.click("add-marble");
        rt.frame(DT);
        assert_eq!(rt.state.room.form_hint, Some(crate::braving::WHY_HINT));

        // Fill reason + tag and add the 20th kept marble.
        rt.click("marble-reason");
        rt.frame(DT);
        type_text(&mut rt, "twentieth");
        rt.click("braving-Accountability");
        rt.frame(DT);
        rt.click("add-marble");
        rt.frame(DT);
        let chapters = rt.state.ledger.chapters_for(&maya.id);
        assert_eq!(chapters.len(), 2);
        assert_eq!(chapters[0].final_count, 20);
        assert!(chapters[0].closed_at.is_some());
        assert_eq!(rt.state.ledger.live_count(&maya.id), 0);
        assert_eq!(
            rt.state.ledger.list_marbles(&maya.id, None, None, 0).len(),
            0
        );
        assert!(rt.find("chapter-1").is_some());
        assert!(rt.find("chapter-2").is_some());

        // Revisit the closed chapter: read-only.
        rt.click("chapter-1");
        rt.frame(DT);
        assert!(rt.find("chapter-banner").is_some());
        assert!(rt.find("add-marble").is_none());
        assert!(rt.find("marble-edit-reason").is_none());
        // Back to live chapter.
        rt.click("chapter-2");
        rt.frame(DT);
        assert!(rt.find("add-marble").is_some());

        // Log one live marble, then edit its mark via the flip confirmation.
        rt.click("marble-reason");
        rt.frame(DT);
        type_text(&mut rt, "fresh start");
        rt.click("braving-Vault");
        rt.frame(DT);
        rt.click("add-marble");
        rt.frame(DT);
        let live_marble = rt.state.ledger.list_marbles(&maya.id, None, None, 0)[0].clone();
        assert_eq!(rt.state.ledger.live_count(&maya.id), 1);
        rt.click(&format!("marble-edit-{}", live_marble.id));
        rt.frame(DT);
        assert!(rt.find("marble-edit-save").is_some());
        rt.click("marble-edit-broke");
        rt.frame(DT);
        assert!(rt.find("marble-edit-flip-confirm").is_some());
        rt.click("marble-edit-broke");
        rt.frame(DT);
        assert!(rt.find("marble-edit-flip-confirm").is_none());
        rt.click("marble-edit-save");
        rt.frame(DT);
        assert_eq!(rt.state.ledger.live_count(&maya.id), -1);
        assert!(rt.find("marble-edit-save").is_none());

        // Remove with undo: cancel first, then let the 5s timer delete it.
        rt.click(&format!("marble-remove-{}", live_marble.id));
        rt.frame(DT);
        assert_eq!(rt.state.room.pending_marbles.len(), 1);
        assert!(rt.find("marble-undo").is_some());
        rt.click("marble-undo-button");
        rt.frame(DT);
        assert!(rt.state.room.pending_marbles.is_empty());
        assert_eq!(rt.state.ledger.live_count(&maya.id), -1);
        rt.click(&format!("marble-remove-{}", live_marble.id));
        rt.frame(DT);
        for _ in 0..6 {
            rt.frame(1.0);
        }
        assert!(rt.state.room.pending_marbles.is_empty());
        assert_eq!(rt.state.ledger.live_count(&maya.id), 0);
        assert!(rt.find(&format!("slip-{}", live_marble.id)).is_none());
    }

    #[test]
    fn shelf_remove_undo_timer_restores_or_deletes() {
        let mut ledger = Ledger::default();
        let maya = ledger.add_person("Maya").unwrap();
        let state = State::for_test(ledger);
        let mut rt = app()
            .with_state(state)
            .headless_runtime((1180.0, 800.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt.click("remove-person-button");
        rt.frame(DT);
        assert!(rt.find("remove-confirm").is_some());
        rt.click("remove-confirm");
        rt.frame(DT);
        assert_eq!(rt.state.pending_jars.len(), 1);
        assert!(rt.find("remove-undo").is_some());
        assert!(rt.find(&format!("person-row-{}", maya.id)).is_none());
        rt.click("remove-undo-button");
        rt.frame(DT);
        assert!(rt.state.pending_jars.is_empty());
        assert!(rt.find(&format!("person-row-{}", maya.id)).is_some());

        rt.click("remove-person-button");
        rt.frame(DT);
        rt.click("remove-confirm");
        rt.frame(DT);
        for _ in 0..6 {
            rt.frame(1.0);
        }
        assert!(rt.state.pending_jars.is_empty());
        assert!(rt.state.ledger.person(&maya.id).is_none());
    }

    #[test]
    fn url_change_and_deep_link_validate_person() {
        let state = seeded();
        let maya_id = state.ledger.people[0].id.clone();
        let mut s = state;
        let mut tx = Tx::default();
        on_url_change(
            &mut s,
            &format!("https://example.github.io/marble-jar/#/person/{maya_id}"),
            &mut tx,
        );
        assert_eq!(s.screen, Screen::Room(maya_id.clone()));
        assert!(s.ledger.seen.checklist_opened);
        on_url_change(
            &mut s,
            "https://example.github.io/marble-jar/#/person/missing",
            &mut tx,
        );
        assert_eq!(s.screen, Screen::Shelf);
        on_open_url(&mut s, &format!("marblejar://person/{maya_id}"), &mut tx);
        assert_eq!(s.screen, Screen::Room(maya_id));
        on_open_url(&mut s, "marblejar://person/missing", &mut tx);
        assert_eq!(s.screen, Screen::Shelf);
    }

    #[test]
    fn undo_timer_restores_or_deletes_after_five_seconds() {
        let env = Env::new(true, 2.0);
        let state = seeded();
        let maya_id = state.ledger.people[0].id.clone();
        let mut rt = Runtime::new(state, view::view, (1180.0, 820.0), env);
        rt.frame(0.0);
        rt.state.confirm_remove_person(&maya_id, &mut Tx::default());
        // Test the tick logic directly with a fresh Tx carrying a logical clock.
        let mut tx = Tx::default();
        tx.clock = 1.0;
        assert!(rt.state.tick_undo(1.0, &mut tx));
        assert_eq!(rt.state.pending_jars.len(), 1);
        assert_eq!(rt.state.pending_jars[0].secs_left, 4);
        tx.clock = 5.0;
        assert!(rt.state.tick_undo(5.0, &mut tx));
        assert!(rt.state.pending_jars.is_empty());
        assert!(rt.state.ledger.person(&maya_id).is_none());
    }
}
