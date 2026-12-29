/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import android.content.Context
import android.os.SystemClock
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.rs.RustQuickSwitch
import org.fcitx.fcitx5.android.utils.appContext

/**
 * Where 🌐, a swipe's 切输入法, 长按空格 轮换 and Ctrl+Shift go (RustQuickSwitch decides), told every change of input
 * method; [keep] is given the one before the current, [previous] at the start. Any thread.
 */
class InputMethodQuickSwitch private constructor(
    private val rust: RustQuickSwitch,
    private val quick: () -> Boolean,
    private val keep: (String) -> Unit,
    private val clock: () -> Long,
) {
    constructor(previous: String, quick: () -> Boolean, keep: (String) -> Unit, clock: () -> Long = SystemClock::uptimeMillis) :
        this(RustQuickSwitch(previous), quick, keep, clock)

    /** "" for none. */
    val previous get() = rust.previous.orEmpty()

    private var kept = previous

    /** A password field's own, kept nowhere: this one stays as if the field had not been. */
    fun forPassword() = InputMethodQuickSwitch(rust.forPassword(), quick, keep = {}, clock)

    fun changed(im: String) {
        rust.changed(im)
        keepPrevious()
    }

    fun fieldPut(im: String) {
        rust.fieldPut(im)
        keepPrevious()
    }

    /** Null: nowhere to go. */
    fun press(current: String, enabled: List<String>): String? = rust.press(current, enabled, clock(), quick()).also { keepPrevious() }

    fun target(current: String, enabled: List<String>): String? = rust.target(current, enabled, clock(), quick())

    @Synchronized
    private fun keepPrevious() {
        val now = previous
        if (now != kept) keep(now).also { kept = now }
    }

    companion object {
        private var made: Pair<Context, InputMethodQuickSwitch>? = null

        /** The keyboard's: the service, the keys and 选输入法 share one, made anew with the app (each JVM test has its own). */
        val shared: InputMethodQuickSwitch
            @Synchronized get() {
                val app = appContext
                return made?.takeIf { it.first === app }?.second ?: of().also { made = app to it }
            }

        fun of(prefs: AppPrefs.Internal = AppPrefs.getInstance().internal) = InputMethodQuickSwitch(
            prefs.lastOtherInputMethod.getValue(),
            { prefs.quickSwitchInputMethods.getValue() },
            { prefs.lastOtherInputMethod.setValue(it) },
        )
    }
}
