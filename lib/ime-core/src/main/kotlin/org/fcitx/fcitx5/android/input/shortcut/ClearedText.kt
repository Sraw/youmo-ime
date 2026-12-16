/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.shortcut

/** What 恢复 puts back in the last input: its clears and runs of deletions, last first. */
object ClearedText {
    /** [at] -1 where unknown. [whole] where the read gave less than asked but not less than [at]: an app may give less of a longer field. */
    class Read(val field: EditPlan.Field, val at: Int) {
        val whole = field.before.length < READ_BEFORE && (at < 0 || field.before.length >= at)
    }

    /** A field cleared and retyped all its life is no stack to grow without end. */
    const val MAX = 16

    /** A run longer is not put back; read at a run's first press alone. */
    const val READ_BEFORE = 1_000

    /** Only to tell the cursor is where the run left it. */
    const val READ_AFTER = 64
}
