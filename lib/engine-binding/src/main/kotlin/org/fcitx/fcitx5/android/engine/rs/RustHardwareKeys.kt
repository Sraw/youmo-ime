/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import com.sun.jna.internal.Cleaner
import org.fcitx.fcitx5.android.input.hardware.HardwareKeys
import org.fcitx.fcitx5.android.input.hardware.HardwareKeys.Host
import org.fcitx.fcitx5.android.input.hardware.HardwareShortcuts.Action
import org.fcitx.fcitx5.android.input.hardware.HardwareShortcuts.Key

/**
 * A hardware keyboard's input method shortcuts, decided by the board crate's `HardwareKeys` and `Switching` through plain JNI
 * (the ffi crate's `hardware_door.rs`). The keys are the main thread's, what is posted the
 * host's; nothing calls back. Where the library did not load there are no shortcuts.
 */
class RustHardwareKeys(private val port: HardwareKeys.Port) {
    // at the first call, not with the service: by then the library is loaded off the main thread
    private val handle: Long by lazy {
        if (TouchLibrary.loaded) make().also { made -> Cleaner.getCleaner().register(this) { release(made) } } else NOT_LOADED
    }

    // before anything the host's thread asks
    private var restored = false

    private suspend fun Host.switching(op: Int, changed: String? = null): String? {
        if (handle == NOT_LOADED) return null
        val enabled = enabled().toTypedArray()
        if (!restored) {
            restored = true
            port.previous.takeIf { it.isNotEmpty() }?.let { switching(handle, SEE, it, current, enabled) }
        }
        return switching(handle, op, changed, current, enabled)
    }

    private fun applies() = port.shortcutsOn && port.inTextField

    fun down(key: Key, ctrl: Boolean, shift: Boolean, others: Boolean, repeat: Boolean, timeMs: Long): Boolean {
        val flags = listOf(ctrl, shift, others, repeat).foldIndexed(0) { i, f, on -> if (on) f or (1 shl i) else f }
        return pressed(key, flags, timeMs)
    }

    fun up(key: Key, timeMs: Long): Boolean = pressed(key, UP, timeMs)

    private fun pressed(key: Key, flags: Int, timeMs: Long): Boolean {
        if (handle == NOT_LOADED) return false
        TouchLibrary.checkThread()
        val decision = key(handle, key.ordinal, if (applies()) flags or APPLIES else flags, timeMs)
        Action.entries.getOrNull((decision and ACTION) - 1)?.let(::switch)
        return decision and CONSUMED != 0
    }

    private fun switch(action: Action) = port.post job@{
        val from = current
        val to = switching(if (action == Action.TOGGLE) TOGGLE else NEXT) ?: return@job
        activate(to, from, action)
    }

    fun switchLanguage(nowhere: (String) -> Unit) = port.post {
        val from = current
        val to = switching(TOGGLE)
        if (to == null) nowhere(from) else activate(to, from, Action.TOGGLE)
    }

    private suspend fun Host.see(changed: String? = null) {
        switching(SEE, changed)
    }

    fun fieldStarted() = port.post { see() }

    fun inputMethodChanged(im: String) = port.post { see(changed = im) }

    private external fun key(handle: Long, key: Int, flags: Int, timeMs: Long): Int
    private external fun switching(handle: Long, op: Int, changed: String?, current: String, enabled: Array<String>): String?

    private companion object {
        const val NOT_LOADED = 0L

        // hardware_door.rs's
        const val UP = 1 shl 4
        const val APPLIES = 1 shl 5
        const val ACTION = 3
        const val CONSUMED = 1 shl 2
        const val SEE = 0
        const val TOGGLE = 1
        const val NEXT = 2

        @JvmStatic external fun make(): Long
        @JvmStatic external fun release(handle: Long)
    }
}

/** A hardware key the keyboard took, by the board crate's `TakenKey`; none held where the library did not load. */
class RustTakenKey {
    // at the first call, not with the service: by then the library is loaded off the main thread
    private val handle: Long by lazy {
        if (TouchLibrary.loaded) make().also { made -> Cleaner.getCleaner().register(this) { release(made) } } else NOT_LOADED
    }

    fun down(key: Int, repeat: Boolean, take: () -> Boolean): Boolean {
        val took = !repeat && take()
        return if (handle == NOT_LOADED) took else down(handle, key, repeat, took)
    }

    fun up(key: Int): Boolean = handle != NOT_LOADED && up(handle, key)

    private external fun down(handle: Long, key: Int, repeat: Boolean, took: Boolean): Boolean
    private external fun up(handle: Long, key: Int): Boolean

    private companion object {
        const val NOT_LOADED = 0L

        @JvmStatic external fun make(): Long
        @JvmStatic external fun release(handle: Long)
    }
}
