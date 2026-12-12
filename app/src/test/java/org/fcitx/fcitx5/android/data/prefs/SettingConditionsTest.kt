/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.prefs

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.data.InputFeedbacks.InputFeedbackMode
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.input.keyboard.KeyDrawing
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.fcitx.fcitx5.android.ui.main.settings.im.InputMethodSettings
import org.fcitx.fcitx5.android.utils.appContext
import org.fcitx.fcitx5.android.utils.vibrator
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/**
 * The rows the schema's conditions grey out or hide do so as the settings they read are set. contract: the conditions in
 * the shared schema (lib/engine-rs/settings/export/settings/schema.json, [org.fcitx.fcitx5.android.settings.SettingsSchema.shipped]),
 * which mutation of the Kotlin does not see.
 */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class SettingConditionsTest {

    @get:Rule
    val prefs = PrefsRule()

    private val app = AppPrefs.getInstance()

    private fun enabled(provider: ManagedPreferenceProvider, key: String) = provider.managedPreferencesUi.single { it.key == key }.isEnabled()

    // a row's condition is looked up as the row first asks: one the schema lacks fails here, not on a settings page
    @Test
    fun everyRowsConditionIsInTheSchema() {
        val providers = listOf(app.internal, app.keyboard, app.candidates, app.clipboard, app.symbols, app.advanced, ThemeManager.prefs)
        providers.flatMap { it.managedPreferencesUi }.forEach { it.isEnabled() }
    }

    @Test
    fun soundVibrationClipboardAndThemeRowsFollowTheirSwitch() {
        val keyboard = app.keyboard
        keyboard.hapticOnKeyPress.setValue(InputFeedbackMode.Disabled)
        keyboard.soundOnKeyPress.setValue(InputFeedbackMode.Disabled)
        app.clipboard.clipboardListening.setValue(false)
        ThemeManager.prefs.followSystemDayNightTheme.setValue(false)
        val off = listOf(
            enabled(keyboard, "vibration_strength_level"), enabled(keyboard, "key_sound_source"), enabled(keyboard, "button_sound_volume"),
            enabled(app.clipboard, "clipboard_limit"), enabled(app.clipboard, "clipboard_clear_urls"), enabled(ThemeManager.prefs, "light_mode_theme"),
        )
        assertEquals(List(6) { false }, off)
        keyboard.hapticOnKeyPress.setValue(InputFeedbackMode.Enabled)
        keyboard.soundOnKeyPress.setValue(InputFeedbackMode.FollowingSystem)
        app.clipboard.clipboardListening.setValue(true)
        ThemeManager.prefs.followSystemDayNightTheme.setValue(true)
        val on = listOf(
            enabled(keyboard, "vibration_strength_level"), enabled(keyboard, "key_sound_source"), enabled(keyboard, "button_sound_volume"),
            enabled(app.clipboard, "clipboard_limit"), enabled(app.clipboard, "clipboard_clear_urls"), enabled(ThemeManager.prefs, "light_mode_theme"),
        )
        assertEquals(List(6) { true }, on)
    }

    @Test
    fun inputMethodPagesShowAndGreyTheirRowsAsTheSchemaSays() {
        val lift = SettingConditions.shown(AppPrefs.STROKE_LIFT)
        app.keyboard.keyDrawing.setValue(KeyDrawing.Glide)
        assertEquals(false, lift(emptyMap()))
        app.keyboard.keyDrawing.setValue(KeyDrawing.StrokeFilter)
        assertEquals(true, lift(emptyMap()))
        assertEquals(true, SettingConditions.shown(EngineSettings.STROKE_SINGLES)(emptyMap()))
        val unless = InputMethodSettings.Unless(EngineSettings.ABBREVIATIONS, EngineSettings.SHUANGPIN_UNPAIRED_SLIPS, 0)
        assertEquals(listOf(true, false), listOf("True", "False").map { unless.holds(mapOf(EngineSettings.ABBREVIATIONS to it)) })
        val drawn = listOf(false, true)
        assertEquals(drawn, drawn.map { SettingConditions.shown("pinyin_nine_keys", emptyMap(), mapOf("pinyin_nine_drawn" to it)) })
        assertEquals(drawn, drawn.map { SettingConditions.shown("english_nine_keys", emptyMap(), mapOf("english_nine_drawn" to it)) })
        assertEquals(drawn, drawn.map { SettingConditions.shown(AppPrefs.TABLE_KEYBOARD_LAYOUT, emptyMap(), mapOf("user_letter_layouts" to it)) })
    }

    // the stored Ints must reach the schema as its Longs, or 0 ms would never match and the row would stay enabled
    @Test
    fun amplitudeFollowsTheDurationsWhereTheVibratorTakesOne() {
        shadowOf(appContext.vibrator).setHasAmplitudeControl(true)
        val keyboard = app.keyboard
        prefs.set(keyboard.hapticOnKeyPress, InputFeedbackMode.Enabled)
        val amplitude = SettingConditions.enabled(app::valueOf, "button_vibration_press_amplitude")
        prefs.set(keyboard.buttonPressVibrationMilliseconds, 0)
        prefs.set(keyboard.buttonLongPressVibrationMilliseconds, 0)
        val zero = amplitude()
        prefs.set(keyboard.buttonPressVibrationMilliseconds, 1)
        assertEquals(listOf(false, true), listOf(zero, amplitude()))
        shadowOf(appContext.vibrator).setHasAmplitudeControl(false)
        assertEquals(false, amplitude())
    }

    @Test
    fun strokeSinglesShowWhereASwipeIsAStroke() {
        prefs.set(app.keyboard.keyDrawing, KeyDrawing.Glide)
        val singles = SettingConditions.shown(EngineSettings.STROKE_SINGLES)
        val before = singles(emptyMap())
        prefs.set(app.internal.keySwipes, SwipeSlots.Default.with("full/c", false, SwipeSlot.Command(KeyCommand.StrokePie)).serialize())
        assertEquals(listOf(false, true), listOf(before, singles(emptyMap())))
    }
}
