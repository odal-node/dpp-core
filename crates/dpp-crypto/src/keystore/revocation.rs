//! The cells a store shares with the [`KeyEntry`](super::KeyEntry)s it hands out, so that
//! an entry signs only while its store still publishes its key.
//!
//! A store keeps one cell for each key fingerprint. Every entry the store makes for that
//! key holds the same cell, and [`KeyEntry::sign`](super::KeyEntry::sign) reads it, so one
//! write to the cell reaches every one of them at its next signature. After every write the
//! store commits, it reconciles its cells with the records it now holds: a key that no
//! record holds any more was replaced, and a key that every record holding it marks revoked
//! is revoked. A file store's cells also record that the store is gone: once it is dropped
//! nothing holds its lock, so a revocation made through another handle on the file would no
//! longer reach the entry. An in-memory store's cells keep the state they had when it is
//! dropped, since no other handle can reach its keys to change them.
//!
//! A cell leaves `Live` once and never returns to it, and a state other than `Live` is
//! never replaced, so a revoked key stays reported as revoked.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

const LIVE: u8 = 0;
const REVOKED: u8 = 1;
const REMOVED: u8 = 2;
const CLOSED: u8 = 3;

/// What a cell says about its key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeyState {
    /// The store publishes the key, as current or as archived, and it may sign.
    Live,
    /// The key is revoked, and signs nothing.
    Revoked,
    /// The store replaced the key and no longer holds it, so no key set publishes it.
    Removed,
    /// The store that made the entry is gone, and a revocation would no longer reach it.
    Closed,
}

/// One key's state, shared by every entry made for it.
#[derive(Clone, Debug)]
pub(crate) struct RevocationCell(Arc<AtomicU8>);

impl RevocationCell {
    /// A cell that belongs to no store, and so is never reconciled or closed.
    pub(crate) fn standalone(revoked: bool) -> Self {
        Self(Arc::new(AtomicU8::new(if revoked {
            REVOKED
        } else {
            LIVE
        })))
    }

    /// The state now.
    pub(crate) fn state(&self) -> KeyState {
        match self.0.load(Ordering::Acquire) {
            LIVE => KeyState::Live,
            REVOKED => KeyState::Revoked,
            REMOVED => KeyState::Removed,
            _ => KeyState::Closed,
        }
    }

    /// Move a live cell to `next`. Any other state is left as it is.
    fn leave_live(&self, next: u8) {
        #[allow(
            clippy::let_underscore_must_use,
            reason = "it fails when the cell is no longer live, which is what is wanted"
        )]
        let _ = self
            .0
            .compare_exchange(LIVE, next, Ordering::AcqRel, Ordering::Acquire);
    }
}

/// The cells of one store, by key fingerprint. A registry made with [`Self::closing`]
/// closes every live cell when it is dropped, which is how an entry learns that its store
/// is gone.
///
/// Lock order: a store takes its records lock first and this mutex second, and never the
/// reverse.
pub(crate) struct RevocationRegistry {
    cells: Mutex<HashMap<String, RevocationCell>>,
    close_on_drop: bool,
}

impl RevocationRegistry {
    /// For a store whose keys another handle can change once it is dropped, as a file's
    /// can when its lock is free: the drop closes every live cell.
    pub(crate) fn closing() -> Self {
        Self {
            cells: Mutex::default(),
            close_on_drop: true,
        }
    }

    /// For a store whose keys nothing can change once it is dropped, as an in-memory
    /// store's: each cell keeps the state it has. Built where `MemoryKeyStore` is.
    #[cfg(any(test, feature = "test-utils"))]
    pub(crate) fn keeping() -> Self {
        Self {
            cells: Mutex::default(),
            close_on_drop: false,
        }
    }

    // A poisoned mutex is recovered: the map is only ever inserted into, so a thread that
    // panicked while it held the lock left the map usable.
    fn lock(&self) -> MutexGuard<'_, HashMap<String, RevocationCell>> {
        self.cells.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The cell for `fingerprint`. A key seen for the first time gets a cell in the state
    /// its record has, `revoked`; a key seen before keeps the state its cell has.
    ///
    /// A store makes the cell of a new record only after the record is in the map it
    /// reconciles against, so that a reconcile never finds a cell for a key it has not been
    /// told about.
    pub(crate) fn cell(&self, fingerprint: &str, revoked: bool) -> RevocationCell {
        self.lock()
            .entry(fingerprint.to_owned())
            .or_insert_with(|| RevocationCell::standalone(revoked))
            .clone()
    }

    /// Bring every cell in line with the records a store now holds, each given as its
    /// fingerprint and whether it is revoked. A cell whose fingerprint no record holds
    /// becomes removed, and one whose every record is revoked becomes revoked. A store
    /// calls this after each committed write, with its records lock still held.
    ///
    /// A cell that is no longer live is then let go. Its state never changes again, and
    /// every entry that holds it keeps its own reference, so it goes on refusing. A later
    /// load of a revoked record makes a new cell from the record, revoked. So a store
    /// whose keys are replaced again and again keeps a cell only for each live key.
    pub(crate) fn reconcile<'a>(&self, records: impl IntoIterator<Item = (&'a str, bool)>) {
        // Per fingerprint: whether every record that holds it is revoked.
        let mut held: HashMap<&str, bool> = HashMap::new();
        for (fingerprint, revoked) in records {
            held.entry(fingerprint)
                .and_modify(|all_revoked| *all_revoked &= revoked)
                .or_insert(revoked);
        }
        self.lock().retain(|fingerprint, cell| {
            match held.get(fingerprint.as_str()) {
                None => cell.leave_live(REMOVED),
                Some(true) => cell.leave_live(REVOKED),
                Some(false) => {}
            }
            cell.state() == KeyState::Live
        });
    }

    /// How many cells the registry holds.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.lock().len()
    }
}

impl Drop for RevocationRegistry {
    fn drop(&mut self) {
        if !self.close_on_drop {
            return;
        }
        for cell in self
            .cells
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
        {
            cell.leave_live(CLOSED);
        }
    }
}
