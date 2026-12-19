//! What a desktop text service and the engine's process say to each other. The text service (a Windows TSF DLL; on
//! macOS and Linux a client of the same messages) lives in every program that takes text, so this crate has no
//! dependencies and knows no engine: [message] is what is said and its bytes, [link] the caller's side of a call, its
//! timeout and what happens to keys while no engine answers.

pub mod link;
pub mod message;

/// The messages' version; an engine also hears the one before ([speaks]).
pub const PROTO: u16 = 4;

// the oldest whose messages this build reads: none before was released
const OLDEST: u16 = 3;

/// Whether this build's engine hears a caller of `proto`: its own version and the one before, since programs opened
/// before an update keep the old text service loaded.
pub fn speaks(proto: u16) -> bool {
    proto >= OLDEST && (proto == PROTO || proto + 1 == PROTO)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_engine_hears_test_2s_text_service_and_an_older_engine_refuses_this_one() {
        // 3: 0.8.0-test.2, whose engine would read this version's longer keys as no message
        assert!(super::speaks(3) && super::speaks(4));
        assert!(!super::speaks(2) && !super::speaks(5));
        assert_eq!(super::PROTO, 4);
    }
}
