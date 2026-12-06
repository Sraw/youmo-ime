/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import org.fcitx.fcitx5.android.data.replaceDirectory
import org.fcitx.fcitx5.android.engine.runtime.EngineChoice
import java.io.File
import java.io.IOException

/**
 * The user's engine data (`files/engine`) as it was before a switch to the Rust engine, the latest one only: the
 * developer page puts it back. Both engines write the same files, so this is the way back from a Rust bug that spoilt
 * them. Which kind opened them last ([wrote]) is kept beside them, as a process restarted knows it no other way.
 */
object EngineBeforeRust {
    private const val ENGINE = "engine"
    private const val COPY = "engine-before-rust"
    private const val WRITER = "engine-writer"

    fun copyOf(files: File) = File(files, COPY)

    /**
     * Copied after the engine before has closed and its writes are done; replaces the last copy only once whole.
     * A copy that fails drops the last one: restoring it would lose what Kotlin's engine learned since.
     */
    fun copy(files: File) {
        val engine = File(files, ENGINE)
        if (!engine.isDirectory) return
        try {
            replaceDirectory(copyOf(files), File(files, "$COPY.tmp")) { staged -> engine.copyRecursively(staged) }
        } catch (e: IOException) {
            forget(files)
            throw e
        }
    }

    /**
     * Puts the copy back as `files/engine`, only while no engine runs (the host stopped), keeping the copy: the
     * switch may still be on, and its next engine copies nothing ([wroteLast] is Rust's). One killed between the
     * renames is put back before the engine opens its files ([replaceDirectory]).
     * @return false if there is no copy
     */
    fun restore(files: File): Boolean {
        val copy = copyOf(files)
        if (!copy.isDirectory) return false
        replaceDirectory(File(files, ENGINE), File(files, "$ENGINE.tmp")) { staged -> copy.copyRecursively(staged) }
        return true
    }

    /** Learning cleared: the copy holds what was cleared, and a restore would bring it back. */
    fun forget(files: File) {
        copyOf(files).deleteRecursively()
    }

    /** The kind that opened `files/engine` last, as [wrote] said; null if never told. */
    fun wroteLast(files: File): EngineChoice.Kind? = try {
        EngineChoice.Kind.valueOf(File(files, WRITER).readText().trim())
    } catch (_: IOException) {
        null
    } catch (_: IllegalArgumentException) {
        null
    }

    /** Told before [kind] opens `files/engine`. */
    fun wrote(files: File, kind: EngineChoice.Kind) {
        File(files, WRITER).writeText(kind.name)
    }
}
