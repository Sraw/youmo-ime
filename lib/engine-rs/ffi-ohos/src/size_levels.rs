//! The 大小与样式 page's levels: which level the stored numbers are, as the keyboard reads them (board's `nearest`,
//! Android's `LevelPick`), so the page and the keyboard never disagree.
use youmo_board::keyboard_sizes::{BOTTOM_STEPS, BottomChoice, LEVELS, Setting, bottom_choice, nearest};

/// 键盘高度's levels, 紧凑 to 很高, each its portrait % and landscape level.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn height_levels() -> Vec<Vec<i32>> {
    LEVELS.iter().map(|l| l.to_vec()).collect()
}

/// 底部边距's 无, 少, 多, each upright then turned.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn bottom_steps() -> Vec<Vec<i32>> {
    BOTTOM_STEPS.iter().map(|l| l.to_vec()).collect()
}

/// What 底部边距 not following the theme is: -1 贴底, -2 自己调, else which of [bottom_steps].
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn bottom_level(portrait: i32, landscape: i32, flush: bool) -> i32 {
    match bottom_choice(&Setting { follow: false, portrait, landscape }, flush, [None; 2]) {
        BottomChoice::Theme | BottomChoice::Flush => -1,
        BottomChoice::Own => -2,
        BottomChoice::Step(i) => i as i32,
    }
}

/// The one of [levels] nearest [held] (a tie goes to the earlier); -1 where they are not all as long as [held] (two to
/// four numbers: 振动强度's four).
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn nearest_level(held: Vec<i32>, levels: Vec<Vec<i32>>) -> i32 {
    match held.len() {
        2 => pick::<2>(&held, &levels),
        3 => pick::<3>(&held, &levels),
        4 => pick::<4>(&held, &levels),
        _ => None,
    }
    .and_then(|i| i32::try_from(i).ok())
    .unwrap_or(-1)
}

fn pick<const N: usize>(held: &[i32], levels: &[Vec<i32>]) -> Option<usize> {
    let held: [i32; N] = held.try_into().ok()?;
    let levels = levels.iter().map(|l| <[i32; N]>::try_from(l.as_slice()).ok()).collect::<Option<Vec<_>>>()?;
    (!levels.is_empty()).then(|| nearest(held, &levels))
}

#[cfg(test)]
mod tests {
    use super::*;

    // @Uat("ST-402")
    #[test]
    fn a_distance_from_the_edge_is_no_step() {
        assert_eq!((bottom_level(0, 0, true), bottom_level(56, 48, true)), (-1, -2));
        let steps = bottom_steps();
        assert_eq!(steps.iter().map(|s| bottom_level(s[0], s[1], false)).collect::<Vec<_>>(), [0, 1, 2]);
    }

    #[test]
    fn a_stored_height_reads_as_its_nearest_level_and_what_does_not_fit_as_none() {
        assert_eq!(nearest_level(vec![30, 49], height_levels()), 2, "标准");
        assert_eq!(nearest_level(vec![23, 38], height_levels()), 0, "an old 23% / 38% is 紧凑");
        let bottom = vec![vec![0, 0, 1], vec![0, 0, 0], vec![8, 4, 0], vec![20, 12, 0]];
        assert_eq!(nearest_level(vec![0, 0, 1], bottom.clone()), 0, "贴底");
        assert_eq!(nearest_level(vec![9, 4, 0], bottom), 2);
        assert_eq!(nearest_level(vec![1, 2], vec![vec![1, 2, 3]]), -1);
        assert_eq!(nearest_level(vec![1], vec![vec![1]]), -1);
        assert_eq!(nearest_level(vec![1, 2], vec![]), -1);
        let buzz = vec![vec![0, 0, 0, 0], vec![10, 20, 60, 90], vec![20, 30, 128, 160], vec![35, 45, 220, 255]];
        assert_eq!(nearest_level(vec![35, 45, 220, 255], buzz.clone()), 3, "强");
        assert_eq!(nearest_level(vec![0, 0, 0, 0], buzz), 0, "系统默认");
    }
}
