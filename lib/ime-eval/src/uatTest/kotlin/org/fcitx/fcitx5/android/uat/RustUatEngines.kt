/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import com.sun.jna.Library
import com.sun.jna.Native
import org.fcitx.fcitx5.android.engine.rs.ffi.Opened
import org.fcitx.fcitx5.android.engine.rs.RustEngines
import org.fcitx.fcitx5.android.engine.runtime.EngineDoors
import java.io.File

/** [UatEngines]' engine under `-Puat.engine=rust`: the Rust engine's binding over the same data and user files. */
class RustUatEngines : (UatEngines.Made) -> EngineDoors {
    override fun invoke(made: UatEngines.Made): EngineDoors = RustEngines(
        RustEngines.Parts(
            open = { path -> opened(made.roots, path) },
            userDir = made.userDir,
            onError = made.onError,
            additions = { RustEngines.Added(made.additions(), made.dictionaryFile(), made.indexes()) },
            installFile = made.installFile,
            clock = made.clock,
            // in place, as Kotlin's here runs its warm-ups: what a case sees does not hang on a thread's timing
            background = false,
            log = { level, message -> if (level >= LOG_WARNING) System.err.println("rust engine: $message") },
            // the app's doors, so the cases hold them to Kotlin's
            jni = true,
        ),
    )

    private interface LibC : Library {
        fun open(path: String, flags: Int): Int
    }

    internal companion object {
        const val LOG_WARNING = 2
        private val libc: LibC = Native.load("c", LibC::class.java)

        // an asset by its path under the data roots, or a file by its absolute path; the descriptor the engine's own
        fun opened(roots: List<File>, path: String): Opened {
            val file = File(path).takeIf { it.isAbsolute && it.isFile } ?: roots.map { File(it, path) }.firstOrNull { it.isFile }
                ?: return Opened.Missing("no $path")
            val fd = libc.open(file.path, 0)
            if (fd < 0) return Opened.Missing("$path did not open")
            return Opened.Region(fd, 0u, file.length().toULong())
        }
    }
}
