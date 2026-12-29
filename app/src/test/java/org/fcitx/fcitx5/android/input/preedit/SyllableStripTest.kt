/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.preedit

import android.app.Activity
import android.os.Looper
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.Button
import android.widget.FrameLayout
import android.widget.TextView
import androidx.core.view.children
import androidx.core.view.isVisible
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.core.KeyStates
import org.fcitx.fcitx5.android.core.KeySym
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.keyboard.KeyAction
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import java.util.concurrent.TimeUnit

/** The 14 keys' syllables never over 60% of the row; one released on a list since replaced is dropped. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class SyllableStripTest {

    private val context = RuntimeEnvironment.getApplication()

    private fun typing(vararg syllables: String, id: Int = 1, im: String = InputMethodCatalog.PINYIN) =
        EngineState.SyllableState(im, composing = true, syllables = syllables.toList(), id = id)

    private fun SyllableStrip.item(i: Int) = (getChildAt(0) as ViewGroup).getChildAt(i) as TextView

    private fun tap(view: View) {
        for (action in listOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_UP)) {
            MotionEvent.obtain(0L, 0L, action, 1f, 1f, 0).also {
                view.dispatchTouchEvent(it)
                it.recycle()
            }
        }
    }

    @Test
    fun theRowIsTheCodeAndTheSyllablesEachWithItsId() {
        val row = CodeRowUi(context, TestThemes.PixelDark) {}
        assertTrue(row.root.findViewById<View>(R.id.code_row_text) != null)
        assertTrue(row.root.findViewById<View>(R.id.code_row_syllables) === row.syllables)
        val shown = (row.root as ViewGroup).children.filter { it.id != R.id.code_row_end || it.isVisible }.map { it.id }.toList()
        assertEquals(listOf(R.id.code_row_text, R.id.code_row_syllables), shown)
    }

    @Test
    fun goneWithNothingToTakeOrForAnotherInputMethod() {
        val strip = SyllableStrip(context, TestThemes.PixelDark)
        assertEquals(View.GONE, strip.visibility)
        strip.show(typing("ni", "mi"))
        assertEquals(View.VISIBLE, strip.visibility)
        assertEquals("ni", strip.item(0).text.toString())
        strip.show(EngineState.SyllableState(InputMethodCatalog.PINYIN))
        assertEquals(View.GONE, strip.visibility)
        strip.show(typing())
        assertEquals(View.GONE, strip.visibility)
        strip.show(typing("ni", im = InputMethodCatalog.ENGLISH))
        assertEquals(View.GONE, strip.visibility)
        // a table's letters of a key of several
        strip.show(typing("b", "n", im = InputMethodCatalog.WUBI))
        assertEquals(View.VISIBLE, strip.visibility)
    }

    @Test
    fun theSyllablesTakeAtMostSixTenthsOfTheRow() {
        val row = CodeRowUi(context, TestThemes.PixelDark) {}
        row.syllables.show(typing(*Array(30) { "zhuang" }))
        val width = 1000
        row.root.measure(View.MeasureSpec.makeMeasureSpec(width, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(100, View.MeasureSpec.EXACTLY))
        assertEquals((width * SyllableStrip.MAX_SHARE).toInt(), row.syllables.measuredWidth)
        assertEquals(width - row.syllables.measuredWidth, row.root.findViewById<View>(R.id.code_row_text).measuredWidth)
        row.syllables.show(EngineState.SyllableState())
        row.root.measure(View.MeasureSpec.makeMeasureSpec(width, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(100, View.MeasureSpec.EXACTLY))
        assertEquals(width, row.root.findViewById<View>(R.id.code_row_text).measuredWidth)
    }

    @Test
    fun aTapGivesFeedbackThenSendsTheSyllablesKey() {
        val strip = SyllableStrip(context, TestThemes.PixelDark)
        val sent = ArrayList<KeyAction>()
        strip.show(typing("ni", "mi", "o", id = 3))
        val order = ArrayList<String>()
        strip.feedback = { order += "feedback" }
        strip.onPick = { sent += it; order += "pick" }
        strip.item(1).performClick()
        assertEquals(listOf("feedback", "pick"), order)
        // fcitx's key for a Unicode character: UNICODE (0x01000000) plus its code point
        assertEquals(listOf(KeyAction.SymAction(KeySym(UNICODE + Keyboard.syllableKey(1, 3).code), KeyStates.Virtual)), sent)
        assertEquals(SyllableStrip.pick(typing(id = 3), 1), sent.single())
    }

    @Test
    fun aClickReleasedOnAListSinceReplacedIsDropped() {
        val strip = SyllableStrip(context, TestThemes.PixelDark)
        val sent = ArrayList<KeyAction>()
        strip.onPick = { sent += it }
        // in a window, where View posts the click of a released item to the looper, as on a phone
        Robolectric.buildActivity(Activity::class.java).setup().get().setContentView(FrameLayout(context).apply { addView(strip) })
        val looper = shadowOf(Looper.getMainLooper())
        looper.idleFor(1, TimeUnit.SECONDS)
        strip.show(typing("ni", "mi", id = 1))
        tap(strip.item(0))
        val next = typing("ni", "mi", id = 2)
        strip.show(next)
        looper.idle()
        assertEquals(emptyList<KeyAction>(), sent)
        tap(strip.item(0))
        looper.idle()
        assertEquals(listOf(SyllableStrip.pick(next, 0)), sent)
    }

    @Test
    fun talkBackReadsASyllableAsAPinyinButton() {
        val strip = SyllableStrip(context, TestThemes.PixelDark)
        strip.show(typing("ni"))
        assertEquals(context.getString(R.string.a11y_syllable, "ni"), strip.item(0).contentDescription)
        val info = AccessibilityNodeInfo.obtain()
        strip.item(0).onInitializeAccessibilityNodeInfo(info)
        assertEquals(Button::class.java.name, info.className)
    }

    // 双拼's keys shown (ua for sha): TalkBack reads the pinyin they stand for
    @Test
    fun talkBackReadsShuangpinKeysShownAsTheirPinyin() {
        val strip = SyllableStrip(context, TestThemes.PixelDark)
        strip.show(EngineState.SyllableState(InputMethodCatalog.SHUANGPIN, composing = true, syllables = listOf("ua", "u"), id = 1, said = listOf("sha", "sh")))
        assertEquals(listOf("ua", "u"), (0..1).map { strip.item(it).text.toString() })
        assertEquals(listOf("sha", "sh").map { context.getString(R.string.a11y_syllable, it) }, (0..1).map { strip.item(it).contentDescription })
        // the same keys under another scheme (hk: 自然码's hao, 小鹤's huai) read anew
        strip.show(EngineState.SyllableState(InputMethodCatalog.SHUANGPIN, composing = true, syllables = listOf("hk"), id = 2, said = listOf("hao")))
        strip.show(EngineState.SyllableState(InputMethodCatalog.SHUANGPIN, composing = true, syllables = listOf("hk"), id = 2, said = listOf("huai")))
        assertEquals(context.getString(R.string.a11y_syllable, "huai"), strip.item(0).contentDescription)
    }

    @Test
    fun aSyllableIsATouchWide() {
        val strip = SyllableStrip(context, TestThemes.PixelDark)
        strip.show(typing("e"))
        assertEquals((40 * context.resources.displayMetrics.density).toInt(), strip.item(0).minWidth)
    }

    @Test
    fun aPressHeldWhileTheListIsReplacedTakesNothingOnRelease() {
        val strip = SyllableStrip(context, TestThemes.PixelDark)
        val sent = ArrayList<KeyAction>()
        strip.onPick = { sent += it }
        Robolectric.buildActivity(Activity::class.java).setup().get()
            .setContentView(FrameLayout(context).apply { addView(strip, FrameLayout.LayoutParams(400, 100)) })
        val looper = shadowOf(Looper.getMainLooper())
        strip.show(typing("ni", "mi", id = 1))
        looper.idleFor(1, TimeUnit.SECONDS)
        fun send(action: Int) = MotionEvent.obtain(0L, 0L, action, 5f, 5f, 0).also {
            strip.dispatchTouchEvent(it)
            it.recycle()
        }
        send(MotionEvent.ACTION_DOWN)
        strip.show(typing("ni", "mi", id = 2))
        send(MotionEvent.ACTION_UP)
        looper.idle()
        assertEquals(emptyList<KeyAction>(), sent)
    }

    @Test
    fun aTapOnTheCodeStillMovesTheCursorBesideTheSyllables() {
        val row = CodeRowUi(context, TestThemes.PixelDark) {}
        val taps = ArrayList<Int>()
        row.onTapSyllable = { taps += it }
        Robolectric.buildActivity(Activity::class.java).setup().get()
            .setContentView(FrameLayout(context).apply { addView(row.root, FrameLayout.LayoutParams(1000, 100)) })
        val looper = shadowOf(Looper.getMainLooper())
        row.update(HostEvent.InputPanel(FormattedText(arrayOf("ni hao"), intArrayOf(0), 6), FormattedText.Empty, FormattedText.Empty))
        row.syllables.show(typing("ni", "mi"))
        looper.idleFor(1, TimeUnit.SECONDS)
        assertEquals(View.VISIBLE, row.syllables.visibility)
        fun tapAt(x: Float) {
            for (action in listOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_UP)) {
                MotionEvent.obtain(0L, 0L, action, x, 5f, 0).also {
                    row.root.dispatchTouchEvent(it)
                    it.recycle()
                }
            }
        }
        tapAt(1f)
        assertEquals(listOf(0), taps)
        tapAt(row.syllables.left + 5f)
        assertEquals(listOf(0), taps)
    }

    @Test
    fun shuangpinsSyllablesShowUnlessTheKeyboardOffersThemItself() {
        val strip = SyllableStrip(context, TestThemes.PixelDark)
        strip.show(typing("ni", "mi", im = InputMethodCatalog.SHUANGPIN))
        assertEquals(View.VISIBLE, strip.visibility)
        assertEquals("mi", strip.item(1).text.toString())
        strip.owned = true
        assertEquals(View.GONE, strip.visibility)
        strip.show(typing("ni", im = InputMethodCatalog.SHUANGPIN))
        assertEquals(View.GONE, strip.visibility)
        strip.owned = false
        assertEquals(View.VISIBLE, strip.visibility)
        strip.show(typing("ni", im = InputMethodCatalog.ENGLISH))
        assertEquals(View.GONE, strip.visibility)
    }
}
