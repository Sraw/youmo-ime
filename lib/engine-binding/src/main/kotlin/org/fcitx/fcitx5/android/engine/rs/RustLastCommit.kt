/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import com.sun.jna.internal.Cleaner

/** What last went into a field, for 重复上屏 (the board crate's `last_commit`). Main thread only. */
class RustLastCommit {
    private val handle = if (TouchLibrary.loaded) make() else NOT_LOADED

    init {
        val held = handle
        if (held != NOT_LOADED) Cleaner.getCleaner().register(this) { release(held) }
    }

    /** [talk]: the voice talk's whose stretch [text] is. [hidden]: a password's, a private field's, a terminal's, or a clip's shown as dots. */
    fun told(text: String, talk: Int?, hidden: Boolean) {
        if (handle != NOT_LOADED) told(handle, text, talk ?: NO_TALK, hidden)
    }

    /** Null where the key does nothing: in a [password], or while something is typed. Empty: nothing to repeat, to be said. */
    fun repeat(password: Boolean, typing: Boolean): String? = if (handle == NOT_LOADED) null else repeat(handle, password, typing)

    fun forget() {
        if (handle != NOT_LOADED) forget(handle)
    }

    private external fun told(handle: Long, text: String, talk: Int, hidden: Boolean)
    private external fun repeat(handle: Long, password: Boolean, typing: Boolean): String?
    private external fun forget(handle: Long)

    private companion object {
        const val NOT_LOADED = 0L
        const val NO_TALK = -1

        @JvmStatic external fun make(): Long
        @JvmStatic external fun release(handle: Long)
    }
}
