//! Stable FNV-1a widget ID generation and ID stack.

/// Unique identifier for an immediate-mode widget or animation track.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Id(pub u64);

impl Id {
    pub const NONE: Self = Self(0);

    /// Creates a root ID from a string label using 64-bit FNV-1a.
    #[inline]
    pub fn new(label: &str) -> Self {
        Self(fnv1a_hash(0xcbf2_9ce4_8422_2325, label.as_bytes()))
    }

    /// Derives a child ID by mixing a string label into this ID.
    #[inline]
    pub fn with(self, label: &str) -> Self {
        let h = fnv1a_hash(self.0 ^ 0x9e37_79b9_7f4a_7c15, label.as_bytes());
        Self(if h == 0 { 1 } else { h })
    }

    /// Derives a child ID by mixing an integer index into this ID.
    #[inline]
    pub fn with_index(self, index: usize) -> Self {
        let h = fnv1a_hash(self.0 ^ 0x517c_c1b7_2722_0a95, &index.to_le_bytes());
        Self(if h == 0 { 1 } else { h })
    }

    #[inline]
    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }
}

#[inline]
fn fnv1a_hash(mut hash: u64, bytes: &[u8]) -> u64 {
    const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}
