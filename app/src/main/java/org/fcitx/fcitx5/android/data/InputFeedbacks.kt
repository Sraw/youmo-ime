/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data

import android.media.AudioManager
import android.os.Trace
import android.os.VibrationEffect
import android.provider.Settings
import android.view.HapticFeedbackConstants
import android.view.View
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.ManagedPreferenceEnum
import org.fcitx.fcitx5.android.engine.rs.RustKeySound
import org.fcitx.fcitx5.android.scene.theme.SoundKey
import org.fcitx.fcitx5.android.utils.appContext
import org.fcitx.fcitx5.android.utils.audioManager
import org.fcitx.fcitx5.android.utils.getSystemSettings
import org.fcitx.fcitx5.android.utils.vibrator

object InputFeedbacks {

    enum class InputFeedbackMode(override val stringRes: Int) : ManagedPreferenceEnum {
        FollowingSystem(R.string.following_system_settings),
        Enabled(R.string.enabled),
        Disabled(R.string.disabled);
    }

    private var systemSoundEffects = false
    private var systemHapticFeedback = false

    fun syncSystemPrefs() {
        systemSoundEffects = getSystemSettings<Int>(Settings.System.SOUND_EFFECTS_ENABLED) == 1
        // it says "Replaced by using android.os.VibrationAttributes.USAGE_TOUCH"
        // but gives no clue about how to use it, and this one still works
        @Suppress("DEPRECATION")
        systemHapticFeedback = getSystemSettings<Int>(Settings.System.HAPTIC_FEEDBACK_ENABLED) == 1
    }

    /** The system's own touch sounds or touch vibration switch, as read at [syncSystemPrefs]: 跟随系统 plays by it. */
    fun systemOn(sound: Boolean): Boolean = if (sound) systemSoundEffects else systemHapticFeedback

    private val keyboardPrefs = AppPrefs.getInstance().keyboard

    private val soundOnKeyPress by keyboardPrefs.soundOnKeyPress
    private val soundOnKeyPressVolume by keyboardPrefs.soundOnKeyPressVolume
    private val hapticOnKeyPress by keyboardPrefs.hapticOnKeyPress
    private val buttonPressVibrationMilliseconds by keyboardPrefs.buttonPressVibrationMilliseconds
    private val buttonLongPressVibrationMilliseconds by keyboardPrefs.buttonLongPressVibrationMilliseconds
    private val buttonPressVibrationAmplitude by keyboardPrefs.buttonPressVibrationAmplitude
    private val buttonLongPressVibrationAmplitude by keyboardPrefs.buttonLongPressVibrationAmplitude

    private val vibrator = appContext.vibrator

    private val hasAmplitudeControl = vibrator.hasAmplitudeControl()

    fun hapticFeedback(view: View, longPress: Boolean = false) {
        when (hapticOnKeyPress) {
            InputFeedbackMode.Enabled -> {}
            InputFeedbackMode.Disabled -> return
            InputFeedbackMode.FollowingSystem -> if (!systemHapticFeedback) return
        }
        val duration: Long
        val amplitude: Int
        val hfc: Int
        if (longPress) {
            duration = buttonLongPressVibrationMilliseconds.toLong()
            amplitude = buttonLongPressVibrationAmplitude
            hfc = HapticFeedbackConstants.LONG_PRESS
        } else {
            duration = buttonPressVibrationMilliseconds.toLong()
            amplitude = buttonPressVibrationAmplitude
            hfc = HapticFeedbackConstants.KEYBOARD_TAP
        }

        // there is `VibrationEffect.DEFAULT_AMPLITUDE` but no default duration;
        // also `VibrationEffect.createOneShot()` only accepts positive duration.
        // so changing amplitude without changing duration makes no sense
        if (duration != 0L) {
            // on Android 13, if system haptic feedback was disabled, `vibrator.vibrate()` won't work
            // but `view.performHapticFeedback()` with `FLAG_IGNORE_GLOBAL_SETTING` still works
            if (hasAmplitudeControl && amplitude != 0) {
                vibrator.vibrate(VibrationEffect.createOneShot(duration, amplitude))
            } else {
                val ve = VibrationEffect.createOneShot(duration, VibrationEffect.DEFAULT_AMPLITUDE)
                vibrator.vibrate(ve)
            }
        } else {
            var flags = HapticFeedbackConstants.FLAG_IGNORE_VIEW_SETTING
            if (hapticOnKeyPress == InputFeedbackMode.Enabled) {
                // it says "Starting TIRAMISU only privileged apps can ignore user settings for touch feedback"
                // but we still seem to be able to use `FLAG_IGNORE_GLOBAL_SETTING`
                @Suppress("DEPRECATION")
                flags = flags or HapticFeedbackConstants.FLAG_IGNORE_GLOBAL_SETTING
            }
            view.performHapticFeedback(hfc, flags)
        }
    }

    /** 按键音音色: the selected theme's sounds where it has them, or the system's always. */
    enum class KeySoundSource(override val stringRes: Int) : ManagedPreferenceEnum {
        FollowTheme(R.string.key_sound_source_theme),
        System(R.string.key_sound_source_system);
    }

    private val keySoundSource by keyboardPrefs.keySoundSource

    private val audioManager = appContext.audioManager

    /**
     * Whether it sounds, then which and how loud ([RustKeySound]); [system]: the click where no theme sound plays,
     * [own] the file the theme drawn gives the key alone.
     */
    fun soundEffect(key: SoundKey, system: SoundKey = key, own: String? = null) {
        Trace.beginSection("InputFeedbacks.soundEffect")
        try {
            val plays = soundPlays()
            val fromTheme = keySoundSource == KeySoundSource.FollowTheme
            ThemeSounds.sync(plays && fromTheme)
            if (!plays) return
            play(key, system, own, fromTheme, soundOnKeyPressVolume)
        } finally {
            Trace.endSection()
        }
    }

    /** As a press would play it at [volume] (0 the system's), on slider release; plays whether or not the keys would. */
    fun previewSound(volume: Int) {
        val fromTheme = keySoundSource == KeySoundSource.FollowTheme
        ThemeSounds.sync(fromTheme)
        play(SoundKey.LETTER, SoundKey.LETTER, null, fromTheme, volume)
    }

    private fun play(key: SoundKey, system: SoundKey, own: String?, fromTheme: Boolean, volume: Int) {
        val sounds = ThemeSounds.shared
        val choice = RustKeySound.choose(key, sounds.given, sounds.loaded, fromTheme, volume, system, own?.let(sounds::hasOwn))
        val loudness = RustKeySound.volume(choice)
        val played = when {
            !RustKeySound.ofTheme(choice) -> return playSystemClick(RustKeySound.key(choice), loudness)
            RustKeySound.ownOf(choice) -> sounds.play(own, loudness)
            else -> sounds.play(RustKeySound.key(choice), loudness)
        }
        if (!played) playSystemClick(system, RustKeySound.systemVolume(volume))
    }

    private fun soundPlays(): Boolean = when (soundOnKeyPress) {
        InputFeedbackMode.Enabled -> true
        InputFeedbackMode.Disabled -> false
        InputFeedbackMode.FollowingSystem -> systemSoundEffects
    }

    /** Loaded ahead of the first press, where they would play. */
    fun syncSounds() = ThemeSounds.sync(soundPlays() && keySoundSource == KeySoundSource.FollowTheme)

    private fun playSystemClick(key: SoundKey, volume: Float) = audioManager.playSoundEffect(fx(key), volume)

    // the system has no click of its own for a function key
    private fun fx(key: SoundKey): Int = when (key) {
        SoundKey.SPACE -> AudioManager.FX_KEYPRESS_SPACEBAR
        SoundKey.BACKSPACE -> AudioManager.FX_KEYPRESS_DELETE
        SoundKey.ENTER -> AudioManager.FX_KEYPRESS_RETURN
        SoundKey.LETTER, SoundKey.FUNCTION -> AudioManager.FX_KEYPRESS_STANDARD
    }

    /** The service is gone. */
    fun releaseSounds() = ThemeSounds.shared.release()

}