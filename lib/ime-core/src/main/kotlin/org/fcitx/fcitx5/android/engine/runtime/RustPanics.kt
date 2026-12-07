/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

/**
 * The Rust engine's panics in one process, at its doors and on its own threads alike, across the engines a restart
 * makes. An engine tells its own total, which [seen] reads as it grows: at a door's panic, and once more before the
 * next engine is made. Thread-safe.
 */
class RustPanics(private val counted: (Int) -> Unit) {
    // of the engine made last, those already counted
    private var engines = 0

    /** The engine made last has panicked [engineTotal] times so far; [counted] is told the new ones. */
    @Synchronized
    fun seen(engineTotal: Int) {
        val new = engineTotal - engines
        if (new <= 0) return
        engines = engineTotal
        counted(new)
    }

    /** A Rust engine is made, the one before [seen] last. */
    @Synchronized
    fun made() {
        engines = 0
    }
}
