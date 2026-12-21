/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.DialogInterface
import androidx.appcompat.app.AlertDialog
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
import org.robolectric.shadows.ShadowDialog

/** 手势: a way's command picked from the key swipes' grouped list, 无 a button of its own. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN-w393dp-h851dp-port-440dpi")
class GestureSettingsFragmentTest {

    @get:Rule
    val prefs = PrefsRule()

    private val st = SettingsHarness()

    @After
    fun close() = st.close()

    private fun label(c: KeyCommand) = st.s(KeyShortcutLooks.of(c).label)

    private fun picker(): AlertDialog {
        st.pref(R.string.two_finger_down).performClick()
        st.idle()
        return ShadowDialog.getLatestDialog() as AlertDialog
    }

    @Test
    fun aWaysCommandIsPickedUnderTheKeySwipesGroupsOrSetToNone() {
        st.open(SettingsRoute.Gestures)
        var dialog = picker()
        val list = dialog.listView
        val items = (0 until list.adapter.count).map { list.adapter.getItem(it).toString() }
        assertEquals(items.toString(), st.s(R.string.shortcut_group_edit), items[0])
        val stroke = items.indexOf(st.s(R.string.shortcut_group_stroke))
        assertTrue(items.toString(), stroke > 0 && items.indexOf(label(KeyCommand.Tone1)) > stroke)
        assertTrue(items.toString(), items.indexOf(label(KeyCommand.Toolbar)) in items.indexOf(st.s(R.string.shortcut_group_keyboard)) until stroke)
        // the default's checked
        assertEquals(items.indexOf(label(KeyCommand.Toolbar)), list.checkedItemPosition)
        list.performItemClick(null, items.indexOf(label(KeyCommand.Tone1)), 0)
        st.idle()
        val stored = AppPrefs.getInstance().internal.twoFingerGestures
        assertEquals("tone_1", RustTwoFinger.shown(stored.getValue())!!.second[1])
        assertEquals(label(KeyCommand.Tone1), st.pref(R.string.two_finger_down).summary.toString())
        dialog = picker()
        dialog.getButton(DialogInterface.BUTTON_NEUTRAL).performClick()
        st.idle()
        assertEquals("none", RustTwoFinger.shown(stored.getValue())!!.second[1])
        assertEquals(st.s(R.string.two_finger_none), st.pref(R.string.two_finger_down).summary.toString())
    }

    @Test
    fun theSwitchKeepsTheCommandsAndIsCopiedForBeforeTheFirstUnlockAsThePageIsLeft() {
        val stored = AppPrefs.getInstance().internal.twoFingerGestures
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
