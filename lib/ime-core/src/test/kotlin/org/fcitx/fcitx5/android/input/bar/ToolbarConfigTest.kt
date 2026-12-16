/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar

import org.fcitx.fcitx5.android.input.bar.ToolbarConfig.Item
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig.Situation
import org.junit.Assert.assertEquals
import org.junit.Test

class ToolbarConfigTest {

    private val everything = Situation(voice = true, tradSimp = true, oneHanded = true, keyboards = true)

    @Test
    fun everyButtonOnceInTheDefault() {
        val buttons = ToolbarConfig.DEFAULT.items.filterIsInstance<Item.Button>().map { it.button }
        assertEquals(ToolbarButton.settable.toSet(), buttons.toSet())
        assertEquals(ToolbarButton.settable.size, buttons.size)
    }

    @Test
    fun serializeRoundTrips() {
        val config = ToolbarConfig.parse("theme,-undo,|,hide,-emoji")
        assertEquals(config, ToolbarConfig.parse(config.serialize()))
        assertEquals(ToolbarConfig.DEFAULT, ToolbarConfig.parse(ToolbarConfig.DEFAULT.serialize()))
    }
}
