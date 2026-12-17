/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

/** What swiping across backspace does: with nothing composed, a selection grown and deleted on release; while composing, a reset. */
object BackspaceSwipeBehavior {
    enum class MoveEffect {
        ExtendSelection,

        /** A reset gesture acts only on release. */
        None,
    }

    enum class ReleaseEffect {
        DeleteSelection,

        ResetComposition,

        None,
    }
}
