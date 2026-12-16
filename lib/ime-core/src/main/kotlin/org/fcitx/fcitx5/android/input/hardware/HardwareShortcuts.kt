/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.hardware

/** A hardware keyboard's: Shift tapped alone and Ctrl+Space switch 中/英, Ctrl and Shift tapped together go to the next input method. */
object HardwareShortcuts {
    enum class Key { SHIFT, CTRL, SPACE, OTHER }

    enum class Action { TOGGLE, NEXT }

    /** fcitx's ModifierOnlyKeyTimeout. */
    const val TAP_MS = 250L
}
