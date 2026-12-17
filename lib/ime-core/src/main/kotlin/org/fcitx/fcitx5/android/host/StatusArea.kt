/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

/** The app's `Action` DTO's fields. */
data class StatusEntry(val id: Int, val name: String, val icon: String, val shortText: String, val active: Boolean)

/** `INotifications::showTip` ids; the app renders "summary: body" from its own strings. */
enum class Tip(val id: String) {
    PunctuationEnabled("fcitx-punc-toggle"),

    PunctuationDisabled("fcitx-punc-toggle"),

    TraditionalEnabled("fcitx-chttrans-toggle"),

    SimplifiedEnabled("fcitx-chttrans-toggle"),
}
