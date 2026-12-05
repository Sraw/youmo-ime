/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import org.fcitx.fcitx5.android.data.replaceDirectory
import org.fcitx.fcitx5.android.data.restoreDirectory
import java.io.File
import java.io.IOException

/**
 * The user's engine data (`files/engine`) as it was before a switch to the Rust engine, the latest one only: the
 * developer page puts it back. Both engines write the same files, so this is the way back from a Rust bug that spoilt them.
 */
object EngineBeforeRust {
    private const val ENGINE = "engine"
    private const val COPY = "engine-before-rust"

    fun copyOf(files: File) = File(files, COPY)

    /** Copied after the engine before has closed and its writes are done; replaces the last copy only once whole. */
    fun copy(files: File) {
        val engine = File(files, ENGINE)
        if (!engine.isDirectory) return
        replaceDirectory(copyOf(files), File(files, "$COPY.tmp")) { staged -> engine.copyRecursively(staged) }
    }

    /**
     * Puts the copy back as `files/engine`, only while no engine runs (the host stopped). The renames are
     * [restoreDirectory]'s: one killed between them is put back before the engine opens its files.
     * @return false if there is no copy
     */
    fun restore(files: File): Boolean {
        val engine = File(files, ENGINE)
        val copy = copyOf(files)
        restoreDirectory(engine)
        if (!copy.isDirectory) return false
        val aside = File(engine.path + ".old")
        aside.deleteRecursively()
        if (engine.exists() && !engine.renameTo(aside)) throw IOException("cannot move ${engine.name} aside")
        if (!copy.renameTo(engine)) {
            aside.renameTo(engine)
            throw IOException("cannot put ${copy.name} in place")
        }
        aside.deleteRecursively()
        return true
    }
}
