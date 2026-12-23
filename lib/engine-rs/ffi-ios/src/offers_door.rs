//! What the idle bar offers for the text before the cursor: the sum just written worked out, its `=` typed or not
//! (youmo-board's `calculation`).

use youmo_board::calculation;

/// How much of the text before the cursor is read for a sum, as Android's `CALCULATION_CHARS`.
const CALCULATION_CHARS: usize = 128;

/// [sum] as written, its `=` too where typed, worked out to [result]: 「6」 puts [result] in its place, 「3+3=6」
/// [appended] after it.
#[derive(Debug, PartialEq, Eq, uniffi::Record)]
pub struct WorkedSum {
    pub result: String,
    pub sum: String,
    pub appended: String,
}

/// The sum that [before] ends with, its `=` just typed or not, [after] the text past the cursor (none: not known); none
/// in a password's field, nor where [after] goes on with it (`10*2|5`). Only the end of [before] is
/// read, as on Android: a sum at the very start of a read that fills it may have lost its first digits.
#[uniffi::export]
pub fn worked_sum(before: String, after: Option<String>, password: bool) -> Option<WorkedSum> {
    crate::panics::calm(
        || None,
        || {
            let units: Vec<u16> = before.encode_utf16().collect();
            let worked = calculation::read(
                password,
                false,
                CALCULATION_CHARS,
                |n| Some(units[units.len().saturating_sub(n)..].to_vec()),
                || after.and_then(|a| a.encode_utf16().next()),
            )?;
            let appended = worked.appended();
            Some(WorkedSum { result: worked.result, sum: String::from_utf16_lossy(&worked.sum), appended })
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sum_just_written_is_worked_out_after_text_before_it() {
        let w = worked_sum("价格12*3.5=".into(), None, false).unwrap();
        assert_eq!((w.result.as_str(), w.sum.as_str(), w.appended.as_str()), ("42", "12*3.5=", "42"));
        assert_eq!(worked_sum("12*3.5=".into(), None, true), None, "a password");
        let w = worked_sum("12*3.5".into(), Some("元".into()), false).unwrap();
        assert_eq!((w.result.as_str(), w.sum.as_str(), w.appended.as_str()), ("42", "12*3.5", "=42"), "no = yet");
        assert_eq!(worked_sum("2024-12-18".into(), None, false), None, "a date");
        assert_eq!(worked_sum("10*2".into(), Some("5".into()), false), None, "the cursor mid-number");
    }

    #[test]
    fn a_sum_at_the_start_of_a_full_read_offers_nothing() {
        let long = format!("{}+1=", "1".repeat(CALCULATION_CHARS));
        assert_eq!(worked_sum(long, None, false), None);
    }
}
