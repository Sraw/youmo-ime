/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** A held talk with text selected. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class VoiceHoldSelectionUatTest : VoiceTapUat() {

    private fun holdSpace(): KeyboardHarness.Finger =
        h.keyNamed("space").let { h.finger(it, h.at(it)) }.also { h.advance(700) }

    @Test
    @Uat("VO-03")
    fun whatWasSelectedStaysWhenTheTalkIsDroppedAndGoesForWhatIsSaid() {
        allowMicrophone()
        h.start { it.setText("明天下午三点开会"); it.setSelection(2, 6) }
        val up = -h.keyboard.height / h.service.resources.displayMetrics.density * 0.4f
        var f = holdSpace()
        voice.heard("上午")
        h.advance(100)
        assertEquals("nothing over the selection yet", "明天下午三点开会", text())
        assertTrue("on the card", "上午" in shown())
        f.move(h.at(h.keyNamed("space"), dy = up))
        f.up(h.at(h.keyNamed("space"), dy = up))
        h.advance(300)
        assertEquals("明天下午三点开会", text())
        assertEquals(2 to 6, h.field.selectionStart to h.field.selectionEnd)
        f = holdSpace()
        voice.said += "上午九点"
        f.up(h.at(h.keyNamed("space")))
        h.advance(800)
        assertEquals("明天上午九点开会", text())
    }
}
