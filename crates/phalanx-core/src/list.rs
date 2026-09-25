//! A fixed-capacity vector of `Copy` values that never allocates.

use core::fmt;
use core::hash::{Hash, Hasher};

/// At most `N` values stored inline. Equality and hashing look only at the live values, so two lists
/// with the same contents are equal whatever their unused slots hold.
#[derive(Clone, Copy)]
pub(crate) struct List<T: Copy + Default, const N: usize> {
    len: u8,
    items: [T; N],
}

impl<T: Copy + Default, const N: usize> List<T, N> {
    const CAPACITY_FITS_A_U8: () = assert!(N <= u8::MAX as usize);

    /// An empty list.
    pub(crate) fn new() -> Self {
        let () = Self::CAPACITY_FITS_A_U8;
        List { len: 0, items: [T::default(); N] }
    }

    /// The number of values.
    #[cfg_attr(not(test), expect(dead_code, reason = "positions are parsed from slice S7 on"))]
    pub(crate) fn len(&self) -> usize {
        usize::from(self.len)
    }

    /// Whether there are no values.
    #[cfg_attr(not(test), expect(dead_code, reason = "positions are parsed from slice S7 on"))]
    pub(crate) fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The values.
    pub(crate) fn as_slice(&self) -> &[T] {
        &self.items[..usize::from(self.len)]
    }

    /// The values, mutably.
    pub(crate) fn as_mut_slice(&mut self) -> &mut [T] {
        &mut self.items[..usize::from(self.len)]
    }

    /// Appends a value. Returns false, leaving the list unchanged, when it is full.
    pub(crate) fn push(&mut self, value: T) -> bool {
        let Some(slot) = self.items.get_mut(usize::from(self.len)) else { return false };
        *slot = value;
        self.len += 1;
        true
    }

    /// Keeps only the values for which `keep` returns true, in their order.
    #[cfg_attr(not(test), expect(dead_code, reason = "combat removes pieces from slice S14 on"))]
    pub(crate) fn retain(&mut self, mut keep: impl FnMut(&T) -> bool) {
        let mut kept = 0;
        for i in 0..usize::from(self.len) {
            let value = self.items[i];
            if keep(&value) {
                self.items[kept] = value;
                kept += 1;
            }
        }
        self.len = u8::try_from(kept).unwrap_or(self.len);
    }
}

impl<T: Copy + Default, const N: usize> Default for List<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Copy + Default + PartialEq, const N: usize> PartialEq for List<T, N> {
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl<T: Copy + Default + Eq, const N: usize> Eq for List<T, N> {}

impl<T: Copy + Default + Hash, const N: usize> Hash for List<T, N> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_slice().hash(state);
    }
}

impl<T: Copy + Default + fmt::Debug, const N: usize> fmt::Debug for List<T, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.as_slice()).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::hash_map::DefaultHasher;

    fn hash_of<T: Hash>(value: &T) -> u64 {
        let mut h = DefaultHasher::new();
        value.hash(&mut h);
        h.finish()
    }

    #[test]
    fn push_until_full() {
        let mut list: List<u8, 3> = List::new();
        assert!(list.is_empty());
        assert!(list.push(7) && list.push(8) && list.push(9));
        assert!(!list.push(10), "a full list refuses");
        assert_eq!(list.as_slice(), &[7, 8, 9]);
        assert_eq!(list.len(), 3);
    }

    #[test]
    fn retain_keeps_order() {
        let mut list: List<u8, 5> = List::new();
        for v in [5, 1, 4, 2, 3] {
            assert!(list.push(v));
        }
        list.retain(|v| v % 2 == 1);
        assert_eq!(list.as_slice(), &[5, 1, 3]);
        list.as_mut_slice().sort_unstable();
        assert_eq!(list.as_slice(), &[1, 3, 5]);
    }

    #[test]
    fn equality_and_hashing_ignore_unused_slots() {
        let mut a: List<u8, 4> = List::new();
        for v in [1, 2, 3] {
            assert!(a.push(v));
        }
        a.retain(|&v| v != 3);
        let mut b: List<u8, 4> = List::new();
        assert!(b.push(1) && b.push(2));
        assert_eq!(a, b);
        assert_eq!(hash_of(&a), hash_of(&b));
        assert_eq!(format!("{a:?}"), "[1, 2]");
    }
}
