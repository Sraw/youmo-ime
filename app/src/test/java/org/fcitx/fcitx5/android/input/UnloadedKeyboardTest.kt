/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.EngineBridge
import org.fcitx.fcitx5.android.core.engineMissing
import org.fcitx.fcitx5.android.data.pack.PackStore
import org.fcitx.fcitx5.android.data.pack.TestShelves
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.PINYIN
import org.fcitx.fcitx5.android.engine.runtime.EngineEvent
import org.fcitx.fcitx5.android.engine.runtime.EngineUnavailableException
import org.fcitx.fcitx5.android.pack.PackKind
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The engine library not loading: no pack can be read, yet the keyboard is not the import gate but says the engine failed. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class UnloadedKeyboardTest {

    @After
    fun packsBack() {
        TestShelves.use()
    }

    @Test
    fun noGateTheEngineFailureSaidAndKeysTyped() {
        val maker = EngineBridge.engineMaker
        EngineBridge.engineMaker = { throw UnsatisfiedLinkError("no libyoumo_engine_ffi.so") }
        val bridge = EngineBridge()
        try {
            KeyboardHarness().use { h ->
                h.start()
                PackStore.useShelf(PackStore.openShelf { throw UnsatisfiedLinkError("no libyoumo_engine_ffi.so") })
                h.idle()
                assertFalse(PackStore.ready(PackKind.TEXT))
                assertTrue("no import gate", KeyboardHarness.all(h.inputView).none { it is PackGateView })
                // before any engine was tried, the word pages say the engine, not "import the text pack"
                assertEquals(R.string.engine_unavailable_here, engineMissing(h.service))
                // a key locking the engine says so, as EngineBridge does (EngineBridgeLoadTest: the host hands the key back)
                assertThrows(EngineUnavailableException::class.java) {
                    bridge.answer(PINYIN) { bridge.engines.onEvent(PINYIN, EngineEvent.CHAR, 'n'.code) }
                }
                h.idle()
                val said = h.service.getString(R.string.engine_failed_to_load)
                assertTrue(h.noticeTexts().toString(), h.noticeTexts().any { said in it })
                // the keys are there to type with, not under a gate
                h.api.calls.clear()
                h.tap(h.key("q"))
                h.idle()
                assertTrue(h.api.calls.toString(), h.sent().isNotEmpty())
            }
        } finally {
            bridge.close()
            EngineBridge.engineMaker = maker
            // a sound one made so later tests do not start with this one's loadFailed
            EngineBridge().run { engines; close() }
        }
    }
}
