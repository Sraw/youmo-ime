//! What the idle bar offers for the text before the cursor: the sum just written worked out (youmo-board's
//! `calculation`).

use youmo_board::calculation;

/// How much of the text before the cursor is read for a sum, as Android's `CALCULATION_CHARS`.
const CALCULATION_CHARS: usize = 128;

/// [sum] as written, its `=` too, worked out to [result].
#[derive(Debug, PartialEq, Eq, uniffi::Record)]
pub struct WorkedSum {
    pub result: String,
    pub sum: String,
}

/// The sum that [before] ends with, its `=` just typed; none in a password's field. Only the end of [before] is read,
/// as on Android: a sum at the very start of a read that fills it may have lost its first digits.
#[uniffi::export]
pub fn worked_sum(before: String, password: bool) -> Option<WorkedSum> {
    let units: Vec<u16> = before.encode_utf16().collect();
    let worked = calculation::read(password, false, CALCULATION_CHARS, |n| {
        Some(units[units.len().saturating_sub(n)..].to_vec())
    })?;
    Some(WorkedSum { result: worked.result, sum: String::from_utf16_lossy(&worked.sum) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sum_just_written_is_worked_out_after_text_before_it() {
        let w = worked_sum("价格12*3.5=".into(), false).unwrap();
        assert_eq!((w.result.as_str(), w.sum.as_str()), ("42", "12*3.5="));
        assert_eq!(worked_sum("12*3.5=".into(), true), None, "a password");
        assert_eq!(worked_sum("12*3.5".into(), false), None, "no = yet");
    }

    #[test]
    fn a_sum_at_the_start_of_a_full_read_offers_nothing() {
        let long = format!("{}+1=", "1".repeat(CALCULATION_CHARS));
        assert_eq!(worked_sum(long, false), None);
    }
}
