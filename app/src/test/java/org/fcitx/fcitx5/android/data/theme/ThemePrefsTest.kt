/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.theme

import android.content.Context
import androidx.core.content.edit
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.prefs.ManagedPreferenceUi
import org.fcitx.fcitx5.android.scene.look.LegacyLook
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** The level lists read the keys their preferences write, and hidden-settings resets leave what they set. */
@RunWith(RobolectricTestRunner::class)
// the real application: a theme preference reaches the theme manager
@Config(application = FcitxApplication::class)
class ThemePrefsTest {

    private val sp = RuntimeEnvironment.getApplication().getSharedPreferences("theme-prefs-test", Context.MODE_PRIVATE)

    @Before
    fun empty() {
        sp.edit { clear() }
    }

    private fun ThemePrefs.level(key: String) =
        managedPreferencesUi.filterIsInstance<ManagedPreferenceUi.Levels>().single { it.key == key }.current()

    @Test
    fun aLevelListShowsTheLevelOfWhatItsPreferencesHold() {
        val prefs = ThemePrefs(sp)
        val lists = listOf("keyboard_height_level", "keyboard_side_padding_level", "keyboard_bottom_padding_level")
        // untouched: 跟随主题, first
        assertEquals(listOf(0, 0, 0), lists.map { prefs.level(it) })
        // not following: standard height, no padding; 底部边距's 无 is an older version's
        sp.edit {
            listOf("keyboard_height_follow_theme", "keyboard_side_padding_follow_theme", "keyboard_bottom_padding_follow_theme")
                .forEach { putBoolean(it, false) }
        }
        assertEquals(listOf(3, 1, 3), lists.map { prefs.level(it) })
    }

    // 跟随主题 resets the numbers to defaults; picking a level stops following
    @Test
    fun followingTheThemeIsPickedAndLeft() {
        val list = ThemePrefs(sp).managedPreferencesUi.filterIsInstance<ManagedPreferenceUi.Levels>()
            .single { it.key == "keyboard_side_padding_level" }
        list.pick(3)
        assertFalse(sp.getBoolean("keyboard_side_padding_follow_theme", true))
        assertEquals(24 to 120, sp.getInt("keyboard_side_padding", -1) to sp.getInt("keyboard_side_padding_landscape", -1))
        assertEquals(3, list.current())
        list.pick(0)
        assertTrue(sp.getBoolean("keyboard_side_padding_follow_theme", false))
        assertFalse(sp.contains("keyboard_side_padding"))
        assertFalse(sp.contains("keyboard_side_padding_landscape"))
        assertEquals(0, list.current())
        // 无 is the defaults, yet a choice of its own: not following
        list.pick(1)
        assertFalse(sp.getBoolean("keyboard_side_padding_follow_theme", true))
        assertEquals(1, list.current())
        assertFalse(list.pick(4))
    }

    // the keyboard reads 紧凑 by ime-core's numbers
    @Test
    @Config(qualifiers = "zh-rCN")
    fun theHeightLevelsStartAtCompact() {
        val list = ThemePrefs(sp).managedPreferencesUi.filterIsInstance<ManagedPreferenceUi.Levels>()
            .single { it.key == "keyboard_height_level" }
        val app = RuntimeEnvironment.getApplication()
        assertEquals(listOf("跟随主题", "紧凑", "矮", "标准", "高", "很高"), list.createUi(app).entries.map { it.toString() })
        val held = { sp.getInt("keyboard_height_percent", -1) to sp.getInt("keyboard_height_percent_landscape", -1) }
        list.pick(1)
        assertEquals(20 to 34, held())
        assertEquals(1, list.current())
        list.pick(2)
        assertEquals(26 to 42, held())
    }

    // the numbers and 贴底's flag are what 0.7.3 reads as the same place
    @Test
    @Uat("ST-402")
    fun theBottomPaddingIsFlushOrTheUsersOwnDistance() {
        val list = ThemePrefs(sp).managedPreferencesUi.filterIsInstance<ManagedPreferenceUi.BottomPadding>().single()
        val held = { listOf("keyboard_bottom_padding", "keyboard_bottom_padding_landscape", "keyboard_bottom_flush").map { sp.getInt(it, -1) } }
        list.pick(1)
        assertEquals(listOf(0, 0, 1), held())
        assertEquals(1, list.current())
        list.own(56, 30)
        assertEquals(listOf(56, 30, 1), held())
        assertFalse(sp.getBoolean("keyboard_bottom_padding_follow_theme", true))
        assertEquals(2, list.current())
        list.own(0, 0)
        assertEquals(1, list.current())
        assertTrue(list.pick(0))
        assertEquals(listOf(-1, -1, -1), held())
        assertEquals(0, list.current())
    }

    @Test
    @Uat("ST-402")
    fun whatASliderNotMovedKeepsIsGoneWithAnotherChoice() {
        val list = ThemePrefs(sp).managedPreferencesUi.filterIsInstance<ManagedPreferenceUi.BottomPadding>().single()
        val over = { listOf("keyboard_bottom_over", "keyboard_bottom_over_landscape").map { sp.getInt(it, -2) } }
        val keep = { sp.edit { putInt("keyboard_bottom_over", -1); putInt("keyboard_bottom_over_landscape", 0) } }
        list.own(0, 0)
        keep()
        assertEquals("no 贴底: turned it is over the bar", 2, list.current())
        list.pick(1)
        assertEquals(listOf(-1, -1), over())
        list.own(70, 48)
        keep()
        list.pick(0)
        assertEquals(listOf(-2, -2), over())
    }

    // the four in this order, then the following note; older keys are the migrations' to set
    @Test
    fun theKeyStyleSectionIsItsFourAndALine() {
        val keys = ThemePrefs(sp).managedPreferencesUi.map { it.key }
        val note = keys.indexOf("key_style_note")
        assertTrue(note >= 0)
        val shown = listOf("key_border_choice", "key_h_spacing_choice", "key_v_spacing_choice", "key_radius_choice")
        assertEquals(shown, keys.filter { it in shown })
        for (key in shown) assertTrue(key, keys.indexOf(key) in 0 until note)
        for (gone in listOf("key_border", "key_spacing_level", "key_radius_level", "key_spacing_choice")) assertFalse(gone, gone in keys)
    }

    // a backup's settings may hold another type under a key
    @Test
    fun aMarkOfAnotherTypeIsNoMark() {
        sp.edit { putString("keyboard_sizes_follow_migrated", "x") }
        assertFalse(ThemePrefs(sp).sizeFollowMigrated)
    }
}
