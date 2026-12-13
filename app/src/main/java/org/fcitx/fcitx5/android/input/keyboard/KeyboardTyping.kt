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

    // a lone keyboard's, told what is typed at each ask
    private val own by lazy { RustTypingClock() }

    /** 笔画筛选 draws on the keys now: the rule is Rust's, as on iOS and HarmonyOS. */
    @Suppress("LongParameterList")
    fun draws(chosen: Boolean, password: Boolean, address: Boolean, tempMode: Boolean, im: String, filters: Boolean): Boolean {
        val now = SystemClock.uptimeMillis()
        val clock = clock ?: own.also { it.typed(composing(), now) }
        return clock.draws(now, chosen, password, address, tempMode, im, filters)
    }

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
        if (T9Keyboard.startsLetter(action) || (action as? KeyAction.HostKeyAction)?.touch != null || (action as? KeyAction.SymAction)?.touch != null) clock?.letter(SystemClock.uptimeMillis())
    }

    private companion object {
        const val HINT_TIMES = 3
    }
}
