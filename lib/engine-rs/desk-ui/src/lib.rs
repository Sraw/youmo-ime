//! What a desktop shell does with the engine's answers, the same on every system: [page] what the candidate window
//! shows, [reply] and [spaces] what goes into the field, [codes] and [keys] the system's keys as the engine has them, [clicks] which of the mouse's
//! presses may have moved the cursor, [spoken] what a
//! screen reader says.

pub mod clicks;
pub mod codes;
pub mod keys;
pub mod page;
pub mod reply;
pub mod spaces;
pub mod spoken;
pub mod voice;
