/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.address

/** Only fields that declare it get suggestions, none is guessed. */
enum class AddressField { EMAIL, URL }

/** Tapped: [deleteBefore]/[deleteAfter] units go, [text] in their place, the cursor [cursor] into it. */
data class AddressSuggestion(
    val shown: String,
    val text: String,
    val cursor: Int = text.length,
    val deleteBefore: Int = 0,
    val deleteAfter: Int = 0,
)
