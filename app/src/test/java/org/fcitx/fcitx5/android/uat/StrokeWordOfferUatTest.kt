/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.view.View
import android.view.ViewGroup
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.session.OfferedWord
import org.fcitx.fcitx5.android.engine.session.WordOffer
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.WordOfferGate
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 笔画's offer: over its own keyboard (no letters), the word alone with no code, remembered as the user's word. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class StrokeWordOfferUatTest {

    private val h = KeyboardHarness(im = InputMethodEntry(InputMethodCatalog.STROKE, "笔画", "", "笔", "zh_CN"))
        .start(prefill = { it.setText("日王"); it.setSelection(2) })

    @After
    fun close() = h.close()

    private fun View.find(text: String): View? = when {
        this is TextView && this.text.toString() == text -> this
        this is ViewGroup -> (0 until childCount).firstNotNullOfOrNull { getChildAt(it).find(text) }
        else -> null
    }

    @Test
    @Uat("TBL-66")
    fun theOfferGoesUpOverTheStrokeKeysWithoutACode() {
        h.emit(HostEvent.WordOffer(WordOffer(3, listOf(OfferedWord("日王", "ri'wang")))))
        h.advance(WordOfferGate.PAUSE_MS)
        val keep = h.service.getString(R.string.voice_ask_remember_action)
        assertEquals(listOf(h.service.getString(R.string.word_offer_mine, "日王"), keep), h.noticeTexts())
        h.tap(h.notice()!!.contentView.find(keep)!!)
        assertTrue(h.api.calls.toString(), "rememberWord(3, 0, 日王)" in h.api.calls)
        h.emit(HostEvent.WordRemembered(OfferedWord("日王", "ri'wang")))
        val said = h.noticeTexts()
        assertTrue(said.toString(), said.any { "日王" in it && "ri" !in it })
    }

    @Test
    fun theOfferGoesWhenWithdrawnAndUnderSymbols() {
        val rows = listOf(
            "the field changed" to { h.emit(HostEvent.WordOffer(null)) },
            "symbols over the strokes" to { h.tap(h.key("符")) },
        )
        rows.forEachIndexed { i, (why, act) ->
            h.emit(HostEvent.WordOffer(WordOffer(4 + i, listOf(OfferedWord("日王", "ri'wang")))))
            h.advance(WordOfferGate.PAUSE_MS)
            assertNotNull(why, h.notice())
            act()
            h.advance(WordOfferGate.PAUSE_MS)
            assertNull(why, h.notice())
        }
    }
}
