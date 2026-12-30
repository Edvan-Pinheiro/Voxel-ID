//! Strongly typed identifiers (newtype pattern).
//!
//! Using distinct types for every kind of ID makes it impossible to pass a
//! `ClipId` where a `BoneId` is expected — the compiler enforces it at zero cost.

/// Declares a `Copy` newtype ID wrapping a `u32` with serde support.
///
/// ```
/// vxid_core::define_id!(
///     /// Example id.
///     ExampleId
/// );
/// let a = ExampleId(3);
/// assert_eq!(a.index(), 3);
/// ```
#[macro_export]
macro_rules! define_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default,
                 serde::Serialize, serde::Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub u32);

        impl $name {
            /// Raw index of the id.
            #[inline]
            pub const fn index(self) -> usize { self.0 as usize }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}#{}", stringify!($name), self.0)
            }
        }
    };
}

/// Monotonic generator of unique ids. Never reuses a value, which keeps
/// undo/redo stable even after deletions.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct IdAllocator {
    next: u32,
}

impl IdAllocator {
    /// Creates an allocator whose first id is `start`.
    pub const fn starting_at(start: u32) -> Self {
        Self { next: start }
    }

    /// Returns a fresh raw id.
    pub fn alloc(&mut self) -> u32 {
        let id = self.next;
        self.next = self.next.wrapping_add(1);
        id
    }

    /// Ensures future ids are greater than `used` (used after deserialization).
    pub fn observe(&mut self, used: u32) {
        self.next = self.next.max(used.saturating_add(1));
    }
}
