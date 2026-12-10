//! Kotlin `KeyStyleChoice` and ThemePrefs' `key_*_choice` values: the user's key style as the scene lays it over a theme
//! (`Env.key_style`), for the platforms that read those settings by their stored names.
use super::env::{KeyStyleOver, Level};

const fn level(portrait: i32, landscape: i32) -> Option<Level> {
    Some(Level { portrait, landscape })
}

/// [border] `key_border_choice`, [across] `key_h_spacing_choice`, [up_down] `key_v_spacing_choice`, [radius]
/// `key_radius_choice`; a value of none of their choices follows the theme. None when all follow.
pub fn over(border: &str, across: &str, up_down: &str, radius: &str) -> Option<KeyStyleOver> {
    let k = KeyStyleOver {
        across: match across {
            "Compact" => level(2, 2),
            "Standard" => level(3, 3),
            "Loose" => level(5, 5),
            _ => None,
        },
        up_down: match up_down {
            "VeryCompact" => level(2, 2),
            "Compact" => level(5, 3),
            "Standard" => level(7, 4),
            "Loose" => level(9, 6),
            _ => None,
        },
        radius_dp: match radius {
            "Square" => Some(0.0),
            "Rounded" => Some(4.0),
            "Round" => Some(10.0),
            _ => None,
        },
        flat: border == "Off",
    };
    // On draws a block theme as it is, and a flat one too: only Off changes a theme's keys
    (!k.none()).then_some(k)
}

/// [over] as the env's JSON writes `keyStyle`.
pub fn json(k: &KeyStyleOver) -> String {
    let l = |l: &Option<Level>| {
        l.as_ref()
            .map_or("null".to_string(), |l| format!(r#"{{"portrait":{},"landscape":{}}}"#, l.portrait, l.landscape))
    };
    let r = k.radius_dp.map_or("null".to_string(), |r| r.to_string());
    format!(r#"{{"across":{},"upDown":{},"radiusDp":{r},"flat":{}}}"#, l(&k.across), l(&k.up_down), k.flat)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_following_is_none() {
        assert_eq!(over("FollowTheme", "FollowTheme", "FollowTheme", "FollowTheme"), None);
        assert_eq!(over("On", "x", "", "?"), None);
    }

    #[test]
    fn levels_are_kotlins() {
        let k = over("Off", "Loose", "Compact", "Round").unwrap();
        assert_eq!(k.across, level(5, 5));
        assert_eq!(k.up_down, level(5, 3));
        assert_eq!(k.radius_dp, Some(10.0));
        assert!(k.flat);
        assert_eq!(over("FollowTheme", "FollowTheme", "VeryCompact", "FollowTheme").unwrap().up_down, level(2, 2));
    }

    #[test]
    fn json_reads_back_through_the_env() {
        let k = over("Off", "Compact", "FollowTheme", "Square").unwrap();
        let env = format!(r#"{{"width":100,"height":100,"density":1,"keyStyle":{}}}"#, json(&k));
        match crate::json::env_json::read(&env) {
            crate::parsed::Parsed::Ok { value, warnings } => {
                assert_eq!((value.key_style, warnings.len()), (Some(k), 0))
            }
            crate::parsed::Parsed::Failed(p) => panic!("{p:?}"),
        }
    }
}
