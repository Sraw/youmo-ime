/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.os.SystemClock
import android.view.View
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.fcitx.fcitx5.android.data.InputFeedbacks
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.scene.theme.SoundKey

/**
 * A key's [KeyGesture.Platform]: its one timer in the scope [scopeOf] gives (the main thread's, the window's lifetime),
 * [wake] the gesture's, and what it is felt on.
 */
class KeyWakeTimer(
    private val feedback: () -> View,
    scopeOf: () -> CoroutineScope,
    private val wake: (Long) -> Long,
) : KeyGesture.Platform {

    // found once: a key held as its view is taken off without a cancel has no window to look it up in any more
    private val scope by lazy(scopeOf)

    private var job: Job? = null

    override val uptimeMs: Long get() = SystemClock.uptimeMillis()

    override val longPressDelayMs: Long get() = longPressDelay.toLong()

    override fun wakeAt(atMs: Long) {
        job?.cancel()
        job = null
        if (atMs == KeyGesture.NEVER) return
        job = scope.launch {
            var at = atMs
            while (at != KeyGesture.NEVER) {
                // at least a ms: a run of late wakes still lets the lift in
                delay(maxOf(1, at - SystemClock.uptimeMillis()))
                at = wake(SystemClock.uptimeMillis())
            }
        }
    }

    override fun buzz(longPress: Boolean) = InputFeedbacks.hapticFeedback(feedback(), longPress)

    override fun sound(key: SoundKey, system: SoundKey, own: String?) = InputFeedbacks.soundEffect(key, system, own)

    companion object {
        val longPressDelay by AppPrefs.getInstance().keyboard.longPressDelay
    }
}
