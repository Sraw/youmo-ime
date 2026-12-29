/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.view.KeyEvent
import android.view.View
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.engine.learn.control.BlockScope
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.learn.control.MenuItem
import org.fcitx.fcitx5.android.engine.learn.control.WordKind
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.junit.After
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** What closes a held candidate's menu over the keyboard, which takes no focus to hear Back itself. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class CandidateMenuBackTest {

    private val h = KeyboardHarness()

    @After
    fun close() = h.close()

    private val menu get() = h.inputView.candidateActionMenu

    private fun hold() {
        val text = KeyboardHarness.all(h.inputView).filterIsInstance<TextView>().first { h.shown(it) && it.text.toString() == "是" }
        generateSequence(text as View) { it.parent as? View }.first { it.isLongClickable }.performLongClick()
        h.idle()
        assertNotNull(menu)
    }

    @Test
    @Uat("PY-33")
    fun backClosesTheMenuAloneAndTheKeyboardHiddenTakesItAlong() {
        h.start()
        h.api.learned = { LearningResult.Menu("是", WordKind.DICTIONARY, listOf(MenuItem.BLOCK), null, BlockScope.EVERYWHERE) }
        h.api.candidates = arrayOf(CandidateWord("", "是", ""))
        h.emit(HostEvent.Candidates(1, h.api.candidates.toList()))
        hold()
        assertTrue("taken", h.service.onKeyDown(KeyEvent.KEYCODE_BACK, KeyEvent(KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_BACK)))
        assertNull(menu)
        hold()
        // the engine's emptied list not come yet
        h.service.onFinishInputView(false)
        assertNull(menu)
        assertFalse("the next is the app's", h.inputView.dismissMenu())
    }
}
