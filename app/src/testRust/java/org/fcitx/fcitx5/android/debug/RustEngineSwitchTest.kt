/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.debug

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.core.EngineBeforeRust
import org.fcitx.fcitx5.android.core.EngineBridge
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.rs.RustEngines
import org.fcitx.fcitx5.android.engine.runtime.EngineChoice
import org.fcitx.fcitx5.android.engine.runtime.EngineChoice.Kind.KOTLIN
import org.fcitx.fcitx5.android.engine.runtime.EngineChoice.Kind.RUST
import org.fcitx.fcitx5.android.engine.runtime.EngineDoors
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.File
import java.lang.reflect.Proxy

/** The switch as the app makes its engine: Rust's when asked, Kotlin's when Rust's fails, the user's data copied once. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class RustEngineSwitchTest {

    private val files: File get() = appContext.filesDir
    private val engineDir get() = File(files, "engine")
    private val switch get() = AppPrefs.getInstance().internal.rustEngine

    // Kotlin's engine stands in: what is checked is which one the choice made
    private var writesDone = true
    private val kotlinDoors = Proxy.newProxyInstance(javaClass.classLoader, arrayOf(EngineDoors::class.java)) { _, m, _ ->
        when (m.name) {
            "awaitWrites" -> writesDone
            else -> null
        }
    } as EngineDoors

    private fun choice() = EngineChoice<EngineBridge>({ kotlinDoors }).also(RustEngineSwitch::register)

    @Before
    fun learned() {
        File(engineDir.apply { mkdirs() }, "log").writeText("kotlin's")
    }

    @After
    fun clean() {
        switch.setValue(false)
        engineDir.deleteRecursively()
        EngineBeforeRust.copyOf(files).deleteRecursively()
        File(files, "engine-writer").delete()
    }

    @Test
    fun theSwitchPicksRustsEngineAndCopiesWhatKotlinsWrote() {
        val choice = choice()
        val bridge = EngineBridge()
        switch.setValue(true)
        val rust = choice.make(bridge)
        assertTrue(rust is RustEngines)
        assertEquals(RUST, choice.inUse)
        assertSame(rust, RustEngineSwitch.current)
        assertEquals("kotlin's", File(EngineBeforeRust.copyOf(files), "log").readText())
        assertTrue(choice.close(rust))
        switch.setValue(false)
        assertSame(kotlinDoors, choice.make(bridge))
        assertEquals(KOTLIN, choice.inUse)
        // the provider's get after the switch back: the Rust engine's handle is let go, its counts still read
        val last = RustEngineSwitch.current!!
        assertEquals(0L, last.busy)
        assertTrue(last.kernel.isNotEmpty())
        assertEquals(0, last.panics)
    }

    @Test
    fun aRustFactoryThatFailsTypesWithKotlins() {
        val choice = choice()
        choice.rust = { throw UnsatisfiedLinkError("no libyoumo_engine_ffi.so") }
        switch.setValue(true)
        assertSame(kotlinDoors, choice.make(EngineBridge()))
        assertEquals(KOTLIN, choice.inUse)
        assertTrue(choice.rustFailed is UnsatisfiedLinkError)
    }

    @Test
    fun theCopyIsMadeOnlyWhenNothingWasKept() {
        val choice = choice()
        assertTrue("the first ever", RustEngineSwitch.copies(choice, files))
        EngineBeforeRust.copy(files)
        assertFalse("not told who wrote last, and a copy: kept", RustEngineSwitch.copies(choice, files))
        choice.make(EngineBridge())
        assertEquals(KOTLIN, EngineBeforeRust.wroteLast(files))
        assertTrue("from Kotlin's", RustEngineSwitch.copies(choice, files))
        writesDone = false
        assertFalse(choice.close(kotlinDoors))
        assertEquals(KOTLIN, choice.kept)
        assertFalse("Kotlin's still writing: kept, and no copy of files half written", RustEngineSwitch.copies(choice, files))
        // the switch asked meanwhile waits for the restart: the engine made is the kept one, nothing copied
        EngineBeforeRust.copyOf(files).deleteRecursively()
        switch.setValue(true)
        assertSame(kotlinDoors, choice.make(EngineBridge()))
        assertFalse(EngineBeforeRust.copyOf(files).exists())
    }

    // what decides is who wrote last, across processes: Kotlin's weeks since an old copy are copied anew
    @Test
    fun aRestartedProcessCopiesWhatKotlinsWroteSinceTheLastCopy() {
        File(EngineBeforeRust.copyOf(files).apply { mkdirs() }, "log").writeText("weeks ago")
        EngineBeforeRust.wrote(files, KOTLIN)
        switch.setValue(true)
        val rust = choice().make(EngineBridge())
        assertEquals("kotlin's", File(EngineBeforeRust.copyOf(files), "log").readText())
        assertEquals(RUST, EngineBeforeRust.wroteLast(files))
        val choice = choice()
        assertTrue(choice.close(rust))
        // restarted with Rust's: what it wrote is not copied over Kotlin's
        File(engineDir, "log").writeText("rust's")
        assertTrue(choice().make(EngineBridge()) is RustEngines)
        assertEquals("kotlin's", File(EngineBeforeRust.copyOf(files), "log").readText())
        RustEngineSwitch.current?.let { choice.close(it) }
    }

    @Test
    fun theCopyIsPutBackWhole() {
        assertFalse("no copy", EngineBeforeRust.restore(files))
        EngineBeforeRust.copy(files)
        File(engineDir, "log").writeText("rust's")
        File(engineDir, "more").writeText("rust's")
        assertTrue(EngineBeforeRust.restore(files))
        assertEquals("kotlin's", File(engineDir, "log").readText())
        assertFalse(File(engineDir, "more").exists())
        assertEquals("kept: the switch may still be on", "kotlin's", File(EngineBeforeRust.copyOf(files), "log").readText())
        assertFalse(File(files, "engine.old").exists())
        assertFalse(File(files, "engine.tmp").exists())
        assertNull(engineDir.listFiles { f -> f.name == "more" }?.firstOrNull())
    }
}
