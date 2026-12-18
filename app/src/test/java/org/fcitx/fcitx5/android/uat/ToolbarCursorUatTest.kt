/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The toolbar's ← and →, ticked in 工具栏按钮: a tap moves the cursor a character, a hold goes on. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class ToolbarCursorUatTest {

    private val h = KeyboardHarness()

    @get:Rule
    val prefs = PrefsRule()

    @After
    fun close() {
        h.close()
    }

    private fun s(id: Int) = h.service.getString(id)

    private fun shown(id: Int) = KeyboardHarness.all(h.inputView).any { h.shown(it) && it.contentDescription?.toString() == s(id) }

    private fun openToolbar() {
        if (!shown(R.string.hide_toolbar)) {
            h.tap(h.described(s(R.string.expand_toolbar)))
            h.after(500)
            h.relayout()
        }
    }

    private fun cursor() = h.field.selectionStart to h.field.selectionEnd

    @Test
    @Uat("TB-355")
    fun theArrowsMoveTheCursorACharacterAndGoOnHeld() {
        // pinned: on the toolbar a hold is the button's menu
        prefs.set(AppPrefs.getInstance().internal.toolbarButtons, "undo,|,cursor_left,cursor_right,emoji,handwriting,voice,hide")
        h.start()
        h.field.setText("今天天气很好")
        h.field.setSelection(6)
        h.idle()
        openToolbar()
        h.tap(h.described(s(R.string.move_cursor_left)))
        h.idle()
        assertEquals(5 to 5, cursor())
        h.tap(h.described(s(R.string.move_cursor_right)))
        h.idle()
        assertEquals(6 to 6, cursor())

        // held past the repeat's start: several characters, one finger
        val left = h.described(s(R.string.move_cursor_left))
        val at = IntArray(2).also(left::getLocationInWindow)
        h.drag(left, at[0] + left.width / 2f, at[1] + left.height / 2f, holdMs = 1500, steps = 1)
        assertTrue("held, it went on: ${cursor()}", h.field.selectionStart <= 3)
        assertEquals(h.field.selectionStart, h.field.selectionEnd)
    }
}
