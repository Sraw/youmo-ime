//! The page a window shows as it opens.

use std::sync::{Mutex, PoisonError};

/// The one asked for last: a page still loading does not hear of another, and asks for this as it is ready.
pub struct First(Mutex<&'static str>);

impl First {
    pub fn new(page: &'static str) -> First {
        First(Mutex::new(page))
    }

    pub fn is(&self, page: &'static str) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = page;
    }

    pub fn page(&self) -> &'static str {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_asked_for_before_the_window_is_ready_is_the_one_it_opens_with() {
        let first = First::new("home");
        assert_eq!(first.page(), "home");
        first.is("add");
        assert_eq!(
            (first.page(), first.page()),
            ("add", "add"),
            "however often the page asks"
        );
    }
}
