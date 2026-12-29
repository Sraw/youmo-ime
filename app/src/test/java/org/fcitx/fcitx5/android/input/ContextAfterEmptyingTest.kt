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
 * An emptied field has no text before the cursor, whoever emptied it. Of one its app emptied (a chat's box once sent) the
 * engine is told that too: what comes next is learned as following nothing.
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
        return h.api.calls.last { it.startsWith("engineContext(") }.removePrefix("engineContext(")
    }

    @Test
    @Uat("PY-11")
    fun sentByTheAppItIsClearedAndNoContext() {
        typed()
        h.field.setText("")
        h.idle()
        assertEquals(", true, cleared, after , said)", toldAnew())
    }

    @Test
    @Uat("PY-434")
    fun whatAPanelPutsInIsToldWithTheTextBefore() {
        typed()
        h.idle()
        h.api.calls.clear()
        h.service.commitOverEngine("，")
        h.idle()
        assertEquals("你好世界，", h.field.text.toString())
        val calls = h.api.calls.filter { it == "reset" || it.startsWith("reset(") || it.startsWith("engineContext(") }
        assertEquals("$calls", "engineContext(你好世界，, true, after , said)", calls.lastOrNull())
    }

    @Test
    @Uat("PY-426")
    fun allSelectedAndDeleted() {
        typed()
        h.field.selectAll()
        h.idle()
        h.service.deleteSelection()
        h.idle()
        assertEquals(", true, after , said)", toldAnew())
    }

    @Test
    @Uat("PY-426")
    fun allSelectedAndCut() {
        typed()
        h.service.performContextMenuAction(android.R.id.selectAll)
        h.service.performContextMenuAction(android.R.id.cut)
        h.idle()
        assertEquals(", true, after , said)", toldAnew())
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
        assertEquals(", true, after , said)", toldAnew())
    }
}
