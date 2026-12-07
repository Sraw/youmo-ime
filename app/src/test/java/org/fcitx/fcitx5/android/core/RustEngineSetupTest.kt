/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import android.os.Bundle
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.data.pack.PackUnavailableException
import org.fcitx.fcitx5.android.data.pack.TestShelves
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.debug.RustEngineProbe
import org.fcitx.fcitx5.android.engine.handwriting.HandwritingSession
import org.fcitx.fcitx5.android.engine.learn.control.BackupOp
import org.fcitx.fcitx5.android.engine.learn.control.BackupResult
import org.fcitx.fcitx5.android.engine.rs.RustEngines
import org.fcitx.fcitx5.android.engine.runtime.EngineDoors
import org.fcitx.fcitx5.android.utils.causes
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.IOException

/** The Rust engine as the app makes it, with no text pack too, and what the shell's probe tells of it. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class RustEngineSetupTest {

    private val maker = EngineBridge.engineMaker

    @Before
    fun packs() {
        TestShelves.use()
        // the JNI door's natives bind in one class loader a JVM: JNA alone here, as TestRustDoors
        RustEngineSetup.newEngine = { RustEngines(it.withoutJni()) }
    }

    @After
    fun clean() {
        RustEngineSetup.newEngine = ::RustEngines
        RustEngineSetup.enginePanics = { it.panics }
        RustEngineSetup.countPanicsAfresh()
        EngineBridge.engineMaker = maker
        TestShelves.use()
    }

    private fun RustEngines.Parts.withoutJni() = RustEngines.Parts(
        open = open, userDir = userDir, onError = onError, additions = additions, emojiShows = emojiShows, textShows = textShows,
        simplifier = simplifier, installFile = installFile, appVersion = appVersion, legacyFiles = legacyFiles, clock = clock,
        background = false, addresses = addresses, putAddresses = putAddresses, unkept = unkept, kernel = kernel,
        kernelTested = kernelTested, between = between, log = log, packUnavailable = packUnavailable, panicked = panicked, jni = false,
    )

    // a fresh install: Rust's all the same, its data-free doors answering as the host calls them where nothing catches
    @Test
    fun withoutTheTextPackTheEngineIsRustsAndAnswersTheDataFreeDoors() {
        TestShelves.use(text = false)
        val bridge = EngineBridge()
        EngineBridge.engineMaker = RustEngineSetup::make
        val engine = bridge.engines
        assertTrue(engine is RustEngines)
        assertSame(engine, RustEngineSetup.current)
        assertEquals("the about page's: the kernel Rust's runs", (engine as RustEngines).kernel, ThisDevice.kernelName)
        assertFalse(EngineBridge.engineDown)
        engine.voiceEditsEnd()
        engine.voiceSaid("你好", null, hinted = false)
        assertFalse(engine.context("pinyin", "你好"))
        assertEquals(HandwritingSession.NO_PIECE, engine.inkEnded)
        assertEquals(BackupResult(), engine.learning(null, BackupOp.SetAuto(true)))
        val thrown = assertThrows(IOException::class.java) { engine.userWords() }
        assertTrue("the pack's own, which the keyboard names: $thrown", thrown.causes().any { it is PackUnavailableException })
        bridge.close()
    }

    // the panics on an engine's own threads, read before the next engine is made: counted once, a make that threw too
    @Test
    fun anEnginesPanicsAreCountedOnceAsTheNextIsMade() {
        val pref = AppPrefs.getInstance().internal.rustEnginePanics
        val before = pref.getValue()
        var told = 0
        RustEngineSetup.enginePanics = { told }
        val bridge = EngineBridge()
        val first = RustEngineSetup.make(bridge)
        assertTrue(EngineBridge.slot.close(first))
        told = 1
        val second = RustEngineSetup.make(bridge)
        assertEquals("the first engine's, as the second is made", before + 1, pref.getValue())
        assertTrue(EngineBridge.slot.close(second))
        RustEngineSetup.newEngine = { throw UnsatisfiedLinkError("no libyoumo_engine_ffi.so") }
        assertThrows(UnsatisfiedLinkError::class.java) { RustEngineSetup.make(bridge) }
        assertThrows(UnsatisfiedLinkError::class.java) { RustEngineSetup.make(bridge) }
        assertEquals("the second's, once: not again at the makes that threw", before + 2, pref.getValue())
    }

    // the probe's get: the counts, the engine made last's own, and why there is none
    @Test
    fun theProbeTellsTheEnginesCountsAndALoadFailure() {
        val bridge = EngineBridge()
        EngineBridge.engineMaker = RustEngineSetup::make
        bridge.engines
        val told = Bundle().also(RustEngineProbe::told)
        assertEquals("none", told.getString("failed"))
        assertEquals(RustEngineSetup.remakes, told.getInt("remakes"))
        assertTrue("$told", told.containsKey("kernel") && told.containsKey("busy") && told.containsKey("enginePanics"))
        bridge.close()
        EngineBridge.engineMaker = { throw UnsatisfiedLinkError("no libyoumo_engine_ffi.so") }
        bridge.engines
        assertEquals("java.lang.UnsatisfiedLinkError: no libyoumo_engine_ffi.so", Bundle().also(RustEngineProbe::told).getString("failed"))
        bridge.close()
        EngineBridge.engineMaker = RustEngineSetup::make
        bridge.engines
        assertNull("made again: no failure told", EngineBridge.loadFailed)
        bridge.close()
    }

    // `slow -1` would wrap to years as the binding's u64
    @Test
    fun aSlowBelowZeroIsRefused() {
        assertThrows(IllegalArgumentException::class.java) { RustEngineProbe.slowWrites(-1) }
    }
}
