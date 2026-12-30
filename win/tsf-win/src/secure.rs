//! Where the text service does nothing at all: the sign-in and lock screens and an administrator's prompt, where it runs as
//! the system and what is typed is a password.

/// What tells of such a place. Any one is enough.
#[derive(Clone, Debug, Default)]
pub struct Place {
    /// TSF said so as it activated this, or says so of the thread.
    pub told: bool,
    /// The program runs as the system or a service's account, or it is not known as whom.
    pub service: bool,
    /// The thread's desktop. None: not known, which is no sign by itself, or sandboxed programs might have no input method.
    pub desktop: Option<String>,
}

/// Whether every key is left to the program.
pub fn passes(place: &Place) -> bool {
    place.told || place.service || place.desktop.as_deref().is_some_and(|d| d.eq_ignore_ascii_case("Winlogon"))
}

/// `flags`: what TSF gave as it activated this, which the older way to activate has none of.
#[cfg(windows)]
pub fn place(manager: &windows::Win32::UI::TextServices::ITfThreadMgr, flags: u32) -> Place {
    use windows::Win32::UI::TextServices::{ITfThreadMgrEx, TF_TMAE_SECUREMODE, TF_TMF_SECUREMODE};
    use windows::core::Interface;
    use youmo_win_common::who;
    // SAFETY: a plain question.
    let active = manager.cast::<ITfThreadMgrEx>().and_then(|m| unsafe { m.GetActiveFlags() }).unwrap_or(0);
    Place {
        told: flags & TF_TMAE_SECUREMODE != 0 || active & TF_TMF_SECUREMODE != 0,
        service: who::service(),
        desktop: who::desktop(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_sign_of_the_sign_in_screen_is_enough_and_an_ordinary_program_has_none() {
        let user = Place { desktop: Some("Default".into()), ..Place::default() };
        assert!(!passes(&user));
        assert!(!passes(&Place { desktop: None, ..user.clone() }));
        assert!(passes(&Place { told: true, ..user.clone() }));
        assert!(passes(&Place { service: true, ..user.clone() }));
        for desktop in ["Winlogon", "WINLOGON"] {
            assert!(passes(&Place { desktop: Some(desktop.into()), ..user.clone() }), "{desktop}");
        }
    }
}
