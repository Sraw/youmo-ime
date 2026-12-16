/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.floating

/** The drag the docked handle began, carried on in the view made anew. */
object HandoffTouch {
    enum class Action { Down, Move, PointerDown, PointerUp, Up, Cancel, Other }

    /** Lifted, or ended otherwise (no dock); not ours; another touch. */
    enum class Step { Move, Lift, End, Ignore, Abandon }
}
