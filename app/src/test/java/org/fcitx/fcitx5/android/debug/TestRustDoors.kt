/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.debug

import com.sun.jna.Library
import com.sun.jna.Native
import org.fcitx.fcitx5.android.engine.rs.RustEngines
import org.fcitx.fcitx5.android.engine.rs.ffi.Opened
import org.fcitx.fcitx5.android.engine.runtime.EngineDoors
import java.io.File
import java.lang.reflect.InvocationTargetException
import java.lang.reflect.Proxy
import java.nio.ByteBuffer
import java.nio.file.Files
import java.util.concurrent.Callable
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.ExecutionException
import java.util.concurrent.Executors

/** An engine data file by its path; a FileNotFoundException for one there is not. */
fun interface Blobs {
    fun load(path: String): ByteBuffer
}

/** The Rust engine in the app's JVM tests, its data in memory or in files. */
object TestRustDoors {
    /** [blobs]' engine: each written to a file it maps, learning in [user] if any. To be made on the thread that calls it, the host's. */
    fun engines(blobs: Blobs, user: File? = null): RustEngines {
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
            file?.let(::region) ?: Opened.Missing("no $path")
        }
        return RustEngines(RustEngines.Parts(open = open, userDir = user, background = false))
    }

    /**
     * The Rust engine of [parts], every door on a thread of its own, as the host's: for callers on several threads
     * (a settings page's coroutines), as the binding answers on the thread that made it alone.
     */
    fun onOwnThread(parts: RustEngines.Parts): EngineDoors {
        val thread = Executors.newSingleThreadExecutor { Thread(it, "rust-doors").apply { isDaemon = true } }
        fun <T> on(call: () -> T): T = try {
            thread.submit(Callable(call)).get()
        } catch (e: ExecutionException) {
            throw (e.cause as? InvocationTargetException)?.targetException ?: e.cause ?: e
        }
        val made = on { RustEngines(parts) }
        return Proxy.newProxyInstance(EngineDoors::class.java.classLoader, arrayOf(EngineDoors::class.java)) { _, method, args ->
            on { method.invoke(made, *(args ?: emptyArray())) }.also { if (method.name == "close") thread.shutdown() }
        } as EngineDoors
    }

    /** [file] as the engine maps it, opened by the C library: no Android under a plain JVM test. */
    fun region(file: File): Opened {
        val fd = libc.open(file.path, 0)
        return if (fd < 0) Opened.Missing("no $file") else Opened.Region(fd, 0u, file.length().toULong())
    }

    private val libc: LibC = Native.load("c", LibC::class.java)

    private interface LibC : Library {
        fun open(path: String, flags: Int): Int
    }
}
