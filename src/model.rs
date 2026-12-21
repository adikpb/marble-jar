//! Marble Jar's local ledger model: people, chapters, marbles, seen flags,
//! sorting, search, weekly buckets and tag breakdowns.
//!
//! The model is pure Rust over `serde`-serializable structs so the same rules
//! run on all six targets and in headless tests.

use std::cmp::Ordering;
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};

use serde::{Deserialize, Serialize};

use crate::braving::{BRAVING_TAGS, tag_label, valid_tag};
use crate::dates::{WEEK_MS, now_ms, start_of_week, week_starts};

pub const JAR_CAPACITY: i64 = 20;
pub const DEFAULT_TREND_WEEKS: usize = 12;
pub const TREND_WEEKS_SHOWN: usize = 8;
pub const PAGE_SIZE: usize = 20;
pub const UNDO_SECONDS: u8 = 5;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub fn uid(now: i64) -> String {
    let n = NEXT_ID.fetch_add(1, AtomicOrdering::Relaxed);
    format!(
        "{now:x}-{n:x}-{:x}",
        (now as u64).rotate_left(17) ^ 0x9e37_79b9_7f4a_7c15
    )
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub created_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Chapter {
    pub id: String,
    pub person_id: String,
    pub index: i64,
    pub opened_at: i64,
    #[serde(default)]
    pub closed_at: Option<i64>,
    #[serde(default)]
    pub final_count: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Marble {
    pub id: String,
    pub person_id: String,
    #[serde(default)]
    pub chapter_id: String,
    pub delta: i8,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub braving_tag: String,
    pub ts: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Seen {
    pub checklist_dismissed: bool,
    pub checklist_opened: bool,
    pub jar_tip_dismissed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Ledger {
    pub schema: u32,
    pub people: Vec<Person>,
    pub chapters: Vec<Chapter>,
    pub marbles: Vec<Marble>,
    pub seen: Seen,
    pub last_tag: Option<String>,
}

impl Default for Ledger {
    fn default() -> Self {
        Self {
            schema: 1,
            people: Vec::new(),
            chapters: Vec::new(),
            marbles: Vec::new(),
            seen: Seen::default(),
            last_tag: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SortKey {
    #[default]
    Recent,
    Fullest,
    Name,
}

impl SortKey {
    pub const ALL: [SortKey; 3] = [SortKey::Recent, SortKey::Fullest, SortKey::Name];

    pub fn short(self) -> &'static str {
        match self {
            SortKey::Recent => "Recent",
            SortKey::Fullest => "Fullest",
            SortKey::Name => "Name",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SortKey::Recent => "Sort by recent activity",
            SortKey::Fullest => "Sort by fullest jar",
            SortKey::Name => "Sort by name",
        }
    }

    pub fn id_suffix(self) -> &'static str {
        match self {
            SortKey::Recent => "recent",
            SortKey::Fullest => "fullest",
            SortKey::Name => "name",
        }
    }
}

#[derive(Clone, Debug)]
pub struct PersonRow {
    pub id: String,
    pub name: String,
    pub count: i64,
    pub pct: f32,
    pub activity: i64,
}

#[derive(Clone, Copy, Debug)]
pub struct WeekPoint {
    pub week_start: i64,
    pub count: i64,
}

#[derive(Clone, Debug)]
pub struct TagBreakdownRow {
    pub tag: String,
    pub added: i64,
    pub removed: i64,
}

#[derive(Clone, Debug)]
pub struct FreshSlip {
    pub marble: Marble,
    pub name: String,
}

pub fn clamp_pct(count: i64) -> f32 {
    (count as f32 / JAR_CAPACITY as f32).clamp(0.0, 1.0)
}

pub fn display_pct(count: i64) -> i32 {
    (clamp_pct(count) * 100.0).round() as i32
}

pub fn cmp_names(a: &str, b: &str) -> Ordering {
    a.to_lowercase()
        .cmp(&b.to_lowercase())
        .then_with(|| a.cmp(b))
}

impl Ledger {
    /// Restores schema-1 invariants after loading: seen flags default, last tag
    /// validated, and every person has a live chapter.
    pub fn normalize(&mut self) {
        self.schema = 1;
        if let Some(tag) = self.last_tag.take() {
            self.last_tag = valid_tag(&tag).then_some(tag);
        }
        let now = now_ms();
        let missing: Vec<(String, i64)> = self
            .people
            .iter()
            .filter(|p| !self.has_live_chapter(&p.id))
            .map(|p| (p.id.clone(), p.created_at))
            .collect();
        for (person_id, created_at) in missing {
            let chapter = Chapter {
                id: uid(now),
                person_id,
                index: 0,
                opened_at: created_at,
                closed_at: None,
                final_count: 0,
            };
            self.chapters.push(chapter);
        }
    }

    pub fn person(&self, id: &str) -> Option<&Person> {
        self.people.iter().find(|p| p.id == id)
    }

    pub fn chapters_for(&self, person_id: &str) -> Vec<&Chapter> {
        let mut out: Vec<&Chapter> = self
            .chapters
            .iter()
            .filter(|c| c.person_id == person_id)
            .collect();
        out.sort_by_key(|c| c.index);
        out
    }

    pub fn has_live_chapter(&self, person_id: &str) -> bool {
        self.chapters
            .iter()
            .any(|c| c.person_id == person_id && c.closed_at.is_none())
    }

    pub fn live_chapter(&self, person_id: &str) -> Option<&Chapter> {
        self.chapters
            .iter()
            .filter(|c| c.person_id == person_id && c.closed_at.is_none())
            .max_by_key(|c| c.index)
    }

    pub fn live_chapter_id(&self, person_id: &str) -> Option<&str> {
        self.live_chapter(person_id).map(|c| c.id.as_str())
    }

    fn ensure_live_chapter(&mut self, person_id: &str, now: i64) -> String {
        if let Some(id) = self.live_chapter_id(person_id) {
            return id.to_owned();
        }
        let id = uid(now);
        self.chapters.push(Chapter {
            id: id.clone(),
            person_id: person_id.to_owned(),
            index: 0,
            opened_at: now,
            closed_at: None,
            final_count: 0,
        });
        id
    }

    pub fn add_person(&mut self, name: &str) -> Result<Person, &'static str> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("Name is required");
        }
        let now = now_ms();
        let person = Person {
            id: uid(now),
            name: trimmed.to_owned(),
            created_at: now,
        };
        self.people.push(person.clone());
        self.chapters.push(Chapter {
            id: uid(now),
            person_id: person.id.clone(),
            index: 0,
            opened_at: now,
            closed_at: None,
            final_count: 0,
        });
        Ok(person)
    }

    pub fn rename_person(&mut self, id: &str, name: &str) -> Result<bool, &'static str> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("Name is required");
        }
        let Some(person) = self.people.iter_mut().find(|p| p.id == id) else {
            return Ok(false);
        };
        person.name = trimmed.to_owned();
        Ok(true)
    }

    pub fn remove_person(&mut self, id: &str) -> bool {
        let before = self.people.len();
        self.people.retain(|p| p.id != id);
        self.chapters.retain(|c| c.person_id != id);
        self.marbles.retain(|m| m.person_id != id);
        self.people.len() != before
    }

    pub fn chapter_count(&self, chapter_id: &str) -> i64 {
        self.marbles
            .iter()
            .filter(|m| m.chapter_id == chapter_id)
            .map(|m| i64::from(m.delta))
            .sum()
    }

    pub fn live_count(&self, person_id: &str) -> i64 {
        self.live_chapter_id(person_id)
            .map(|cid| self.chapter_count(cid))
            .unwrap_or(0)
    }

    /// `(count, pct)` for a chapter, or for the live chapter when `chapter_id` is None.
    pub fn jar_stats(&self, person_id: &str, chapter_id: Option<&str>) -> (i64, f32) {
        let count = match chapter_id {
            Some(cid) => self.chapter_count(cid),
            None => self.live_count(person_id),
        };
        (count, clamp_pct(count))
    }

    pub fn add_marble(
        &mut self,
        person_id: &str,
        delta: i8,
        reason: &str,
        tag: &str,
        now: i64,
    ) -> Option<Marble> {
        if !self.people.iter().any(|p| p.id == person_id) {
            return None;
        }
        let chapter_id = self.ensure_live_chapter(person_id, now);
        let live_index = self
            .chapters
            .iter()
            .find(|c| c.id == chapter_id)
            .map(|c| c.index)
            .unwrap_or(0);
        let marble = Marble {
            id: uid(now),
            person_id: person_id.to_owned(),
            chapter_id: chapter_id.clone(),
            delta: if delta >= 0 { 1 } else { -1 },
            reason: reason.trim().to_owned(),
            braving_tag: tag.trim().to_owned(),
            ts: now,
        };
        self.marbles.push(marble.clone());

        // Chapter close is add-only: only a kept marble reaching the capacity
        // closes the live chapter and opens the next one.
        if marble.delta == 1 {
            let count = self.chapter_count(&chapter_id);
            if count >= JAR_CAPACITY {
                if let Some(chapter) = self.chapters.iter_mut().find(|c| c.id == chapter_id) {
                    chapter.closed_at = Some(now);
                    chapter.final_count = count;
                }
                self.chapters.push(Chapter {
                    id: uid(now),
                    person_id: person_id.to_owned(),
                    index: live_index + 1,
                    opened_at: now,
                    closed_at: None,
                    final_count: 0,
                });
            }
        }
        Some(marble)
    }

    pub fn update_marble(&mut self, id: &str, reason: &str, tag: &str, delta: i8) -> bool {
        let Some(marble) = self.marbles.iter_mut().find(|m| m.id == id) else {
            return false;
        };
        marble.reason = reason.trim().to_owned();
        marble.braving_tag = tag.trim().to_owned();
        marble.delta = if delta >= 0 { 1 } else { -1 };
        true
    }

    pub fn remove_marble(&mut self, id: &str) -> bool {
        let before = self.marbles.len();
        self.marbles.retain(|m| m.id != id);
        self.marbles.len() != before
    }

    /// Live-chapter marbles, newest first, with optional paging.
    pub fn list_marbles(
        &self,
        person_id: &str,
        chapter_id: Option<&str>,
        limit: Option<usize>,
        offset: usize,
    ) -> Vec<Marble> {
        let Some(cid) = chapter_id
            .map(str::to_owned)
            .or_else(|| self.live_chapter_id(person_id).map(str::to_owned))
        else {
            return Vec::new();
        };
        let mut rows: Vec<Marble> = self
            .marbles
            .iter()
            .filter(|m| m.person_id == person_id && m.chapter_id == cid)
            .cloned()
            .collect();
        rows.sort_by(|a, b| b.ts.cmp(&a.ts).then_with(|| b.id.cmp(&a.id)));
        let iter = rows.into_iter().skip(offset);
        match limit {
            Some(n) => iter.take(n).collect(),
            None => iter.collect(),
        }
    }

    fn rows_with_activity(&self) -> Vec<PersonRow> {
        let mut latest: std::collections::HashMap<&str, i64> = std::collections::HashMap::new();
        for m in &self.marbles {
            let entry = latest.entry(m.person_id.as_str()).or_insert(m.ts);
            if m.ts > *entry {
                *entry = m.ts;
            }
        }
        self.people
            .iter()
            .map(|p| {
                let (count, pct) = self.jar_stats(&p.id, None);
                PersonRow {
                    id: p.id.clone(),
                    name: p.name.clone(),
                    count,
                    pct,
                    activity: latest.get(p.id.as_str()).copied().unwrap_or(p.created_at),
                }
            })
            .collect()
    }

    pub fn people_with_counts(&self, sort: SortKey) -> Vec<PersonRow> {
        let mut rows = self.rows_with_activity();
        sort_rows(&mut rows, sort);
        rows
    }

    /// Shelf rows for the current search query and sort order.
    ///
    /// Mirrors the old shelf's two paths: a query with a non-recent sort
    /// filters the name-sorted rows and re-sorts (fullest uses count then name);
    /// otherwise rows are sorted first and filtered in place.
    pub fn shelf_rows(&self, query: &str, sort: SortKey) -> Vec<PersonRow> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return self.people_with_counts(sort);
        }
        let matches = |row: &PersonRow| row.name.to_lowercase().contains(&q);
        if sort == SortKey::Recent {
            self.people_with_counts(sort)
                .into_iter()
                .filter(matches)
                .collect()
        } else {
            let mut rows: Vec<PersonRow> = self
                .people_with_counts(SortKey::Name)
                .into_iter()
                .filter(matches)
                .collect();
            if sort == SortKey::Fullest {
                rows.sort_by(|a, b| {
                    b.count
                        .cmp(&a.count)
                        .then_with(|| cmp_names(&a.name, &b.name))
                });
            }
            rows
        }
    }

    pub fn weekly_trend(&self, person_id: &str, weeks: usize, now: i64) -> Vec<WeekPoint> {
        let starts = week_starts(weeks, now);
        let mut out: Vec<WeekPoint> = starts
            .iter()
            .map(|&week_start| WeekPoint {
                week_start,
                count: 0,
            })
            .collect();
        for m in self.marbles.iter().filter(|m| m.person_id == person_id) {
            let ws = start_of_week(m.ts);
            if let Some(point) = out.iter_mut().find(|p| p.week_start == ws) {
                point.count += i64::from(m.delta);
            }
        }
        out
    }

    pub fn tag_breakdown(&self, person_id: &str, chapter_id: Option<&str>) -> Vec<TagBreakdownRow> {
        let Some(cid) = chapter_id
            .map(str::to_owned)
            .or_else(|| self.live_chapter_id(person_id).map(str::to_owned))
        else {
            return Vec::new();
        };
        let mut rows: Vec<TagBreakdownRow> = Vec::new();
        for m in self
            .marbles
            .iter()
            .filter(|m| m.person_id == person_id && m.chapter_id == cid)
        {
            let label = tag_label(&m.braving_tag);
            let row = match rows.iter_mut().find(|r| r.tag == label) {
                Some(row) => row,
                None => {
                    rows.push(TagBreakdownRow {
                        tag: label.clone(),
                        added: 0,
                        removed: 0,
                    });
                    rows.last_mut().expect("just pushed")
                }
            };
            if m.delta > 0 {
                row.added += 1;
            } else {
                row.removed += 1;
            }
        }
        rows.sort_by(|a, b| {
            b.added
                .cmp(&a.added)
                .then_with(|| b.removed.cmp(&a.removed))
                .then_with(|| a.tag.cmp(&b.tag))
        });
        rows
    }

    /// Fixed BRAVING order, then the first non-BRAVING row (usually Untagged).
    pub fn split_rows(&self, person_id: &str, chapter_id: Option<&str>) -> Vec<TagBreakdownRow> {
        let breakdown = self.tag_breakdown(person_id, chapter_id);
        let mut out = Vec::new();
        for tag in BRAVING_TAGS {
            if let Some(row) = breakdown.iter().find(|r| r.tag == tag)
                && row.added + row.removed > 0
            {
                out.push(row.clone());
            }
        }
        if let Some(row) = breakdown
            .iter()
            .find(|r| !BRAVING_TAGS.contains(&r.tag.as_str()) && r.added + r.removed > 0)
        {
            out.push(row.clone());
        }
        out
    }

    /// Live-chapter marbles across the shelf `rows` logged in the last rising
    /// 7×24h, newest first, at most 6. Used by the shelf week ribbon.
    pub fn fresh_slips(&self, rows: &[PersonRow], now: i64) -> Vec<FreshSlip> {
        let cutoff = now - WEEK_MS;
        let mut out = Vec::new();
        for row in rows {
            let Some(cid) = self.live_chapter_id(&row.id) else {
                continue;
            };
            for m in self
                .marbles
                .iter()
                .filter(|m| m.person_id == row.id && m.chapter_id == cid && m.ts >= cutoff)
            {
                out.push(FreshSlip {
                    marble: m.clone(),
                    name: row.name.clone(),
                });
            }
        }
        out.sort_by(|a, b| b.marble.ts.cmp(&a.marble.ts));
        out.truncate(6);
        out
    }

    /// Hues for the shelf board dots: live-chapter marbles newest first, up to
    /// `count.max(0)` entries.
    pub fn live_hues(&self, person_id: &str, count: i64) -> Vec<String> {
        let take = count.max(0) as usize;
        self.list_marbles(person_id, None, Some(take), 0)
            .into_iter()
            .map(|m| m.braving_tag)
            .collect()
    }

    /// Set a soft-default last tag if it is one of the seven BRAVING tags.
    pub fn remember_last_tag(&mut self, tag: &str) {
        let trimmed = tag.trim();
        if valid_tag(trimmed) {
            self.last_tag = Some(trimmed.to_owned());
        }
    }
}

pub fn sort_rows(rows: &mut [PersonRow], sort: SortKey) {
    match sort {
        SortKey::Recent => rows.sort_by(|a, b| {
            b.activity
                .cmp(&a.activity)
                .then_with(|| cmp_names(&a.name, &b.name))
        }),
        SortKey::Fullest => rows.sort_by(|a, b| {
            b.pct
                .total_cmp(&a.pct)
                .then_with(|| b.count.cmp(&a.count))
                .then_with(|| cmp_names(&a.name, &b.name))
        }),
        SortKey::Name => {
            rows.sort_by(|a, b| cmp_names(&a.name, &b.name).then_with(|| b.count.cmp(&a.count)))
        }
    }
}

pub fn vessel_hint(count: i64) -> String {
    if count <= 0 {
        "Empty jar — every marble starts with a small kept promise. Log it below: a few words and one tag."
            .to_owned()
    } else if count >= JAR_CAPACITY {
        "A full jar. That's deep trust — keep tending it.".to_owned()
    } else {
        format!("{} marbles to a full jar.", JAR_CAPACITY - count)
    }
}

pub fn remove_confirm_copy(name: &str, count: i64) -> String {
    if count > 0 {
        let unit = if count == 1 { "marble" } else { "marbles" };
        format!(
            "Lift {name} off the shelf? Their {count} {unit} — every reason and tag — go with them. They'll wait just off the shelf for a few moments in case you change your mind."
        )
    } else {
        format!(
            "Lift {name} off the shelf? Their jar is empty. They'll wait just off the shelf for a few moments in case you change your mind."
        )
    }
}

pub fn chapter_banner_copy(index: i64, final_count: i64) -> String {
    let unit = if final_count == 1 {
        "marble"
    } else {
        "marbles"
    };
    let ending = if final_count >= JAR_CAPACITY {
        " — a full jar of trust. Worth sitting with."
    } else {
        "."
    };
    format!(
        "Jar no. {} closed with {final_count} {unit}{ending} Revisiting for reflection — nothing can be added here.",
        index + 1
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_ledger() -> Ledger {
        let mut ledger = Ledger::default();
        let maya = ledger.add_person("Maya").unwrap();
        let devon = ledger.add_person("Devon").unwrap();
        let now = now_ms();
        ledger
            .add_marble(&maya.id, 1, "remembered the thing", "Integrity", now)
            .unwrap();
        ledger
            .add_marble(&maya.id, -1, "late again", "Reliability", now + 1)
            .unwrap();
        ledger
            .add_marble(&devon.id, 1, "kept the plan", "Vault", now + 2)
            .unwrap();
        ledger
    }

    #[test]
    fn counts_can_go_negative_and_pct_clamps_to_zero() {
        let mut ledger = Ledger::default();
        let p = ledger.add_person("Sam").unwrap();
        let now = now_ms();
        ledger
            .add_marble(&p.id, -1, "broke it", "Vault", now)
            .unwrap();
        let (count, pct) = ledger.jar_stats(&p.id, None);
        assert_eq!(count, -1);
        assert_eq!(pct, 0.0);
        assert_eq!(display_pct(count), 0);
    }

    #[test]
    fn twentieth_kept_marble_closes_chapter_and_opens_next() {
        let mut ledger = Ledger::default();
        let p = ledger.add_person("Maya").unwrap();
        let base = now_ms();
        for i in 0..19 {
            ledger
                .add_marble(&p.id, 1, "kept", "Boundaries", base + i)
                .unwrap();
        }
        assert!(ledger.live_chapter(&p.id).unwrap().closed_at.is_none());
        let last = ledger
            .add_marble(&p.id, 1, "twentieth", "Boundaries", base + 19)
            .unwrap();
        let chapters = ledger.chapters_for(&p.id);
        assert_eq!(chapters.len(), 2);
        assert_eq!(chapters[0].closed_at, Some(base + 19));
        assert_eq!(chapters[0].final_count, 20);
        assert_eq!(chapters[1].index, 1);
        assert!(chapters[1].closed_at.is_none());
        assert_eq!(last.chapter_id, chapters[0].id);
        assert_eq!(ledger.live_count(&p.id), 0);
    }

    #[test]
    fn removal_never_closes_or_reopens_chapters() {
        let mut ledger = Ledger::default();
        let p = ledger.add_person("Maya").unwrap();
        let base = now_ms();
        for i in 0..20 {
            ledger
                .add_marble(&p.id, 1, "kept", "Vault", base + i)
                .unwrap();
        }
        let live_id = ledger.live_chapter_id(&p.id).unwrap().to_owned();
        let m = ledger
            .add_marble(&p.id, -1, "broke", "Vault", base + 20)
            .unwrap();
        assert_eq!(m.chapter_id, live_id);
        assert_eq!(ledger.live_count(&p.id), -1);
        assert_eq!(ledger.chapters_for(&p.id).len(), 2);
    }

    #[test]
    fn search_sort_breakdown_and_ribbon() {
        let ledger = test_ledger();
        let rows = ledger.shelf_rows("may", SortKey::Recent);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].name, "Maya");
        let fullest = ledger.shelf_rows("", SortKey::Fullest);
        assert!(fullest[0].pct >= fullest[1].pct);
        assert_eq!(fullest[0].name, "Devon");
        let split = ledger.split_rows(&rows[0].id, None);
        assert_eq!(split.len(), 2);
        let fresh = ledger.fresh_slips(&fullest, now_ms());
        assert_eq!(fresh.len(), 3);
        assert!(fresh.windows(2).all(|w| w[0].marble.ts >= w[1].marble.ts));
    }

    #[test]
    fn update_marble_crossing_capacity_does_not_close_chapter() {
        let mut ledger = Ledger::default();
        let p = ledger.add_person("Maya").unwrap();
        let base = now_ms();
        let mut ids = Vec::new();
        for i in 0..19 {
            ids.push(
                ledger
                    .add_marble(&p.id, 1, "kept", "Generosity", base + i)
                    .unwrap()
                    .id,
            );
        }
        let broke = ledger
            .add_marble(&p.id, -1, "broke", "Generosity", base + 19)
            .unwrap()
            .id;
        assert_eq!(ledger.live_count(&p.id), 18);
        ledger.update_marble(&broke, "actually kept", "Generosity", 1);
        assert_eq!(ledger.live_count(&p.id), 20);
        ledger.update_marble(&ids[0], "still kept", "Generosity", 1);
        assert_eq!(ledger.live_count(&p.id), 20);
        assert_eq!(ledger.chapters_for(&p.id).len(), 1);
    }
}
