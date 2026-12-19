//! 插入变量 (Android's TextVariableHelp.choose): each variable a text with 使用变量 can hold, and what it types now.
use youmo_board::key_slots::now_of;
use youmo_engine::phrase::TextVariables;

/// `name` bare (`year`, written `${year}` in a text) and what it types at clock (yyyyMMddHHmmss, local).
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
pub struct TextVariableRow {
    pub name: String,
    pub now: String,
}

/// In the order of Android's `TextVariables.NAMES` (its descriptions' order).
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn text_variable_rows(clock: f64) -> Vec<TextVariableRow> {
    let now = now_of(clock as i64);
    TextVariables::VARIABLES
        .iter()
        .map(|n| TextVariableRow { name: (*n).to_string(), now: TextVariables::expand(&format!("${{{n}}}"), &now) })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_variable_types_its_part_of_the_clock() {
        let rows = text_variable_rows(20_261_209_134_502.0);
        assert_eq!(rows.len(), 26);
        assert_eq!((rows[0].name.as_str(), rows[0].now.as_str()), ("year", "2026"));
        assert!(rows.iter().any(|r| r.name == "ampm_cn" && r.now == "下午"));
        assert!(rows.iter().any(|r| r.name == "lunar_month_cn" && r.now == "冬月"));
    }
}
