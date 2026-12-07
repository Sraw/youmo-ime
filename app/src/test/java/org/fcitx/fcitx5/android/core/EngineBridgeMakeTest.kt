/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.engine.learn.control.BackupResult
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.runtime.EngineDoors
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.IOException
import java.lang.reflect.Proxy

/** The bridge over [EngineBridge.slot]: the engine it made kept till its close, and dropped then whatever it throws. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class EngineBridgeMakeTest {

    private val maker = EngineBridge.engineMaker

    private var made = 0
    private var learning: (LearningOp) -> LearningResult = { BackupResult() }
    private var closeThrows = false

    // an engine of the registered kind: what is checked is what the bridge does with it
    private fun doors() = Proxy.newProxyInstance(javaClass.classLoader, arrayOf(EngineDoors::class.java)) { _, m, args ->
        when (m.name) {
            "learning" -> learning(args[1] as LearningOp)
            "close" -> if (closeThrows) throw IllegalStateException("the Rust engine panicked") else null
            "awaitWrites" -> true
            "getBroken" -> false
            else -> null
        }
    } as EngineDoors

    private val bridge = EngineBridge().also {
        EngineBridge.engineMaker = { made++; doors() }
    }

    @After
    fun makerBack() {
        EngineBridge.engineMaker = maker
    }

    // its data not open, an engine refusing the app's settings is kept, not made again at each use (each a thread or two)
    @Test
    fun anEngineThatRefusesTheSettingsIsMadeOnce() {
        learning = { throw IOException("the text pack is Missing") }
        val first = bridge.engines
        assertSame(first, bridge.engines)
        assertEquals(1, made)
        bridge.close()
    }

    @Test
    fun anEngineWhoseCloseThrowsIsNotHandedOutAgain() {
        val first = bridge.engines
        closeThrows = true
        assertThrows(IllegalStateException::class.java) { bridge.close() }
        closeThrows = false
        assertTrue(first !== bridge.engines)
        assertEquals(2, made)
        bridge.close()
    }
}
