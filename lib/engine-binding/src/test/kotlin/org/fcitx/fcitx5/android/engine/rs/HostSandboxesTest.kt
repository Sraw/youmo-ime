/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File
import java.net.URL
import java.net.URLClassLoader

/**
 * The host door with the bindings loaded twice, as Robolectric's sandboxes load them: one library, so one callback
 * table in Rust, and a handle map per class loader. A platform callback from the earlier sandbox's host reached the
 * later one's platform, so the host takes the platform's data as values and calls nothing back.
 */
class HostSandboxesTest {

    private val parity = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")
    private val repo = parity.canonicalFile.parentFile.parentFile.parentFile

    // the app's classes anew, the JDK's, Kotlin's and JNA's shared, as a sandbox's loader does
    private class Sandbox(urls: Array<URL>, parent: ClassLoader) : URLClassLoader(urls, parent) {
        override fun loadClass(name: String, resolve: Boolean): Class<*> = synchronized(getClassLoadingLock(name)) {
            if (!name.startsWith("org.fcitx.")) return super.loadClass(name, resolve)
            findLoadedClass(name) ?: findClass(name)
        }
    }

    private inner class Probe {
        private val loader = Sandbox(
            System.getProperty("java.class.path").split(File.pathSeparator).map { File(it).toURI().toURL() }.toTypedArray(),
            javaClass.classLoader,
        )
        private val probe = loader.loadClass(SandboxProbe::class.java.name).getDeclaredConstructor().newInstance()

        fun call(name: String, vararg args: String): Any? =
            probe.javaClass.getMethod(name, *args.map { String::class.java }.toTypedArray()).invoke(probe, *args)

        fun open() = call("open", parity.path, repo.path)
    }

    @Test
    fun aSandboxMadeLaterLeavesTheEarliersCallbacksTheirOwn() {
        val earlier = Probe().apply { open() }
        val later = Probe().apply { open() }
        try {
            assertEquals(listOf("亞", "亞"), listOf(later.call("shown"), earlier.call("shown")))
        } finally {
            later.call("close")
            earlier.call("close")
        }
    }
}
