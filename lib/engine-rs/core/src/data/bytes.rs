// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A read-only file's bytes as the owner hands them in: read into the heap, or shared with whoever keeps them
//! (a mapping the binding made, whose unsafe stays there).

use std::ops::Deref;
use std::sync::Arc;

/// A file's bytes, owned or shared; cloning a shared one clones the handle, not the bytes.
#[derive(Clone)]
pub enum Bytes {
    Owned(Vec<u8>),
    Shared(Arc<dyn AsRef<[u8]> + Send + Sync>),
}

impl Deref for Bytes {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        match self {
            Bytes::Owned(b) => b,
            Bytes::Shared(b) => (**b).as_ref(),
        }
    }
}

impl From<Vec<u8>> for Bytes {
    fn from(v: Vec<u8>) -> Self {
        Bytes::Owned(v)
    }
}

impl std::fmt::Debug for Bytes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Bytes({})", self.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Held(Vec<u8>);

    impl AsRef<[u8]> for Held {
        fn as_ref(&self) -> &[u8] {
            &self.0
        }
    }

    #[test]
    fn owned_and_shared_read_the_same() {
        let owned = Bytes::from(vec![1, 2, 3]);
        let shared = Bytes::Shared(Arc::new(Held(vec![1, 2, 3])));
        assert_eq!(&*owned, &*shared);
        let again = shared.clone();
        assert!(std::ptr::eq(again.as_ptr(), shared.as_ptr()), "a clone shares the bytes");
        assert_eq!(format!("{owned:?}"), "Bytes(3)");
    }
}
