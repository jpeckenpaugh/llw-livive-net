//! Deterministic origin-scoped storage models.

use core::fmt;

use crate::text::FixedText;

/// Storage area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageKind {
    /// Cookie.
    Cookie,
    /// localStorage.
    Local,
    /// sessionStorage.
    Session,
    /// Cache entry.
    Cache,
}

impl StorageKind {
    /// Text label.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Cookie => "cookie",
            Self::Local => "local",
            Self::Session => "session",
            Self::Cache => "cache",
        }
    }
}

/// One storage record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StorageRecord {
    /// Origin.
    pub origin: FixedText<96>,
    /// Kind.
    pub kind: StorageKind,
    /// Key.
    pub key: FixedText<64>,
    /// Value.
    pub value: FixedText<160>,
    /// Creation tick.
    pub created_tick: u64,
    /// Expiry tick.
    pub expires_tick: Option<u64>,
    /// Version.
    pub version: u64,
}

/// Fixed-capacity storage.
pub struct Storage<const N: usize> {
    entries: [Option<StorageRecord>; N],
    len: usize,
    next_version: u64,
    rejected: u32,
}

impl<const N: usize> Storage<N> {
    /// Create empty storage.
    pub const fn new() -> Self {
        Self {
            entries: [None; N],
            len: 0,
            next_version: 1,
            rejected: 0,
        }
    }

    /// Set a value. Returns false when capacity is exhausted.
    #[allow(clippy::too_many_arguments)]
    pub fn set(
        &mut self,
        origin: &str,
        kind: StorageKind,
        key: &str,
        value: &str,
        created_tick: u64,
        expires_tick: Option<u64>,
    ) -> bool {
        let mut origin_text = FixedText::new();
        origin_text.set(origin);
        let mut key_text = FixedText::new();
        key_text.set(key);
        let mut value_text = FixedText::new();
        value_text.set(value);

        if let Some(slot) = self.entries.iter_mut().flatten().find(|entry| {
            entry.origin.as_str() == origin_text.as_str()
                && entry.kind == kind
                && entry.key.as_str() == key_text.as_str()
        }) {
            slot.value = value_text;
            slot.expires_tick = expires_tick;
            slot.version = self.next_version;
            self.next_version += 1;
            return true;
        }

        if self.len == N {
            self.rejected = self.rejected.saturating_add(1);
            return false;
        }
        let record = StorageRecord {
            origin: origin_text,
            kind,
            key: key_text,
            value: value_text,
            created_tick,
            expires_tick,
            version: self.next_version,
        };
        self.next_version += 1;
        self.entries[self.len] = Some(record);
        self.len += 1;
        true
    }

    /// Get a live value.
    pub fn get(&self, origin: &str, kind: StorageKind, key: &str, now: u64) -> Option<&str> {
        self.entries.iter().flatten().find_map(|entry| {
            if entry.origin.as_str() != origin || entry.kind != kind || entry.key.as_str() != key {
                return None;
            }
            if entry.expires_tick.is_some_and(|expiry| now >= expiry) {
                return None;
            }
            Some(entry.value.as_str())
        })
    }

    /// Delete a value.
    pub fn delete(&mut self, origin: &str, kind: StorageKind, key: &str) -> bool {
        if let Some(index) = self.entries.iter().position(|entry| {
            entry.is_some_and(|record| {
                record.origin.as_str() == origin
                    && record.kind == kind
                    && record.key.as_str() == key
            })
        }) {
            self.entries[index] = None;
            self.compact();
            return true;
        }
        false
    }

    /// Clear session storage.
    pub fn clear_session(&mut self) {
        for entry in &mut self.entries {
            if entry.is_some_and(|record| record.kind == StorageKind::Session) {
                *entry = None;
            }
        }
        self.compact();
    }

    /// Number of records.
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Number of rejected writes.
    pub const fn rejected(&self) -> u32 {
        self.rejected
    }

    /// Write as text.
    pub fn write_text(&self, out: &mut impl fmt::Write, now: u64) -> fmt::Result {
        writeln!(out, "storage|{}|rejected|{}", self.len, self.rejected)?;
        for entry in self.entries.iter().flatten() {
            let expired = entry.expires_tick.is_some_and(|expiry| now >= expiry);
            writeln!(
                out,
                "{}|{}|{}|{}|{}|{}|{}",
                entry.origin.as_str(),
                entry.kind.as_str(),
                entry.key.as_str(),
                entry.value.as_str(),
                entry.created_tick,
                entry.expires_tick.unwrap_or(0),
                if expired { "expired" } else { "live" }
            )?;
        }
        Ok(())
    }

    fn compact(&mut self) {
        let mut write = 0;
        for read in 0..self.len {
            if let Some(entry) = self.entries[read].take() {
                self.entries[write] = Some(entry);
                write += 1;
            }
        }
        self.len = write;
    }
}

impl<const N: usize> Default for Storage<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::TextSink;

    #[test]
    fn storage_expires_and_isolates_origins() {
        let mut storage = Storage::<4>::new();
        assert!(storage.set("a.test", StorageKind::Local, "k", "v", 0, Some(10)));
        assert_eq!(storage.get("a.test", StorageKind::Local, "k", 9), Some("v"));
        assert_eq!(storage.get("a.test", StorageKind::Local, "k", 10), None);
        assert_eq!(storage.get("b.test", StorageKind::Local, "k", 9), None);
    }

    #[test]
    fn storage_delete_and_render() {
        let mut storage = Storage::<2>::new();
        storage.set("a.test", StorageKind::Cookie, "k", "v", 1, None);
        let mut sink = TextSink::<512>::new();
        storage.write_text(&mut sink, 1).unwrap();
        assert!(sink.as_str().contains("cookie|k|v"));
        assert!(storage.delete("a.test", StorageKind::Cookie, "k"));
        assert_eq!(storage.len(), 0);
    }
}
