/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.engine.rs.RustAddressBook
import org.fcitx.fcitx5.android.input.address.AddressBook

fun RustAddressBook.count(suffix: String): Int = AddressBook.parse(countsText, addressesText).count(suffix)
