/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.pinyin

/**
 * The last [capacity] values [make] built, keyed by the settings that alone shape them: rebuilding after
 * any setting change was most of a session's creation time. Never stale; [make] must not keep mutable
 * parts of the key. Locked: evaluation threads share them.
 */
internal class SettingsMemo<K : Any, V : Any>(private val capacity: Int, private val make: (K) -> V) {
    private val held = object : LinkedHashMap<K, V>(capacity + 1, 1f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<K, V>?) = size > capacity
    }

    // makes under the lock: a caller waits for another thread's build (the warm-up's) rather than building twice
    @Synchronized
    operator fun get(key: K): V = held[key] ?: make(key).also { held[key] = it }

    @Synchronized
    operator fun contains(key: K): Boolean = held.containsKey(key)

    /** [key]'s value if held, made by no one and not counted as a use: a check keeps nothing from being let go. */
    @Synchronized
    fun peek(key: K): V? = held.entries.firstOrNull { it.key == key }?.value

    internal val size: Int
        @Synchronized get() = held.size
}
