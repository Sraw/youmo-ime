/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

/** Whether the number keyboard stays for the next field of the same app: [Mode.Armed] once the user opened it in a field without a pad of its own, [Mode.Locked] by its lock. */
object StickyNumbers {
    enum class Mode { Off, Armed, Locked }
}
