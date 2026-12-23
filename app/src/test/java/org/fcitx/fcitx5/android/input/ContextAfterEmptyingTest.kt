/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * What was typed is kept for a field that reads back empty after it (a chat's box once sent). Emptied by the user it is
 * not what is before the cursor any more, and the engine is told nothing of it.
 */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class ContextAfterEmptyingTest {

    @get:Rule
    val prefs = PrefsRule()

    private val h = KeyboardHarness()

    @After
    fun close() = h.close()

    private fun typed() {
        h.start()
        h.emit(HostEvent.Commit("你好世界", -1))
        assertEquals("你好世界", h.field.text.toString())
    }

    private fun toldAnew(): String {
        assertEquals("emptied", "", h.field.text.toString())
        h.api.calls.clear()
        h.turn()
        return h.api.calls.last { it.startsWith("engineContext(") }.removePrefix("engineContext(").substringBefore(", ")
    }

    @Test
    fun sentByTheAppItIsStillKept() {
        typed()
        h.field.setText("")
        h.idle()
        assertEquals("你好世界", toldAnew())
    }

    @Test
    @Uat("PY-426")
    fun allSelectedAndDeleted() {
        typed()
        h.field.selectAll()
        h.idle()
        h.service.deleteSelection()
        h.idle()
        assertEquals("", toldAnew())
    }

    @Test
    @Uat("PY-426")
    fun allSelectedAndCut() {
        typed()
        h.service.performContextMenuAction(android.R.id.selectAll)
        h.service.performContextMenuAction(android.R.id.cut)
        h.idle()
        assertEquals("", toldAnew())
    }

    @Test
    @Uat("PY-426")
    fun clearedByASwipe() {
        prefs.set(AppPrefs.getInstance().internal.keySwipes, SwipeSlots.Default.with("full/q", up = true, SwipeSlot.Command(KeyCommand.Clear)).serialize())
        typed()
        val q = h.key("q")
        val finger = h.finger(q, h.at(q))
        for (i in 1..6) finger.move(h.at(q, dy = -10f * i, ms = 16))
        finger.up(h.at(q, dy = -60f))
        h.idle()
        assertEquals("", toldAnew())
    }
}
