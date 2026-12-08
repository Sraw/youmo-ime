/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import com.sun.jna.internal.Cleaner

/**
 * One hold of ⌫ (the board crate's `BackspaceHold`), shared with the gesture that began it: asked on the host's thread.
 * Where the library did not load it never stops one.
 */
class RustBackspaceHold internal constructor(private val handle: Long) {

    /** A hardware ⌫'s. */
    constructor() : this(if (TouchLibrary.loaded) make() else NOT_LOADED)

    init {
        val held = handle
        if (held != NOT_LOADED) Cleaner.getCleaner().register(this) { release(held) }
    }

    /** [composing] as every key before it left things. */
    fun press(composing: Boolean) {
        if (handle != NOT_LOADED) press(handle, composing)
    }

    /** Whether it goes on as a backspace. */
    fun repeat(composing: Boolean): Boolean = handle == NOT_LOADED || repeat(handle, composing)

    /** The host does not see strokes on the keys: something was typed as it began. */
    fun taken() = press(composing = true)

    private external fun press(handle: Long, composing: Boolean)
    private external fun repeat(handle: Long, composing: Boolean): Boolean

    private companion object {
        const val NOT_LOADED = 0L

        @JvmStatic external fun make(): Long
        @JvmStatic external fun release(handle: Long)
    }
}
