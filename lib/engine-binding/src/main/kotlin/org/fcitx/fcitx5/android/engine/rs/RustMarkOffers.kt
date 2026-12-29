/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import com.sun.jna.internal.Cleaner

/** What the bar offers in place of the mark the nine keys' 1 typed (the board crate's `mark_offers`). Main thread only. */
class RustMarkOffers {
    /** [text] in place of [replacing], where that is still before the cursor. */
    data class Replaced(val text: String, val replacing: String)

    private val handle = if (TouchLibrary.loaded) make() else NOT_LOADED

    init {
        val held = handle
        if (held != NOT_LOADED) Cleaner.getCleaner().register(this) { release(held) }
    }

    /** The key typed [mark]; [lists] the user's (`key_lists`), [marks] as the punctuation maps them. */
    fun typed(mark: String, lists: String, marks: Map<String, String>) {
        if (handle != NOT_LOADED) typed(handle, mark, lists, marks.flatMap { listOf(it.key, it.value) }.toTypedArray())
    }

    fun shown(): List<String> = if (handle == NOT_LOADED) emptyList() else shown(handle)?.split(NEXT).orEmpty()

    fun pick(index: Int): Replaced? {
        if (handle == NOT_LOADED) return null
        val (text, replacing) = pick(handle, index)?.split(NEXT) ?: return null
        return Replaced(text, replacing)
    }

    /** Anything else pressed or written, the cursor moved, another field. False: none were offered. */
    fun end(): Boolean = handle != NOT_LOADED && end(handle)

    private external fun typed(handle: Long, mark: String, lists: String, marks: Array<String>)
    private external fun shown(handle: Long): String?
    private external fun pick(handle: Long, index: Int): String?
    private external fun end(handle: Long): Boolean

    private companion object {
        const val NOT_LOADED = 0L
        const val NEXT = '\u001f'

        @JvmStatic external fun make(): Long
        @JvmStatic external fun release(handle: Long)
    }
}
