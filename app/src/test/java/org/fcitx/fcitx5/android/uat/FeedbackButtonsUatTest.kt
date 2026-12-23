/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.provider.Settings
import android.view.View
import androidx.recyclerview.widget.RecyclerView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.InputFeedbacks.InputFeedbackMode
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.status.StatusAreaAdapter
import org.fcitx.fcitx5.android.input.status.StatusAreaEntry
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The toolbar's 按键音 and 振动: the settings page's switches, flipped from the bar and said. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class FeedbackButtonsUatTest {

    @get:Rule
    val prefs = PrefsRule()

    private var harness: KeyboardHarness? = null

    @After
    fun close() {
        harness?.close()
    }

    private val keyboard get() = AppPrefs.getInstance().keyboard

    private fun s(id: Int) = harness!!.service.getString(id)

    private fun system(sounds: Boolean, buzzes: Boolean) {
        val resolver = appContext.contentResolver
        Settings.System.putInt(resolver, Settings.System.SOUND_EFFECTS_ENABLED, if (sounds) 1 else 0)
        @Suppress("DEPRECATION")
        Settings.System.putInt(resolver, Settings.System.HAPTIC_FEEDBACK_ENABLED, if (buzzes) 1 else 0)
    }

    private fun started(buttons: String = "key_sound,vibration,|,emoji,hide"): KeyboardHarness {
        AppPrefs.getInstance().internal.toolbarButtons.setValue(buttons)
        val h = KeyboardHarness().also { harness = it }.start()
        h.tap(h.described(s(R.string.expand_toolbar)))
        h.after(500)
        h.relayout()
        return h
    }

    @Test
    @Uat("TB-370")
    fun theBarsSoundAndVibrationFlipTheSettingsAndSaySo() {
        system(sounds = true, buzzes = true)
        val h = started()
        assertEquals(InputFeedbackMode.FollowingSystem, keyboard.soundOnKeyPress.getValue())
        // 跟随系统 with the system's on: the first tap turns it off
        h.tap(h.described(s(R.string.key_sound_on)))
        assertEquals(InputFeedbackMode.Disabled, keyboard.soundOnKeyPress.getValue())
        h.noticeTexts().let { assertTrue(it.toString(), s(R.string.key_sound_off) in it) }
        h.described(s(R.string.key_sound_off))
        // and on again, whatever the system's says
        h.tap(h.described(s(R.string.key_sound_off)))
        assertEquals(InputFeedbackMode.Enabled, keyboard.soundOnKeyPress.getValue())
        h.noticeTexts().let { assertTrue(it.toString(), s(R.string.key_sound_on) in it) }
        h.tap(h.described(s(R.string.vibration_on)))
        assertEquals(InputFeedbackMode.Disabled, keyboard.hapticOnKeyPress.getValue())
        h.noticeTexts().let { assertTrue(it.toString(), s(R.string.vibration_off) in it) }
        h.described(s(R.string.vibration_off))
    }

    @Test
    @Uat("TB-370")
    fun inThePanelATapFlipsItAndThePanelStays() {
        system(sounds = true, buzzes = true)
        val h = started("undo,|,emoji,hide,+key_sound,+vibration,+")
        ToolbarSpacingUatTest.openMore(h)
        fun entry(button: ToolbarButton): Pair<Boolean, View> {
            val grid = KeyboardHarness.all(h.inputView).filterIsInstance<RecyclerView>().first { h.shown(it) && it.adapter is StatusAreaAdapter }
            val entries = (grid.adapter as StatusAreaAdapter).entries
            val at = entries.indexOfFirst { it is StatusAreaEntry.Bar && it.button == button }
            return (entries[at] as StatusAreaEntry.Bar).active to grid.findViewHolderForAdapterPosition(at)!!.itemView
        }
        for ((button, pref) in listOf(ToolbarButton.KeySound to keyboard.soundOnKeyPress, ToolbarButton.Vibration to keyboard.hapticOnKeyPress)) {
            assertTrue("$button", entry(button).first)
            h.tap(entry(button).second)
            h.relayout()
            assertEquals(InputFeedbackMode.Disabled, pref.getValue())
            assertFalse("$button", entry(button).first)
            h.tap(entry(button).second)
            h.relayout()
            assertEquals(InputFeedbackMode.Enabled, pref.getValue())
            assertTrue("$button", entry(button).first)
        }
    }

    @Test
    @Uat("TB-370")
    fun withTheSystemsOffFollowingItIsDrawnOffAndTheFirstTapTurnsItOn() {
        system(sounds = false, buzzes = false)
        val h = started()
        assertEquals(InputFeedbackMode.FollowingSystem, keyboard.soundOnKeyPress.getValue())
        // the keys make no sound now: drawn off, and a tap that changes something
        h.tap(h.described(s(R.string.key_sound_off)))
        assertEquals(InputFeedbackMode.Enabled, keyboard.soundOnKeyPress.getValue())
        h.noticeTexts().let { assertTrue(it.toString(), s(R.string.key_sound_on) in it) }
        h.tap(h.described(s(R.string.vibration_off)))
        assertEquals(InputFeedbackMode.Enabled, keyboard.hapticOnKeyPress.getValue())
        h.noticeTexts().let { assertTrue(it.toString(), s(R.string.vibration_on) in it) }
        h.described(s(R.string.vibration_on))
    }
}
