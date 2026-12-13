/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.content.Context
import android.os.SystemClock
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.rs.RustTypingClock

/** What typing means to one keyboard's touches: 打字时不触发编辑类滑动, 只从没有下滑命令的键起笔, strokes while typing. */
internal class KeyboardTyping(
    private val context: Context,
    private val composing: () -> Boolean,
    // whether a shown key of this definition is one a stroke starts on: a letter, 九键's digits and 1, 14/18 键's letters
    private val strokeKey: (SwipeKey) -> Boolean,
) {
    private val prefs = AppPrefs.getInstance()

    /** The keyboard window's, one for every keyboard; without one (tests of a lone keyboard) as typed. */
    var clock: RustTypingClock? = null

    /** The notice above the keys with nothing to take back. */
    var tell: (String) -> Unit = {}

    /** (the swipes that edit do nothing, a stroke may be drawn) */
    fun now(): Pair<Boolean, Boolean> = clock?.read(SystemClock.uptimeMillis()) ?: composing().let { it to it }

    /** Whether [def]'s swipes that edit do nothing now. */
    fun guarded(def: SwipeKey) = prefs.keyboard.swipeGuardTyping.getValue() && now().first && strokeKey(def)

    // said the first few times only: after that it is known
    fun swallowed() {
        val shown = prefs.internal.swipeGuardHintShown
        if (shown.getValue() >= HINT_TIMES) return
        shown.setValue(shown.getValue() + 1)
        tell(context.getString(R.string.swipe_guard_hint))
    }

    fun keyOnly(hasDownCommand: () -> Boolean) = prefs.keyboard.strokePlainKeys.getValue() && hasDownCommand()

    // a typing key's tap carries its place; 九键's digits none
    fun tapped(action: KeyAction) {
        if (T9Keyboard.startsLetter(action) || (action as? KeyAction.HostKeyAction)?.touch != null || (action as? KeyAction.SymAction)?.touch != null) clock?.letter()
    }

    private companion object {
        const val HINT_TIMES = 3
    }
}
