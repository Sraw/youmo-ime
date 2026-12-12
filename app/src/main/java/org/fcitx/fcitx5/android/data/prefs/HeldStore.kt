/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 */
package org.fcitx.fcitx5.android.data.prefs

import android.content.SharedPreferences
import timber.log.Timber

/**
 * The settings' store, its writes held back while their file is replaced: [store] writes all it has in memory, so one setting
 * written after would put every old one back over the file. Held, a write is dropped: the process ends next.
 */
internal class HeldStore(val store: SharedPreferences) : SharedPreferences by store {

    // a process's first: nothing is held yet
    init {
        held = false
    }

    @Synchronized
    fun hold(on: Boolean) {
        held = on
    }

    override fun edit(): SharedPreferences.Editor = Editor(store.edit())

    // said: where the replacing fails the store opens again and the process goes on without what was dropped
    @Synchronized
    private fun <T> unlessHeld(other: T, write: () -> T): T = if (held) other.also { Timber.w("a settings write dropped: their file being replaced") } else write()

    private inner class Editor(private val editor: SharedPreferences.Editor) : SharedPreferences.Editor {
        private fun put(what: SharedPreferences.Editor.() -> Unit): SharedPreferences.Editor = apply { editor.what() }

        override fun putString(key: String?, value: String?) = put { putString(key, value) }
        override fun putStringSet(key: String?, values: MutableSet<String>?) = put { putStringSet(key, values) }
        override fun putInt(key: String?, value: Int) = put { putInt(key, value) }
        override fun putLong(key: String?, value: Long) = put { putLong(key, value) }
        override fun putFloat(key: String?, value: Float) = put { putFloat(key, value) }
        override fun putBoolean(key: String?, value: Boolean) = put { putBoolean(key, value) }
        override fun remove(key: String?) = put { remove(key) }
        override fun clear() = put { clear() }
        override fun commit() = unlessHeld(false) { editor.commit() }
        override fun apply() = unlessHeld(Unit) { editor.apply() }
    }

    companion object {
        /** For the crash handler, which writes the store itself. */
        @Volatile
        var held = false
            private set
    }
}
