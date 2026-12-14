/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import com.sun.jna.Library
import com.sun.jna.Native
import org.fcitx.fcitx5.android.engine.platform.Clock
import org.fcitx.fcitx5.android.engine.rs.ffi.Opened
import org.fcitx.fcitx5.android.engine.runtime.EngineDoors
import org.fcitx.fcitx5.android.engine.runtime.Engines
import java.io.File
import java.nio.ByteBuffer
import java.nio.file.Files
import java.util.concurrent.ConcurrentHashMap

/**
 * ime-core's `EnginesFixture` engine as the Rust one's (`youmo.engines.doors`, hostCoreOnRust): the fixture's data,
 * built in memory, written to files the engine maps; the user's files in a directory of their own.
 */
class FixtureRustDoors : ((String) -> ByteBuffer, Boolean, Clock, () -> Engines.Additions?) -> EngineDoors {
    override fun invoke(load: (String) -> ByteBuffer, userFiles: Boolean, clock: Clock, additions: () -> Engines.Additions?): EngineDoors {
        val dir = Files.createTempDirectory("fixture-rust").toFile().also { d -> Runtime.getRuntime().addShutdownHook(Thread { d.deleteRecursively() }) }
        // each file written once: rewritten under a mapping still live, the engine would read the bytes changing
        val written = ConcurrentHashMap<String, File>()
        val open = { path: String ->
            val file = written[path] ?: runCatching { load(path) }.getOrNull()?.let { bytes ->
                File(dir, "data/" + path.replace('/', '_')).also { f ->
                    f.parentFile.mkdirs()
                    f.writeBytes(ByteArray(bytes.remaining()).also { bytes.duplicate().get(it) })
                    written[path] = f
                }
            }
            val fd = file?.let { libc.open(it.path, 0) } ?: -1
            if (file == null || fd < 0) Opened.Missing("no $path") else Opened.Region(fd, 0u, file.length().toULong())
        }
        val user = if (userFiles) File(dir, "user").also { it.mkdirs() } else null
        val added = { additions()?.let { RustEngines.Added(it, merged = null, indexes = null) } }
        return RustEngines(RustEngines.Parts(open = open, userDir = user, clock = clock, additions = added, background = false))
    }

    private interface LibC : Library {
        fun open(path: String, flags: Int): Int
    }

    private companion object {
        val libc: LibC = Native.load("c", LibC::class.java)
    }
}
