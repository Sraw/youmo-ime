//! 计算结果 for ArkTS: the sum just written before the cursor worked out, its `=` typed or not (the board crate's
//! `calculation`), offered on the idle bar till the cursor moves (`IdleBar`'s), and put in when tapped, as Android's
//! `KawaiiBarComponent`: 「6」 in the sum's place, 「3+3=6」 after it.
use crate::toolbar::BarFold;
use napi_derive_ohos::napi;
use youmo_board::calculation;
use youmo_board::idle_bar::Display;

/// Android's `CALCULATION_CHARS`: how much before the cursor a sum is looked for in.
pub const SUM_READ: u32 = 128;

/// [SUM_READ], for ArkTS's read.
#[napi(catch_unwind)]
pub fn sum_read() -> u32 {
    SUM_READ
}

/// What a tap puts in: `text` in place of the `replacing` before the cursor ('' for none).
#[napi(object)]
pub struct SumTaken {
    pub text: String,
    pub replacing: String,
}

#[napi]
impl BarFold {
    /// After a write ending in a digit, `)`, `%` or `=`: [before] (read for [SUM_READ] units) with a sum at its end
    /// offers its result while the cursor stays at [at]; the result, none where there is none or [after], the text past
    /// the cursor, goes on with it (`10*2|5`).
    #[napi(catch_unwind)]
    pub fn offer_sum(&mut self, before: String, after: Option<String>, at: i32) -> Option<String> {
        let units: Vec<u16> = before.encode_utf16().collect();
        // at least: the system may count a read in characters, a long one then more units
        let worked =
            calculation::of(&units, units.len() >= SUM_READ as usize, after.and_then(|a| a.encode_utf16().next()))?;
        let result = worked.result.clone();
        self.0.offer(worked, at);
        // read once the field told its cursor here: an offer not told so takes a deletion's report for a late one
        self.0.cursor_moved(at, at);
        Some(result)
    }

    /// The result the bar shows now, none where it shows no sum.
    #[napi(catch_unwind)]
    pub fn sum_shown(&self) -> Option<String> {
        (self.0.shown() == Display::Calculation)
            .then(|| self.0.calculation().map(|c| c.worked.result.clone()))
            .flatten()
    }

    /// The sum as written with the result after it, `3+3=6`, none where the bar shows no sum.
    #[napi(catch_unwind)]
    pub fn sum_written(&self) -> Option<String> {
        self.sum_shown()?;
        let worked = &self.0.calculation()?.worked;
        Some(String::from_utf16_lossy(&worked.sum) + &worked.appended())
    }

    /// The sum's length in UTF-16 units, for the read before a tap; 0 with none.
    #[napi(catch_unwind)]
    pub fn sum_length(&self) -> u32 {
        self.0.calculation().map_or(0, |c| c.worked.sum.len() as u32)
    }

    /// The field told its cursor: whether the sum went with it.
    #[napi(catch_unwind)]
    pub fn sum_cursor(&mut self, start: i32, end: i32) -> bool {
        self.0.cursor_moved(start, end)
    }

    /// 「6」 ([replaces]) or 「3+3=6」 tapped, [before] the text before the cursor as long as the sum (none where not
    /// read): what to put in, none where the sum is no longer there; the offer goes either way.
    #[napi(catch_unwind)]
    pub fn take_sum(&mut self, before: Option<String>, replaces: bool) -> Option<SumTaken> {
        let units: Option<Vec<u16>> = before.map(|b| b.encode_utf16().collect());
        let offer = self.0.calculation()?;
        let worked = &offer.worked;
        let taken = offer.still_there(units.as_deref()).then(|| SumTaken {
            text: if replaces { worked.result.clone() } else { worked.appended() },
            replacing: if replaces { String::from_utf16_lossy(&worked.sum) } else { String::new() },
        });
        self.0.drop_calculation();
        taken
    }

    /// A field started or the engine began a word: no sum is offered.
    #[napi(catch_unwind)]
    pub fn drop_sum(&mut self) -> bool {
        self.0.drop_calculation()
    }
}
