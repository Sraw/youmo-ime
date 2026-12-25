/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.picker

import android.app.Activity
import android.os.Looper
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.popup.EmojiModifier
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import java.time.Duration

/** The row of what a search found: its views are kept from one letter to the next. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class EmojiSearchUiTest {

    private val picked = ArrayList<String>()
    private val activity = Robolectric.buildActivity(Activity::class.java).setup().get()
    private val ui = EmojiSearchUi(activity, TestThemes.PixelLight).apply { onPick = { picked += it } }.also(activity::setContentView)

    private fun idle(ms: Long = 0) = shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(ms))

    private fun cells(): List<TextView> = KeyboardHarness.all(ui).filterIsInstance<TextView>()
        .filter { it.hasOnClickListeners() && it.visibility == View.VISIBLE && it.text.toString() in ALL }.toList()

    private fun found(vararg emoji: String): List<TextView> {
        ui.show("x", emoji.toList())
        idle()
        return cells().also { assertEquals(emoji.toList(), it.map { c -> c.text.toString() }) }
    }

    private fun touch(v: View, action: Int) = SystemClock.uptimeMillis().let { v.dispatchTouchEvent(MotionEvent.obtain(it, it, action, 5f, 5f, 0)) }

    @Test
    fun theViewsOfTheLastLetterShowTheNext() {
        val first = found("😀", "😄", "👍")
        val fewer = found("👍")
        assertSame(first[0], fewer[0])
        found()
        val again = found("😄", "👍", "😀")
        again.zip(first).forEach { (a, b) -> assertSame(b, a) }
        again[1].performClick()
        assertEquals(listOf("👍"), picked)
    }

    // pressed as the letter under another finger changed it: neither the old one nor the new is meant
    @Test
    fun aFingerDownAsItChangesPutsInNothing() {
        for (held in listOf(0L, 300L)) {
            val cell = found("😀")[0]
            touch(cell, MotionEvent.ACTION_DOWN)
            idle(held)
            found("👍")
            touch(cell, MotionEvent.ACTION_UP)
            idle(300)
            assertEquals("held $held ms", emptyList<String>(), picked)
        }
        val cell = found("😄")[0]
        touch(cell, MotionEvent.ACTION_DOWN)
        touch(cell, MotionEvent.ACTION_UP)
        idle(300)
        assertEquals(listOf("😄"), picked)
    }

    // two threads ask, the panel only of what is left
    @Test
    fun theFontIsAskedOfAnEmojiOnce() {
        EmojiModifier.askAhead(ALL)
        val before = EmojiModifier.askedCount
        ALL.forEach { EmojiPickerPolicy().filter(it) }
        assertEquals(before, EmojiModifier.askedCount)
    }

    private companion object {
        val ALL = listOf("😀", "😄", "👍")
    }
}
