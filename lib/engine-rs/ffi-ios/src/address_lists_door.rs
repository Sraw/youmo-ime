//! 网址和邮箱's two lists for the app's page (Android's AddressSuffixesFragment over ime-core's `AddressLists`): what is
//! stored read with the defaults where nothing is, a typed entry made one, and a list stored as Android stores it.

use youmo_board::address_book::{AddressLists, email_entry, url_entry};

#[derive(Debug, PartialEq, Eq, uniffi::Record)]
pub struct AddressSuffixes {
    /// Domains without `@`.
    pub email: Vec<String>,
    /// Domains with their dot.
    pub url: Vec<String>,
}

/// The settings' `address_email_suffixes` and `address_url_suffixes`, nil for the default ones.
#[uniffi::export]
pub fn address_suffixes(email: Option<String>, url: Option<String>) -> AddressSuffixes {
    let given = AddressLists::default();
    AddressSuffixes {
        email: email.map_or(given.email, |e| AddressLists::parse(&e, "").email),
        url: url.map_or(given.url, |u| AddressLists::parse("", &u).url),
    }
}

/// `@QQ.com` as `qq.com`; nil for what is no domain.
#[uniffi::export]
pub fn address_email_entry(typed: String) -> Option<String> {
    email_entry(&typed)
}

/// `COM` as `.com`; nil for what is no domain.
#[uniffi::export]
pub fn address_url_entry(typed: String) -> Option<String> {
    url_entry(&typed)
}

/// As stored (Android's `AddressLists.serialize`): a line each.
#[uniffi::export]
pub fn address_suffixes_text(list: Vec<String>) -> String {
    list.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_stored_is_the_defaults_and_an_emptied_list_stays_empty() {
        let given = address_suffixes(None, None);
        assert_eq!(given.email[0], "qq.com");
        assert_eq!(given.url[0], ".com");
        let emptied = address_suffixes(Some(String::new()), Some(String::new()));
        assert!(emptied.email.is_empty() && emptied.url.is_empty());
        let mine = address_suffixes(Some(address_suffixes_text(vec!["a.cn".into(), "b.io".into()])), None);
        assert_eq!(mine.email, ["a.cn", "b.io"]);
    }

    #[test]
    fn a_typed_entry_is_made_one() {
        assert_eq!(address_email_entry(" @QQ.com ".into()).as_deref(), Some("qq.com"));
        assert_eq!(address_email_entry("com".into()), None);
        assert_eq!(address_url_entry("IO".into()).as_deref(), Some(".io"));
        assert_eq!(address_url_entry("a b".into()), None);
    }
}
