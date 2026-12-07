/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.debug

import com.sun.jna.Library
import com.sun.jna.Native
import org.fcitx.fcitx5.android.engine.platform.Blobs
import org.fcitx.fcitx5.android.engine.rs.Opened
import org.fcitx.fcitx5.android.engine.rs.RustEngines
import org.fcitx.fcitx5.android.engine.runtime.EngineDoors
import java.io.File
import java.lang.reflect.InvocationTargetException
import java.lang.reflect.Proxy
import java.nio.file.Files
import java.util.concurrent.ConcurrentHashMap

/** The app's tests' small engine (tinyEngineSide) as the Rust one's under `-Pyoumo.engine=rust`: each blob written to a file it maps. */
class TestRustDoors : (Blobs) -> EngineDoors {
    override fun invoke(blobs: Blobs): EngineDoors {
        val dir = Files.createTempDirectory("rust-blobs").toFile().also { d -> Runtime.getRuntime().addShutdownHook(Thread { d.deleteRecursively() }) }
        // each blob written once: rewritten under a mapping still live, the engine would read the bytes changing
        val written = ConcurrentHashMap<String, File>()
        val open = { path: String ->
            val file = written[path] ?: runCatching { blobs.load(path) }.getOrNull()?.let { bytes ->
                File(dir, path.replace('/', '_')).also { f ->
                    f.writeBytes(ByteArray(bytes.remaining()).also { bytes.duplicate().get(it) })
                    written[path] = f
                }
            }
            val fd = file?.let { libc.open(it.path, 0) } ?: -1
            if (file == null || fd < 0) Opened.Missing("no $path") else Opened.Region(fd, 0u, file.length().toULong())
        }
        // made at the first door, on the host's thread: the binding answers on the thread that made it alone
        val made by lazy(LazyThreadSafetyMode.NONE) { RustEngines(RustEngines.Parts(open = open, background = false)) }
        return Proxy.newProxyInstance(EngineDoors::class.java.classLoader, arrayOf(EngineDoors::class.java)) { _, method, args ->
            try {
                method.invoke(made, *(args ?: emptyArray()))
            } catch (e: InvocationTargetException) {
                throw e.targetException
            }
        } as EngineDoors
    }

    private interface LibC : Library {
        fun open(path: String, flags: Int): Int
    }

    private companion object {
        val libc: LibC = Native.load("c", LibC::class.java)
    }
}
