//! Local persistence adapter: one versioned JSON ledger in Rune's `Prefs`.

use rune::prefs::Prefs;

use crate::app::APP_ID;
use crate::model::Ledger;

const LEDGER_KEY: &str = "ledger";

pub struct Store {
    prefs: Prefs,
    pub dirty: bool,
    pub save_error: bool,
    /// True when the backing store was persistent at startup; headless/test
    /// memory stores are not treated as a user-facing warning.
    pub persistent: bool,
    pub memory_mode: bool,
}

impl Store {
    pub fn open(headless: bool) -> (Self, Ledger) {
        let prefs = if headless {
            Prefs::memory()
        } else {
            Prefs::open(APP_ID)
        };
        let persistent = prefs.is_persistent();
        let ledger = load(&prefs);
        (
            Self {
                prefs,
                dirty: false,
                save_error: false,
                persistent,
                memory_mode: headless,
            },
            ledger,
        )
    }

    #[cfg(test)]
    pub fn memory() -> (Self, Ledger) {
        Self::open(true)
    }

    #[cfg(test)]
    pub fn memory_with(ledger: Ledger) -> Self {
        let prefs = Prefs::memory();
        let mut store = Self {
            prefs,
            dirty: false,
            save_error: false,
            persistent: false,
            memory_mode: true,
        };
        let _ = store.save(&ledger);
        store
    }

    pub fn save(&mut self, ledger: &Ledger) -> bool {
        match serde_json::to_string(ledger) {
            Ok(json) => match self.prefs.set(LEDGER_KEY, &json) {
                Ok(()) if self.prefs.last_save_ok() => {
                    self.dirty = false;
                    self.save_error = false;
                    true
                }
                _ => {
                    self.dirty = true;
                    self.save_error = true;
                    false
                }
            },
            Err(_) => {
                self.dirty = true;
                self.save_error = true;
                false
            }
        }
    }

    pub fn flush(&mut self, ledger: &Ledger) {
        if self.dirty {
            let _ = self.save(ledger);
        }
    }
}

pub fn load(prefs: &Prefs) -> Ledger {
    let Some(raw) = prefs.get::<String>(LEDGER_KEY) else {
        return Ledger::default();
    };
    let Ok(mut ledger) = serde_json::from_str::<Ledger>(&raw) else {
        return Ledger::default();
    };
    if ledger.schema != 1 {
        return Ledger::default();
    }
    ledger.normalize();
    ledger
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::SortKey;

    #[test]
    fn roundtrip_through_memory_prefs() {
        let (mut store, mut ledger) = Store::memory();
        let p = ledger.add_person("Maya").unwrap();
        ledger
            .add_marble(
                &p.id,
                1,
                "kept a small promise",
                "Integrity",
                crate::dates::now_ms(),
            )
            .unwrap();
        ledger.remember_last_tag("Integrity");
        ledger.seen.jar_tip_dismissed = true;
        assert!(store.save(&ledger));
        let loaded = load(&store.prefs);
        assert_eq!(loaded.people.len(), 1);
        assert_eq!(loaded.people[0].name, "Maya");
        assert_eq!(loaded.last_tag.as_deref(), Some("Integrity"));
        assert!(loaded.seen.jar_tip_dismissed);
        let rows = loaded.people_with_counts(SortKey::Recent);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].count, 1);
    }

    #[test]
    fn corrupt_or_unknown_schema_loads_fresh() {
        let mut prefs = Prefs::memory();
        prefs.set(LEDGER_KEY, &"{not json").unwrap();
        let ledger = load(&prefs);
        assert!(ledger.people.is_empty());
        prefs
            .set(LEDGER_KEY, &"{\"schema\":99,\"people\":[]}")
            .unwrap();
        let ledger = load(&prefs);
        assert!(ledger.people.is_empty());
    }
}
