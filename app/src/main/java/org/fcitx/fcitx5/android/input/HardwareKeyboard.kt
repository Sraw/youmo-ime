/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import android.view.KeyEvent
import org.fcitx.fcitx5.android.core.HostApi
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.engine.rs.RustHardwareKeys
import org.fcitx.fcitx5.android.input.hardware.HardwareKeys
import org.fcitx.fcitx5.android.input.hardware.HardwareShortcuts
import timber.log.Timber

/**
 * The decisions are [RustHardwareKeys]'; what it does to fcitx is [post]ed. [inTextField]: not one of raw keys
 * (`EditorInfo.isTypeNull`). [switchable]: what can be switched to in the field, of the enabled ones.
 */
class HardwareKeyboard(
    private val post: (suspend HostApi.() -> Unit) -> Unit,
    private val inTextField: () -> Boolean,
    private val shortcutsOn: () -> Boolean,
    private val quickSwitch: () -> InputMethodQuickSwitch,
    private val switchable: (Array<InputMethodEntry>) -> Array<InputMethodEntry> = { it },
) {

    private val keys = RustHardwareKeys(object : HardwareKeys.Port {
        override val shortcutsOn get() = this@HardwareKeyboard.shortcutsOn()
        override val inTextField get() = this@HardwareKeyboard.inTextField()
        override val previous get() = quickSwitch().previous
        override fun post(job: suspend HardwareKeys.Host.() -> Unit) = this@HardwareKeyboard.post { Host(this).job() }
    })

    private inner class Host(private val api: HostApi) : HardwareKeys.Host {
        override val current get() = api.inputMethodEntryCached.uniqueName
        override suspend fun enabled() = switchable(api.enabledIme()).map { it.uniqueName }
        override suspend fun activate(to: String, from: String, shortcut: HardwareShortcuts.Action) {
            // Ctrl+Shift as 🌐: after a pause back to the one used before
            val target = if (shortcut == HardwareShortcuts.Action.NEXT) quickSwitch().press(from, enabled()) ?: to else to
            Timber.d("hardware keyboard $shortcut: $from -> $target")
            api.activateIme(target)
        }
    }

    /** [others]: Alt, Meta. Whether it goes no further. */
    fun down(keyCode: Int, ctrl: Boolean, shift: Boolean, others: Boolean, repeat: Boolean, timeMs: Long): Boolean =
        keys.down(keyOf(keyCode), ctrl, shift, others, repeat, timeMs)

    fun up(keyCode: Int, timeMs: Long): Boolean = keys.up(keyOf(keyCode), timeMs)

    fun fieldStarted() = keys.fieldStarted()

    /** The keyboard's own 中英切换; [nowhere] is told the one typed with where there is nothing to go to, on the host's thread. */
    fun switchLanguage(nowhere: (String) -> Unit) = keys.switchLanguage(nowhere)

    fun inputMethodChanged(im: String) = keys.inputMethodChanged(im)

    private fun keyOf(keyCode: Int) = when (keyCode) {
        KeyEvent.KEYCODE_SHIFT_LEFT, KeyEvent.KEYCODE_SHIFT_RIGHT -> HardwareShortcuts.Key.SHIFT
        KeyEvent.KEYCODE_CTRL_LEFT, KeyEvent.KEYCODE_CTRL_RIGHT -> HardwareShortcuts.Key.CTRL
        KeyEvent.KEYCODE_SPACE -> HardwareShortcuts.Key.SPACE
        else -> HardwareShortcuts.Key.OTHER
    }
}
