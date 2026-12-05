//! Deterministic abstract heap model with hard caps.

use core::fmt;

/// Heap region names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeapRegion {
    /// Young generation.
    Young,
    /// Old generation.
    Old,
    /// Large object space.
    Large,
    /// Code metadata.
    Code,
    /// External buffers.
    External,
}

impl HeapRegion {
    /// Text label.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Young => "young",
            Self::Old => "old",
            Self::Large => "large",
            Self::Code => "code",
            Self::External => "external",
        }
    }
}

/// Region accounting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionState {
    /// Capacity bytes.
    pub capacity: u64,
    /// Used bytes.
    pub used: u64,
}

impl RegionState {
    /// Available bytes.
    pub const fn available(&self) -> u64 {
        self.capacity.saturating_sub(self.used)
    }
}

/// Fixed abstract heap with five regions.
pub struct Heap {
    regions: [RegionState; 5],
    oom_count: u32,
}

impl Heap {
    /// Create a heap with a total capacity divided among regions.
    pub const fn new(young: u64, old: u64, large: u64, code: u64, external: u64) -> Self {
        Self {
            regions: [
                RegionState {
                    capacity: young,
                    used: 0,
                },
                RegionState {
                    capacity: old,
                    used: 0,
                },
                RegionState {
                    capacity: large,
                    used: 0,
                },
                RegionState {
                    capacity: code,
                    used: 0,
                },
                RegionState {
                    capacity: external,
                    used: 0,
                },
            ],
            oom_count: 0,
        }
    }

    /// Allocate bytes in a region.
    pub fn alloc(&mut self, region: HeapRegion, bytes: u64) -> bool {
        let index = region as usize;
        if self.regions[index].available() < bytes {
            self.oom_count = self.oom_count.saturating_add(1);
            return false;
        }
        self.regions[index].used += bytes;
        true
    }

    /// Free bytes in a region.
    pub fn free(&mut self, region: HeapRegion, bytes: u64) {
        let index = region as usize;
        self.regions[index].used = self.regions[index].used.saturating_sub(bytes);
    }

    /// Used bytes in a region.
    pub const fn used(&self, region: HeapRegion) -> u64 {
        self.regions[region as usize].used
    }

    /// Total used bytes.
    pub fn total_used(&self) -> u64 {
        self.regions.iter().map(|region| region.used).sum()
    }

    /// Total capacity.
    pub fn total_capacity(&self) -> u64 {
        self.regions.iter().map(|region| region.capacity).sum()
    }

    /// OOM count.
    pub const fn oom_count(&self) -> u32 {
        self.oom_count
    }

    /// Write as text.
    pub fn write_text(&self, out: &mut impl fmt::Write) -> fmt::Result {
        writeln!(
            out,
            "heap|{}|{}|oom|{}",
            self.total_used(),
            self.total_capacity(),
            self.oom_count
        )?;
        for (index, region) in self.regions.iter().enumerate() {
            let name = match index {
                0 => "young",
                1 => "old",
                2 => "large",
                3 => "code",
                _ => "external",
            };
            writeln!(out, "{}|{}|{}", name, region.used, region.capacity)?;
        }
        Ok(())
    }
}

impl Default for Heap {
    fn default() -> Self {
        Self::new(256 * 1024, 1024 * 1024, 256 * 1024, 128 * 1024, 256 * 1024)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::TextSink;

    #[test]
    fn heap_caps_and_oom() {
        let mut heap = Heap::new(10, 0, 0, 0, 0);
        assert!(heap.alloc(HeapRegion::Young, 10));
        assert!(!heap.alloc(HeapRegion::Young, 1));
        assert_eq!(heap.oom_count(), 1);
        heap.free(HeapRegion::Young, 4);
        assert!(heap.alloc(HeapRegion::Young, 4));
    }

    #[test]
    fn heap_renders() {
        let mut heap = Heap::default();
        heap.alloc(HeapRegion::Old, 100);
        let mut sink = TextSink::<512>::new();
        heap.write_text(&mut sink).unwrap();
        assert!(sink.as_str().contains("heap|100|"));
        assert!(sink.as_str().contains("old|100|"));
    }
}
