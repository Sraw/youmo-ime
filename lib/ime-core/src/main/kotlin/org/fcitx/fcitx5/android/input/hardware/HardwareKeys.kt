/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.hardware

import org.fcitx.fcitx5.android.engine.InputMethodCatalog

/** A hardware keyboard's input method shortcuts; what they switch is [Port.post]ed, in order with the keys' own jobs. */
class HardwareKeys(private val port: Port) {

    /** Read each key. */
    interface Port {
        val shortcutsOn: Boolean

        /** Not one of raw keys (a game's or a terminal), where every key is the app's, Ctrl+Space too. */
        val inTextField: Boolean

        fun post(job: suspend Host.() -> Unit)
    }

    /** The host's thread's. */
    interface Host {
        val current: String
        suspend fun enabled(): List<String>
        suspend fun activate(to: String, from: String, shortcut: HardwareShortcuts.Action)
    }

    private val shortcuts = HardwareShortcuts()

    // the host thread's: the Chinese input method last in use, for Shift or Ctrl+Space to come back to from English
    private var leftForEnglish: String? = null

    // for Ctrl+Space to tell on the main thread whether a toggle has somewhere to go; nothing seen yet, it has
    @Volatile
    private var seen: Pair<String, List<String>>? = null

    /** [others]: Alt, Meta. Whether it goes no further. */
    fun down(key: HardwareShortcuts.Key, ctrl: Boolean, shift: Boolean, others: Boolean, repeat: Boolean, timeMs: Long): Boolean {
        if (!shortcutsApply()) {
            if (!repeat) shortcuts.passed(key)
            return false
        }
        return applyShortcut(shortcuts.down(key, ctrl, shift, others, repeat, timeMs, ::hasToggle))
    }

    fun up(key: HardwareShortcuts.Key, timeMs: Long): Boolean {
        val decision = shortcuts.up(key, timeMs)
        // no longer applying since it went down, nothing is switched; a Space taken then still goes no further
        return applyShortcut(if (shortcutsApply()) decision else decision.copy(action = null))
    }

    private fun shortcutsApply() = port.shortcutsOn && port.inTextField

    // with nowhere to go, Ctrl+Space is no shortcut: it goes on, through fcitx (whose own TriggerKeys native-lib
    // clears), to the app (an editor's completion)
    private fun hasToggle(): Boolean {
        val (current, enabled) = seen ?: return true
        return InputMethodSwitch.canToggle(current, enabled, InputMethodCatalog.ENGLISH)
    }

    private suspend fun Host.see() {
        seen = current to enabled()
    }

    /** The list maybe changed in the settings. */
    fun fieldStarted() = port.post { see() }

    private fun applyShortcut(decision: HardwareShortcuts.Decision): Boolean {
        when (decision.action) {
            HardwareShortcuts.Action.TOGGLE -> switchInputMethod(HardwareShortcuts.Action.TOGGLE) { current, enabled ->
                InputMethodSwitch.toggle(current, enabled, leftForEnglish, InputMethodCatalog.ENGLISH)
            }
            HardwareShortcuts.Action.NEXT -> switchInputMethod(HardwareShortcuts.Action.NEXT) { current, enabled ->
                InputMethodSwitch.next(current, enabled)
            }
            null -> {}
        }
        return decision.consumed
    }

    private fun switchInputMethod(
        shortcut: HardwareShortcuts.Action,
        target: (current: String, enabled: List<String>) -> String?,
    ) = port.post job@{
        val from = current
        val enabled = enabled()
        // a Ctrl held across several Spaces sees it here
        seen = from to enabled
        val to = target(from, enabled) ?: return@job
        activate(to, from, shortcut)
    }

    /** Androidfrontend tells the enabled list set anew as a change too. */
    fun inputMethodChanged(im: String) = port.post {
        if (im != InputMethodCatalog.ENGLISH) leftForEnglish = im
        see()
    }
}
