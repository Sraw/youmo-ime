/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar

/** What the bar shows with no input in progress. */
object IdleUiPolicy {

    enum class Display { Empty, Toolbar, Clipboard, NumberRow, InlineSuggestion, Calculation, Addresses }
}
