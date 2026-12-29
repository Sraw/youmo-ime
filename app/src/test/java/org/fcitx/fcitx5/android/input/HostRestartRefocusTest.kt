/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import android.view.KeyCharacterMap
import android.view.KeyEvent
import android.view.inputmethod.InputBinding
import android.view.inputmethod.InputMethod
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.daemon.HostDaemon
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class HostRestartRefocusTest {

    // an engine remade after it broke opening, the developer page's restart and a language change restart the host
    // under a shown keyboard: without this its keys reached no field till another app (LC-38 on the emulator)
    @Test
    fun aRestartedHostIsToldTheAppAndItsFieldAgain() {
        KeyboardHarness().use { h ->
            h.start()
            (h.service.onCreateInputMethodInterface() as InputMethod).bindInput(InputBinding(null, null, UID, 0))
            h.idle()
            h.api.calls.clear()
            assertTrue(HostDaemon.restartFcitx())
            h.idle()
            val calls = h.api.calls.toList()
            val activate = calls.indexOfFirst { it.startsWith("activate($UID,") }
            val flags = calls.indexOfFirst { it.startsWith("setCapFlags") }
            assertTrue(calls.toString(), activate >= 0 && flags > activate && calls.indexOf("focus(true)") > flags)
        }
    }

    // an import that failed: stopped before it, started again under the same keyboard
    @Test
    fun aHostStoppedAndStartedAgainIsToldTheAppAndItsFieldAgain() {
        KeyboardHarness().use { h ->
            h.start()
            (h.service.onCreateInputMethodInterface() as InputMethod).bindInput(InputBinding(null, null, UID, 0))
            h.idle()
            h.api.calls.clear()
            assertTrue(HostDaemon.stopFcitx())
            HostDaemon.startFcitx()
            h.idle()
            val calls = h.api.calls.toList()
            val activate = calls.indexOfFirst { it.startsWith("activate($UID,") }
            val flags = calls.indexOfFirst { it.startsWith("setCapFlags") }
            assertTrue(calls.toString(), activate >= 0 && flags > activate && calls.indexOf("focus(true)") > flags)
        }
    }

    // the new host sends the bar's candidates till told: the window by the cursor stayed empty
    @Test
    fun aHostRestartedUnderHardwareKeysIsToldToSendTheWindowsCandidates() {
        KeyboardHarness().use { h ->
            h.start()
            h.service.onKeyDown(
                KeyEvent.KEYCODE_N,
                KeyEvent(0L, 0L, KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_N, 0, 0, KeyCharacterMap.VIRTUAL_KEYBOARD, 0)
            )
            h.idle()
            assertTrue(h.api.calls.toString(), "setCandidatePagingMode(1)" in h.api.calls)
            h.api.calls.clear()
            assertTrue(HostDaemon.restartFcitx())
            h.idle()
            assertTrue(h.api.calls.toString(), "setCandidatePagingMode(1)" in h.api.calls)
        }
    }

    private companion object {
        const val UID = 10_234
    }
}
