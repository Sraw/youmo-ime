//! 网址和邮箱's two lists of endings (Android's AddressSuffixesFragment): read, and a typed entry checked, by board's
//! `AddressLists` so the page keeps only what the keyboard reads.
use youmo_board::address_book::{AddressLists, email_entry, url_entry};

/// The lists as stored (`address_email_suffixes`, `address_url_suffixes`), undefined for the default ones.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
pub struct AddressSuffixes {
    pub email: Vec<String>,
    pub url: Vec<String>,
}

#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn address_suffixes(email: Option<String>, url: Option<String>) -> AddressSuffixes {
    let d = AddressLists::default();
    let p = AddressLists::parse(email.as_deref().unwrap_or(""), url.as_deref().unwrap_or(""));
    AddressSuffixes {
        email: if email.is_some() { p.email } else { d.email },
        url: if url.is_some() { p.url } else { d.url },
    }
}

#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn address_suffixes_default() -> AddressSuffixes {
    let d = AddressLists::default();
    AddressSuffixes { email: d.email, url: d.url }
}

/// What [typed] is kept as on the email list (`@QQ.com` → `qq.com`), or the url list's (`COM` → `.com`); null (N-API's
/// None) where it is no entry.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn address_suffix_entry(email: bool, typed: String) -> Option<String> {
    if email { email_entry(&typed) } else { url_entry(&typed) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_not_stored_is_the_default_one_and_an_empty_one_stays_empty() {
        let none = address_suffixes(None, None);
        assert_eq!(none.email[0], "qq.com");
        assert_eq!(none.url[0], ".com");
        assert_eq!(address_suffixes_default().email, none.email);
        let set = address_suffixes(Some("@QQ.com\nqq.com\nnot a domain\nexample.org".into()), Some(String::new()));
        assert_eq!(set.email, ["qq.com", "example.org"]);
        assert!(set.url.is_empty());
    }

    #[test]
    fn a_typed_entry_is_kept_as_the_keyboard_reads_it() {
        assert_eq!(address_suffix_entry(true, " @Gmail.COM ".into()).as_deref(), Some("gmail.com"));
        assert_eq!(address_suffix_entry(true, "com".into()), None, "a domain has a dot");
        assert_eq!(address_suffix_entry(false, "COM".into()).as_deref(), Some(".com"));
        assert_eq!(address_suffix_entry(false, "a b".into()), None);
    }
}
