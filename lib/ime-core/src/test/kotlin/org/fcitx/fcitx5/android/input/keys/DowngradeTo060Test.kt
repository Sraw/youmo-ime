/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keys

import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** What 0.6.0 makes of what this version writes: its readers rewritten here by its rules, not its code, which this version no longer has. */
class DowngradeTo060Test {

    // 0.6.0's SwipeSlot.parseValue: a value it knows kept, any other line skipped, the slot its preset
    private object SwipeSlots060 {
        fun kept(text: String): Map<String, String> = text.split('\n').drop(1).mapNotNull { line ->
            val name = line.substringBefore('\t')
            val value = line.substringAfter('\t')
            val known = value == "first" || value == "none" || value.startsWith("text:") ||
                org.fcitx.fcitx5.android.input.shortcut.KeyCommand.ofKey(value) != null
            if (known) name to value else null
        }.toMap()
    }

    @Test
    fun aSlotOfVariablesIsSkippedBy060TheOthersKept() {
        val text = SwipeSlots.Default.with("full/q", false, SwipeSlot.Text("\$day", variables = true))
            .with("full/w", false, SwipeSlot.Text("w")).serialize()
        val kept = SwipeSlots060.kept(text)
        assertNull(kept["full/q.down"])
        assertEquals("text:w", kept["full/w.down"])
    }
}
