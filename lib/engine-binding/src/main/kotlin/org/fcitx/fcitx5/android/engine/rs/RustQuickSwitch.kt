/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

/**
 * 🌐 and the other ways to the next input method, by the board crate's `quick_switch` (policy_door.rs's op 29): after a
 * pause back to the one used before, pressed again soon on down the list. The state crosses each way; any thread, one
 * call at a time. Where the library did not load, the list's next as ever.
 */
class RustQuickSwitch(previous: String?) {
    // the crate's own text of it (QuickSwitch::encode), whose first field alone is a state of only the previous
    private var state = previous.orEmpty()

    /** In use before the current one: what the platform keeps across restarts. */
    @Volatile
    var previous: String? = previous?.takeIf { it.isNotEmpty() }
        private set

    /** The input method changed, by whatever. */
    @Synchronized
    fun changed(im: String) {
        ask(CHANGED, im, 0L, false, emptyList())
    }

    /** Where a press at [nowMs] goes; null: nowhere. [quick]: the setting. */
    @Synchronized
    fun press(current: String, enabled: List<String>, nowMs: Long, quick: Boolean): String? =
        ask(PRESS, current, nowMs, quick, enabled) ?: next(current, enabled)

    /** Where a press would go, nothing changed (选输入法's finger). */
    @Synchronized
    fun target(current: String, enabled: List<String>, nowMs: Long, quick: Boolean): String? =
        if (TouchLibrary.loaded) ask(TARGET, current, nowMs, quick, enabled) else next(current, enabled)

    private fun ask(kind: Int, im: String, nowMs: Long, quick: Boolean, enabled: List<String>): String? {
        val read = KeyPolicyDoor.ask(29) {
            number(kind).text(state).text(im).text(nowMs.toString()).flag(quick).texts(enabled)
        } ?: return null
        val to = read.text()
        val previous = read.text()
        val state = read.text()!!
        // a target is a look ahead: nothing kept
        if (kind != TARGET) this.previous = previous.also { this.state = state }
        return to
    }

    // the library not loaded: as the host's enumerate
    private fun next(current: String, enabled: List<String>): String? {
        if (TouchLibrary.loaded) return null
        val after = enabled.indexOf(current) + 1
        return (enabled.drop(after) + enabled.take(after)).firstOrNull { it != current }
    }

    private companion object {
        const val CHANGED = 0
        const val PRESS = 1
        const val TARGET = 2
    }
}
