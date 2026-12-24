//! What a desktop text service and the engine's process say to each other. The text service (a Windows TSF DLL; on
//! macOS and Linux a client of the same messages) lives in every program that takes text, so this crate has no
//! dependencies and knows no engine: [message] is what is said and its bytes, [link] the caller's side of a call, its
//! timeout and what happens to keys while no engine answers, [long] what is longer than a frame.

pub mod link;
pub mod long;
pub mod message;

/// The messages' version; an engine also hears older ones ([speaks]).
pub const PROTO: u16 = 7;

// the oldest whose messages this build reads: none before was given out
const OLDEST: u16 = 3;

/// Whether this build's engine hears a caller of `proto`: programs opened before an update keep the old text service
/// loaded.
pub fn speaks(proto: u16) -> bool {
    (OLDEST..=PROTO).contains(&proto)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_engine_hears_every_test_versions_text_service_and_an_older_engine_refuses_this_one() {
        // 3: 0.8.0-test.2, 4: test.3 and test.4, 5: test.5 and test.6, 6: given to nobody, has no Before; what an engine reads as no message ends the connection
        assert!(super::speaks(3) && super::speaks(4) && super::speaks(5) && super::speaks(6) && super::speaks(7));
        assert!(!super::speaks(2) && !super::speaks(8));
        assert_eq!(super::PROTO, 7);
    }
}
