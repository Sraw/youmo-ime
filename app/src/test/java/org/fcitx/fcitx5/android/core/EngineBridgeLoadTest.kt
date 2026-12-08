/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import android.os.Looper
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.PINYIN
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.until
import org.fcitx.fcitx5.android.engine.runtime.EngineEvent
import org.fcitx.fcitx5.android.engine.runtime.EngineUnavailable
import org.fcitx.fcitx5.android.engine.runtime.EngineUnavailableException
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.utils.appContext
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
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** A Rust library that does not load: no engine, the keys handed back, the keyboard told once. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class EngineBridgeLoadTest {

    private val maker = EngineBridge.engineMaker
    private val bridge = EngineBridge()
    private val said = ArrayList<String>()

    @Before
    fun sayer() {
        EngineNotices.forgetToldOnce()
        EngineNotices.sayer = EngineNotices.Sayer { message, _ -> said += message; true }
    }

    @After
    fun back() {
        bridge.close()
        EngineBridge.engineMaker = maker
        // made once more so the next test's bridge does not start with this one's failure
        bridge.engines
        bridge.close()
        EngineNotices.sayer = null
        EngineNotices.forgetToldOnce()
    }

    private fun key(b: EngineBridge = bridge) = b.answer(PINYIN) { b.engines.onEvent(PINYIN, EngineEvent.CHAR, 'n'.code) }

    @Test
    fun aLibraryThatDoesNotLoadHandsTheKeysBackAndIsSaidOnce() {
        assertRows(
            listOf(
                UnsatisfiedLinkError("no libyoumo_engine_ffi.so"),
                ExceptionInInitializerError(IllegalStateException("JNA's dispatch")),
                // the binding's own check (UniFFI's checksum, a JNA runtime error): no more a library to type with
                IllegalStateException("the binding's checksum"),
            ),
            { it.javaClass.simpleName },
        ) { thrown ->
            said.clear()
            EngineBridge.engineMaker = { throw thrown }
            // a bridge of its own: a row that fails leaves the next nothing latched
            val b = EngineBridge()
            try {
                assertTrue(b.engines is EngineUnavailable)
                assertSame(thrown, EngineBridge.loadFailed)
                assertTrue(EngineBridge.engineDown)
                assertThrows(EngineUnavailableException::class.java) { key(b) }
                assertNull("latched: handed back uncalled", key(b))
                shadowOf(Looper.getMainLooper()).idle()
                // its own words, before the text pack's check (which would hold the keys a whole pack's read)
                assertEquals(listOf(appContext.getString(R.string.engine_failed_to_load)), said)
            } finally {
                b.close()
            }
            // not latched for the next row: each row's engineDown is its own
            assertFalse(EngineBridge.engineDown)
        }
    }

    @Test
    fun aHostWhoseLibraryDoesNotLoadHandsKeysBackAndSaysSo() {
        EngineBridge.engineMaker = { throw UnsatisfiedLinkError("no libyoumo_engine_ffi.so") }
        val events = HostLog<HostEvent>()
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Unconfined)
        val host = KotlinHost(appContext).apply {
            scope.launch { eventFlow.collect(events::add) }
            start()
            until("the host ready") { isReady }
        }
        try {
            runBlocking { host.sendKey('n', 0u, 0, up = false, timestamp = 0) }
            val back = events.list().filterIsInstance<HostEvent.Key>().single()
            assertEquals('n'.code, back.unicode)
            assertTrue(runBlocking { host.isEmpty() && host.enabledIme().isEmpty() })
            shadowOf(Looper.getMainLooper()).idle()
            assertEquals(listOf(appContext.getString(R.string.engine_failed_to_load)), said)
        } finally {
            host.stop()
            scope.cancel()
        }
        assertFalse(host.isReady)
    }

    @Test
    fun aLockBeforeAnyKeyboardShowsIsSaidWhenOneDoes() {
        var shown = false
        EngineNotices.sayer = EngineNotices.Sayer { message, _ -> shown.also { if (it) said += message } }
        EngineBridge.engineMaker = { throw UnsatisfiedLinkError("no libyoumo_engine_ffi.so") }
        assertThrows(EngineUnavailableException::class.java) { key() }
        shadowOf(Looper.getMainLooper()).idle()
        assertEquals(emptyList<String>(), said)
        shown = true
        EngineNotices.keyboardShown()
        shadowOf(Looper.getMainLooper()).idle()
        assertEquals(listOf(appContext.getString(R.string.engine_failed_to_load)), said)
        // once: still locked, the next key and keyboard say nothing more
        assertNull(key())
        EngineNotices.keyboardShown()
        shadowOf(Looper.getMainLooper()).idle()
        assertEquals(1, said.size)
    }

    @Test
    fun aLockPutRightBeforeAKeyboardShowsIsNotSaid() {
        var shown = false
        EngineNotices.sayer = EngineNotices.Sayer { message, _ -> shown.also { if (it) said += message } }
        EngineBridge.engineMaker = { throw UnsatisfiedLinkError("no libyoumo_engine_ffi.so") }
        assertThrows(EngineUnavailableException::class.java) { key() }
        // e.g. the text pack imported in the guide
        bridge.reload()
        shadowOf(Looper.getMainLooper()).idle()
        shown = true
        EngineNotices.keyboardShown()
        shadowOf(Looper.getMainLooper()).idle()
        assertEquals(emptyList<String>(), said)
    }

    @Test
    fun theEngineIsTriedAgainAtTheNextStart() {
        EngineBridge.engineMaker = { throw UnsatisfiedLinkError("no libyoumo_engine_ffi.so") }
        assertTrue(bridge.engines is EngineUnavailable)
        bridge.close()
        EngineBridge.engineMaker = maker
        assertFalse(bridge.engines is EngineUnavailable)
        assertNull(EngineBridge.loadFailed)
        assertFalse(EngineBridge.engineDown)
    }
}
