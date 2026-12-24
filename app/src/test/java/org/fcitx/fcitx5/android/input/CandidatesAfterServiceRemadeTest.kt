/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import android.view.KeyCharacterMap
import android.view.KeyEvent
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.keyboardOn
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.until as waitUntil
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The host sends the bar's candidates or the floating window's, and may outlive the service it was told by. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class CandidatesAfterServiceRemadeTest {

    @get:Rule
    val host = HostKeyboardRule("candidates-after-remade")

    private fun hardwareKey(h: KeyboardHarness) {
        val now = 1_000L
        h.service.onKeyDown(
            KeyEvent.KEYCODE_N,
            KeyEvent(now, now, KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_N, 0, 0, KeyCharacterMap.VIRTUAL_KEYBOARD, 0)
        )
        h.hostSynced()
    }

    // another input method chosen and this one again, the app's own settings open: they keep the host running
    @Test
    @Uat("HK-72")
    fun afterHardwareKeysANewServiceOnTheSameHostShowsCandidatesInTheBar() {
        val first = host.up()
        first.start()
        first.hostSynced()
        hardwareKey(first)
        assertTrue("the floating window's", host.fcitx.pagedCached.candidates.isNotEmpty())
        first.close()
        keyboardOn(host.fcitx, host.fcitx).use { h ->
            h.start()
            h.hostSynced()
            "ni".forEach { h.tap(h.key(it.toString())) }
            h.hostSynced()
            assertEquals(HostEvent.Paged.EMPTY, host.fcitx.pagedCached)
            h.pick("你")
            waitUntil("the commit in the field", { "[${h.field.text}]" }, step = { h.idle() }) { h.field.text.toString() == "你" }
        }
    }
}
