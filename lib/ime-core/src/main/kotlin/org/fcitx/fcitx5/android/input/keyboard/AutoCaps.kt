/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

/** Shift-once on at a sentence start, off where the cursor no longer is at one; the user's Shift or caps lock left alone. */
object AutoCaps {
    enum class Caps { NONE, ONCE, LOCK }
}
