/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.DialogInterface
import android.graphics.Rect
import android.view.View
import android.widget.RadioButton
import androidx.navigation.fragment.findNavController
import androidx.preference.PreferenceManager
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.rs.RustTwoFinger
import org.fcitx.fcitx5.android.input.keyboard.KeyShortcutLooks
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.fcitx.fcitx5.android.uat.SettingsHarness
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 手势: a way's command picked from the key swipes' picker, 无 over its tabs. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN-w393dp-h851dp-port-440dpi")
class GestureSettingsFragmentTest {

    @get:Rule
    val prefs = PrefsRule()

    private val st = SettingsHarness()

    @After
    fun close() = st.close()

    private fun label(c: KeyCommand) = st.s(KeyShortcutLooks.of(c).label)

    private val stored get() = AppPrefs.getInstance().internal.twoFingerGestures

    private fun picker(way: Int = R.string.two_finger_down): CommandPicks {
        st.pref(way).performClick()
        st.idle()
        return CommandPicks()
    }

    @Test
    fun aWaysCommandIsPickedFromItsGroupsTabOrSetToNone() {
        st.open(SettingsRoute.Gestures)
        var picks = picker()
        // the default's group is open, it marked
        assertEquals(st.s(R.string.shortcut_group_keyboard), picks.openTab())
        assertEquals(listOf(label(KeyCommand.Toolbar)), picks.marked())
        assertFalse(picks.none()!!.isChecked)
        picks.pick(KeyCommand.Tone1)
        assertFalse(picks.dialog.isShowing)
        assertEquals("tone_1", RustTwoFinger.shown(stored.getValue())!!.second[1])
        assertEquals(label(KeyCommand.Tone1), st.pref(R.string.two_finger_down).summary.toString())
        picks = picker()
        assertEquals(st.s(R.string.shortcut_group_stroke), picks.openTab())
        assertEquals("low in its tab, and in sight", listOf(label(KeyCommand.Tone1)), picks.marked())
        // from another tab too
        picks.open(st.s(R.string.shortcut_group_edit))
        picks.none()!!.performClick()
        st.idle()
        assertFalse(picks.dialog.isShowing)
        assertEquals("none", RustTwoFinger.shown(stored.getValue())!!.second[1])
        assertEquals(st.s(R.string.two_finger_none), st.pref(R.string.two_finger_down).summary.toString())
        picks = picker()
        assertTrue(picks.none()!!.isChecked)
        assertEquals("nothing to go to: the first", 0, picks.tabs.selectedTabPosition)
        assertEquals(emptyList<String>(), picks.marked())
    }

    @Test
    fun everyTabHasItsOwnGroupAtOneHeightAndTheChosenOnesIsTold() {
        st.open(SettingsRoute.Gestures)
        val picks = picker()
        val pages = picks.dialog.findViewById<View>(R.id.command_pages)!!
        val height = pages.height
        RustTwoFinger.offered().forEachIndexed { i, (group, commands) ->
            picks.open(st.s(KeyShortcutLooks.groupName(group)))
            assertEquals(commands.map(::label), picks.names())
            assertEquals(height, pages.height)
            assertTrue(picks.rows().all { it.height >= 48 * st.activity.resources.displayMetrics.density })
            assertEquals(group.key, group == KeyCommand.Group.Keyboard, picks.tabs.getTabAt(i)!!.badge != null)
        }
        // one stop a row, a radio button said chosen or not; the tab says it has the chosen one
        picks.open(st.s(R.string.shortcut_group_keyboard))
        val row = picks.rows().first { it.isChecked }.createAccessibilityNodeInfo()
        assertEquals(RadioButton::class.java.name to true, row.className to (row.isCheckable && row.isChecked))
        val tab = picks.tabs.getTabAt(picks.tabs.selectedTabPosition)!!.view.createAccessibilityNodeInfo()
        assertTrue(tab.isSelected)
        assertEquals("its name and that", st.s(R.string.shortcut_group_has_chosen, st.s(R.string.shortcut_group_keyboard)), tab.contentDescription.toString())
        assertTrue(st.s(R.string.shortcut_group_keyboard) in tab.contentDescription)
    }

    @Test
    @Config(qualifiers = "zh-rCN-w640dp-h360dp-land-xhdpi", fontScale = 2f)
    fun turnedAtTheLargestFontTheChosenRowAndNoneAreInSight() {
        prefs.set(stored, RustTwoFinger.with(stored.getValue(), 1, "tone_4"))
        st.open(SettingsRoute.Gestures)
        val picks = picker()
        assertEquals(listOf(label(KeyCommand.Tone4)), picks.marked())
        // 无 by 取消, no row of the list's room taken
        val none = picks.dialog.getButton(DialogInterface.BUTTON_NEUTRAL)
        assertTrue(none.getGlobalVisibleRect(Rect()))
        none.performClick()
        st.idle()
        assertEquals("none", RustTwoFinger.shown(stored.getValue())!!.second[1])
    }

    @Test
    fun theSwitchKeepsTheCommandsAndIsCopiedForBeforeTheFirstUnlockAsThePageIsLeft() {
        st.open(SettingsRoute.Gestures)
        val commands = RustTwoFinger.shown(stored.getValue())!!.second
        st.pref(R.string.two_finger_gestures).performClick()
        st.idle()
        assertEquals(false to commands, RustTwoFinger.shown(stored.getValue()))
        assertFalse(st.pref(R.string.two_finger_down).isEnabled)
        st.page.findNavController().popBackStack()
        st.idle()
        val copy = PreferenceManager.getDefaultSharedPreferences(st.activity.applicationContext.createDeviceProtectedStorageContext())
        assertEquals(stored.getValue(), copy.getString(stored.key, ""))
        st.open(SettingsRoute.Gestures)
        st.pref(R.string.two_finger_gestures).performClick()
        st.idle()
        assertEquals(true to commands, RustTwoFinger.shown(stored.getValue()))
        assertTrue(st.pref(R.string.two_finger_down).isEnabled)
    }

    @Test
    fun theZonesHintIsShownAgain() {
        val seen = AppPrefs.getInstance().internal.expandedZonesHintSeen
        prefs.set(seen, "seen")
        st.open(SettingsRoute.Gestures)
        st.pref(R.string.expanded_zones_hint_again).performClick()
        assertEquals("", seen.getValue())
    }
}
