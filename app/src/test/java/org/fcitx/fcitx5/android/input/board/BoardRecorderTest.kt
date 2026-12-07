/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.board

import androidx.core.content.edit
import androidx.preference.PreferenceManager
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.debug.BoardRecorder
import org.fcitx.fcitx5.android.input.BoardLog
import org.fcitx.fcitx5.android.input.HostKeyboardRule
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class BoardRecorderTest {

    @get:Rule
    val host = HostKeyboardRule("board-recorder")

    private val store = PreferenceManager.getDefaultSharedPreferences(appContext)

    @After
    fun off() {
        BoardLog.sink = null
        store.edit(commit = true) { remove("pid") }
    }

    @Test
    fun aRecordingBegunInAnOpenFieldNamesItWithItsTextAsItIsNow() {
        val h = host.up()
        h.start(packageName = "org.example.notes") { it.setText("你好") }
        h.field.setText("你好吗")
        h.field.setSelection(2)
        val recorder = BoardRecorder(store, h.service.resources.configuration)
        BoardLog.sink = recorder
        BoardLog.opened!!.invoke(recorder)
        val field = BoardDump.parse(recorder.stop()).lines.filterIsInstance<BoardDump.Field>().single()
        assertEquals(listOf("org.example.notes", "你好", "吗", "2,2"), listOf(field.packageName, field.before, field.after, "${field.selStart},${field.selEnd}"))
    }

    @Test
    fun theProcessIdIsNotASetting() {
        store.edit(commit = true) { putInt("pid", 4242) }
        val recorder = BoardRecorder(store, appContext.resources.configuration)
        store.edit(commit = true) { putInt("pid", 4243) }
        val text = recorder.stop()
        assertTrue(text, BoardDump.parse(text).let { d -> (d.prefs + d.lines).none { it is BoardDump.Pref && it.key == "pid" } })
    }

    @Test
    fun aRecordingLeftRunningKeepsNothingAndSaysSo() {
        val recorder = BoardRecorder(store, appContext.resources.configuration)
        repeat(50_001) { recorder.selection(0, 0, it, it, -1, -1) }
        val e = assertThrows(IllegalStateException::class.java) { recorder.stop() }
        assertTrue(e.message, e.message!!.startsWith("too long"))
    }
}
