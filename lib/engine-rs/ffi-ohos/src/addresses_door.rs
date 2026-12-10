// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
//! [crate::addresses] for ArkTS: the keyboard's strip, and the book for the app's page and backups.
use crate::addresses::{self, Strip, read_of};
use crate::ohos::failed;
use napi_derive_ohos::napi;
use napi_ohos::Result;
use std::io;
use std::path::PathBuf;
use youmo_board::address_book::{AddressField, AddressLists};
use youmo_kept::files::Kept;

fn told<T>(done: io::Result<T>) -> Result<T> {
    done.map_err(|e| failed(e.to_string()))
}

fn kept(dir: &str) -> Kept {
    Kept::new(PathBuf::from(dir))
}

/// Tapped: `deleteBefore`/`deleteAfter` UTF-16 units go, `text` in their place, the cursor `cursor` units into it.
#[napi(object)]
pub struct AddressOffer {
    pub shown: String,
    pub text: String,
    pub cursor: u32,
    pub delete_before: u32,
    pub delete_after: u32,
}

/// What was read around the cursor.
#[napi(object)]
pub struct AddressRead {
    pub before: String,
    pub selected: String,
    pub after: String,
}

#[napi(object)]
pub struct RememberedAddress {
    pub address: String,
    pub count: i32,
}

/// A backup's two strings, Android's `address.counts` and `address.remembered`.
#[napi(object)]
pub struct AddressData {
    pub counts: String,
    pub addresses: String,
}

fn field_of(field: &str) -> Option<AddressField> {
    match field {
        "email" => Some(AddressField::Email),
        "url" => Some(AddressField::Url),
        _ => None,
    }
}

fn read(around: Option<AddressRead>) -> youmo_board::address_learning::Read {
    read_of(around.as_ref().map(|a| (a.before.as_str(), a.selected.as_str(), a.after.as_str())))
}

/// The keyboard's, one for its life: the field as the context memory names it, `field` the scene's (email, url or text).
#[napi]
pub struct AddressStrip(Strip);

#[napi]
impl AddressStrip {
    #[napi(constructor, catch_unwind)]
    pub fn new(dir: String) -> Self {
        Self(Strip::new(kept(&dir)))
    }

    /// Lists as the settings store them, a line each, undefined for the default ones. False where the book could not be
    /// read or written (before the first unlock): nothing learned then.
    #[napi(catch_unwind)]
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        &mut self,
        name: String,
        field: String,
        around: Option<AddressRead>,
        learns: bool,
        email: Option<String>,
        url: Option<String>,
        remember: bool,
    ) -> bool {
        let given = AddressLists::default();
        let lists = AddressLists {
            email: email.map_or(given.email, |e| AddressLists::parse(&e, "").email),
            url: url.map_or(given.url, |u| AddressLists::parse("", &u).url),
        };
        self.0.start(&name, field_of(&field), read(around), learns, lists, remember).is_ok()
    }

    #[napi(catch_unwind)]
    pub fn seen(&mut self, around: Option<AddressRead>) {
        self.0.seen(read(around));
    }

    #[napi(catch_unwind)]
    pub fn suggest(&self, before: String, after: String, habits: bool, remembers: bool) -> Vec<AddressOffer> {
        let offer = |s: youmo_board::address_suggestions::AddressSuggestion| AddressOffer {
            shown: s.shown,
            text: s.text,
            cursor: s.cursor as u32,
            delete_before: s.delete_before as u32,
            delete_after: s.delete_after as u32,
        };
        self.0.suggest(&before, &after, habits, remembers).into_iter().map(offer).collect()
    }

    /// Whether the field is an address's, to be read as the cursor moves.
    #[napi(getter)]
    pub fn reads(&self) -> bool {
        self.0.field().is_some()
    }

    #[napi(catch_unwind)]
    pub fn end(&mut self, remember: bool) -> bool {
        self.0.end(remember).is_ok()
    }
}

#[napi(catch_unwind)]
pub fn addresses_remembered(dir: String) -> Result<Vec<RememberedAddress>> {
    let of = |a: youmo_board::address_book::RememberedAddress| RememberedAddress { address: a.address, count: a.count };
    told(addresses::remembered(&kept(&dir))).map(|all| all.into_iter().map(of).collect())
}

/// One address, or all where undefined.
#[napi(catch_unwind)]
pub fn forget_addresses(dir: String, address: Option<String>) -> Result<()> {
    told(addresses::forget(&kept(&dir), address.as_deref())).map(|_| ())
}

#[napi(catch_unwind)]
pub fn address_data(dir: String) -> Result<AddressData> {
    told(addresses::data(&kept(&dir))).map(|(counts, addresses)| AddressData { counts, addresses })
}

#[napi(catch_unwind)]
pub fn put_address_data(dir: String, data: AddressData, merge: bool) -> Result<()> {
    told(addresses::put(&kept(&dir), &data.counts, &data.addresses, merge)).map(|_| ())
}
