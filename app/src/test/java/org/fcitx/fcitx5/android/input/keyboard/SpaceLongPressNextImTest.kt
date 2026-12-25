/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.app.AlertDialog
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.fcitx.fcitx5.android.Uat
import org.robolectric.shadows.ShadowDialog

/** Set to the next input method with one enabled, the long press shows the language key's prompt to add more; it did nothing. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class SpaceLongPressNextImTest {

    private val behavior = AppPrefs.getInstance().keyboard.spaceKeyLongPressBehavior
    private val was = behavior.getValue()
    private var h: KeyboardHarness? = null

    @After
    fun close() {
        h?.close()
        behavior.setValue(was)
    }

    @Test
    @Uat("ST-17")
    fun holdingTheSpaceWithOneInputMethodAsksToAddMore() {
        behavior.setValue(SpaceLongPressBehavior.Enumerate)
        val h = KeyboardHarness(im = KeyboardHarness.ENGLISH).also { this.h = it }.start()
        h.api.enabledIme = arrayOf(KeyboardHarness.ENGLISH)
        val before = ShadowDialog.getLatestDialog()
        holdSpace(h)
        val shown = ShadowDialog.getLatestDialog()
        assertTrue("a dialog shown", shown != null && shown !== before && shown.isShowing)
        assertEquals(h.service.getString(R.string.add_more_input_methods), shown.findViewById<TextView>(android.R.id.message)?.text?.toString())
        assertEquals(h.api.calls.toString(), 0, h.api.calls.count { it.startsWith("enumerateIme") || it.startsWith("switchIme") })
    }

    @Test
    @Uat("ST-660")
    fun holdingTheSpaceTakesTurnsWithTheFirst() {
        behavior.setValue(SpaceLongPressBehavior.ToggleActivate)
        val h = KeyboardHarness(im = KeyboardHarness.ENGLISH).also { this.h = it }.start()
        holdSpace(h)
        assertEquals(h.api.calls.toString(), 1, h.api.calls.count { it == "toggleIme()" })
    }

    @Test
    @Uat("ST-661")
    fun holdingTheSpaceShowsThePicker() {
        behavior.setValue(SpaceLongPressBehavior.ShowPicker)
        val h = KeyboardHarness(im = KeyboardHarness.ENGLISH).also { this.h = it }.start()
        val before = ShadowDialog.getLatestDialog()
        holdSpace(h)
        val shown = ShadowDialog.getLatestDialog()
        assertTrue("a dialog shown", shown != null && shown !== before && shown.isShowing)
        assertEquals(h.service.getString(R.string.choose_input_method), shadowOf(shown as AlertDialog).title?.toString())
    }

    private fun holdSpace(h: KeyboardHarness) {
        val space = h.keys().first { it.description?.let { d -> d == "Space" || d.startsWith("Space,") } == true }
        h.press(space)
        h.after(1000)
        h.release()
        h.idle()
    }
}
