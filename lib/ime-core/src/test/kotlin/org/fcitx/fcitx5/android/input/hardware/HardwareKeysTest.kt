/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.hardware

import org.fcitx.fcitx5.android.engine.InputMethodCatalog.ENGLISH
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.PINYIN
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.WUBI
import org.fcitx.fcitx5.android.input.hardware.HardwareShortcuts.Key
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.coroutines.Continuation
import kotlin.coroutines.EmptyCoroutineContext
import kotlin.coroutines.startCoroutine

class HardwareKeysTest {

    private val posted = mutableListOf<suspend HardwareKeys.Host.() -> Unit>()
    private val switched = mutableListOf<String>()
    private var textField = true
    private var shortcutsOn = true
    private var enabled = listOf(PINYIN, WUBI, ENGLISH)

    private val host = object : HardwareKeys.Host {
        override var current = PINYIN
        override suspend fun enabled() = this@HardwareKeysTest.enabled
        override suspend fun activate(to: String, from: String, shortcut: HardwareShortcuts.Action) {
            switched += "$shortcut $from -> $to"
            current = to
        }
    }

    private val keys = HardwareKeys(object : HardwareKeys.Port {
        override val shortcutsOn get() = this@HardwareKeysTest.shortcutsOn
        override val inTextField get() = textField
        override fun post(job: suspend HardwareKeys.Host.() -> Unit) {
            posted += job
        }
    })

    // the fake host never suspends: each job runs to its end here
    private fun runPosted() {
        val jobs = posted.toList()
        posted.clear()
        jobs.forEach { it.startCoroutine(host, Continuation(EmptyCoroutineContext) { r -> r.getOrThrow() }) }
    }

    private fun shiftTap(at: Long): Boolean {
        val down = keys.down(Key.SHIFT, ctrl = false, shift = true, others = false, repeat = false, timeMs = at)
        return keys.up(Key.SHIFT, at + 100) || down
    }

    private fun ctrlSpace(at: Long) = keys.down(Key.SPACE, ctrl = true, shift = false, others = false, repeat = false, timeMs = at)

    @Test
    fun aShiftTapGoesToEnglishAndBackToTheChineseLeft() {
        host.current = WUBI
        keys.inputMethodChanged(WUBI)
        assertFalse("the Shift goes on", shiftTap(0))
        runPosted()
        assertFalse(shiftTap(1000))
        runPosted()
        assertEquals(listOf("TOGGLE engine-wubi -> $ENGLISH", "TOGGLE $ENGLISH -> engine-wubi"), switched)
    }

    @Test
    fun ctrlShiftGoesToTheNextInTheList() {
        keys.down(Key.CTRL, ctrl = false, shift = false, others = false, repeat = false, timeMs = 0)
        keys.down(Key.SHIFT, ctrl = true, shift = false, others = false, repeat = false, timeMs = 30)
        keys.up(Key.SHIFT, 80)
        keys.up(Key.CTRL, 100)
        runPosted()
        assertEquals(listOf("NEXT $PINYIN -> $WUBI"), switched)
    }

    @Test
    fun outsideATextFieldOrWithShortcutsOffNothingSwitches() {
        textField = false
        assertFalse(shiftTap(0))
        assertFalse(ctrlSpace(1000))
        textField = true
        shortcutsOn = false
        assertFalse(shiftTap(2000))
        assertTrue(posted.isEmpty())
    }

    @Test
    fun aShiftsOwnRepeatOutsideATextFieldLeavesItsTapAlone() {
        keys.down(Key.SHIFT, ctrl = false, shift = true, others = false, repeat = false, timeMs = 0)
        textField = false
        assertFalse(keys.down(Key.SHIFT, ctrl = false, shift = true, others = false, repeat = true, timeMs = 50))
        textField = true
        keys.up(Key.SHIFT, 100)
        runPosted()
        assertEquals(listOf("TOGGLE $PINYIN -> $ENGLISH"), switched)
    }

    @Test
    fun ctrlSpaceIsTakenOnlyWithSomewhereToGo() {
        assertTrue("nothing seen yet", ctrlSpace(0))
        runPosted()
        assertEquals(listOf("TOGGLE $PINYIN -> $ENGLISH"), switched)
        enabled = listOf(ENGLISH)
        keys.fieldStarted()
        runPosted()
        assertFalse(ctrlSpace(1000))
    }

    @Test
    fun aSpaceTakenStillGoesNoFurtherOnceShortcutsStopApplying() {
        assertTrue(ctrlSpace(0))
        textField = false
        assertTrue(keys.up(Key.SPACE, 50))
        runPosted()
        assertEquals(1, switched.size)
    }
}
