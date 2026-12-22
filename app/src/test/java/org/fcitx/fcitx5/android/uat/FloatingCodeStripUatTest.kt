/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.graphics.Color
import android.graphics.Rect
import android.graphics.drawable.GradientDrawable
import android.inputmethodservice.InputMethodService
import android.text.Spanned
import android.text.style.BackgroundColorSpan
import android.view.View
import android.view.ViewGroup
import android.widget.HorizontalScrollView
import android.widget.TextView
import androidx.core.view.ViewCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import androidx.core.view.children
import androidx.core.view.isVisible
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.floating.FloatingHandle
import org.fcitx.fcitx5.android.input.keyboard.CodeRowHeight
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
import org.fcitx.fcitx5.android.input.keyboard.OneHanded
import org.fcitx.fcitx5.android.input.preedit.CodeRowStyle
import org.fcitx.fcitx5.android.input.preedit.FloatingCodeStrip
import org.fcitx.fcitx5.android.input.preedit.SyllableStrip
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The code row floating outside the keyboard's top-left, from the first key till the code goes. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class FloatingCodeStripUatTest {

    @get:Rule
    val prefs = PrefsRule()

    private var harness: KeyboardHarness? = null
    private val h: KeyboardHarness get() = harness!!

    @After
    fun close() {
        harness?.close()
        EngineState.syllablesState.value = EngineState.SyllableState()
        // AppPrefs outlives the test: where it dragged the keyboard is not the next test's
        AppPrefs.getInstance().internal.run {
            floatingKeyboardX.setValue(floatingKeyboardX.defaultValue)
            floatingKeyboardY.setValue(floatingKeyboardY.defaultValue)
        }
    }

    private val shuangpin = InputMethodEntry(InputMethodCatalog.SHUANGPIN, "双拼", "", "双", "zh_CN")

    private fun open(
        keyboards: ImKeyboards.Chosen = ImKeyboards.Chosen(),
        im: InputMethodEntry = KeyboardHarness.PINYIN,
        theme: Theme = TestThemes.PixelLight,
        style: CodeRowStyle = CodeRowStyle.Floating,
    ): KeyboardHarness {
        harness?.close()
        // put back once at the test's end: a harness's own flipped it at each open, every flip rebuilding every keyboard
        // alive (the JVM ran out of memory)
        if (ThemeManager.prefs.codeRow.getValue() != style) prefs.set(ThemeManager.prefs.codeRow, style)
        return KeyboardHarness(theme, im, keyboards = keyboards, codeRow = style).also {
            harness = it
            it.start()
        }
    }

    private val dp get() = h.service.resources.displayMetrics.density

    private fun strip(): FloatingCodeStrip = KeyboardHarness.find<FloatingCodeStrip>(h.inputView) ?: error("no strip")

    private fun drawn() {
        h.relayout()
        h.inputView.viewTreeObserver.dispatchOnPreDraw()
        h.relayout()
        h.inputView.viewTreeObserver.dispatchOnPreDraw()
    }

    private fun typing(code: String, im: String = InputMethodCatalog.PINYIN, vararg syllables: String) {
        val panel = HostEvent.InputPanel(FormattedText(arrayOf(code), intArrayOf(0), code.length), FormattedText.Empty, FormattedText.Empty, code = true)
        h.api.inputPanelCached = panel
        h.emit(panel)
        if (syllables.isNotEmpty()) EngineState.syllablesState.value = EngineState.SyllableState(im, composing = true, syllables = syllables.toList(), id = 1)
        h.idle()
        drawn()
    }

    private fun cleared() {
        val panel = HostEvent.InputPanel(FormattedText.Empty, FormattedText.Empty, FormattedText.Empty)
        h.api.inputPanelCached = panel
        h.emit(panel)
        drawn()
    }

    private fun region(): Rect? = Rect().takeIf { h.inputView.codeStripRegion(it) }

    private fun shownStrip(): Boolean = strip().visibility == View.VISIBLE

    private fun inKeyboard(v: View): Boolean {
        var p = v.parent
        while (p != null) {
            if (p === h.keyboard) return true
            p = p.parent
        }
        return false
    }

    @Test
    @Uat("ST-48")
    fun theStripComesWithTheFirstKeyAndGoesWithTheCode() {
        open()
        drawn()
        val code = h.inputView.findViewById<View>(R.id.code_row_text)
        assertFalse("the row is not in the keyboard", inKeyboard(code))
        assertFalse(shownStrip())
        assertEquals(null, region())
        typing("ni hao")
        assertTrue(shownStrip())
        val box = h.box(strip())
        val keyboard = h.box(h.keyboard)
        assertEquals("$box over $keyboard", keyboard.top, box.bottom)
        assertEquals(keyboard.left, box.left)
        assertEquals(CodeRowHeight.FLOAT_DP.toFloat(), box.height() / dp, 1f)
        assertTrue("$box", box.width() < keyboard.width() / 2)
        assertEquals(box, region())
        cleared()
        assertFalse(shownStrip())
        assertEquals(null, region())
    }

    @Test
    @Uat("ST-48")
    fun aTapOnTheStripPutsTheCursorInTheCode() {
        open()
        typing("nihao")
        h.api.calls.clear()
        val text = h.inputView.findViewById<View>(R.id.code_row_text)
        h.touch(text, KeyboardHarness.Touch(4 * dp, text.height / 2f))
        h.idle()
        assertTrue(h.api.calls.toString(), h.api.calls.any { it.startsWith("tapCode(") && it != "tapCode(5)" })
    }

    private fun codeText() = KeyboardHarness.all(h.inputView.findViewById(R.id.code_row_text)).filterIsInstance<TextView>().first()

    private fun niHao(listed: Int, cursor: Int) {
        val panel = HostEvent.InputPanel(
            FormattedText(arrayOf("ni hao"), intArrayOf(0), cursor), FormattedText.Empty, FormattedText.Empty, code = true,
            codeSyllables = listOf(0..1, 3..5), syllableListed = listed,
        )
        h.api.inputPanelCached = panel
        h.emit(panel)
        drawn()
    }

    @Test
    @Uat("PY-420")
    fun theSyllableListedIsMarkedAndTheRowsEndIsTheWayBack() {
        open()
        niHao(-1, 6)
        val end = h.inputView.findViewById<View>(R.id.code_row_end)
        assertEquals(View.GONE, end.visibility)
        h.touch(codeText(), KeyboardHarness.Touch(4 * dp, codeText().height / 2f))
        niHao(0, 1)
        val text = codeText().text as Spanned
        val mark = text.getSpans(0, text.length, BackgroundColorSpan::class.java).single()
        // the cursor drawn within it
        assertEquals("n|i", text.substring(text.getSpanStart(mark), text.getSpanEnd(mark)))
        assertEquals(View.VISIBLE, end.visibility)
        assertTrue("${end.width}", end.width >= 48 * dp - 1)
        h.api.calls.clear()
        end.performClick()
        h.idle()
        assertTrue(h.api.calls.toString(), "moveCursor(6)" in h.api.calls)
        // the tap's own answer keeps the row grown, the next lets it go
        niHao(-1, -1)
        niHao(-1, -1)
        assertEquals(View.GONE, end.visibility)
        assertEquals(0, (codeText().text as? Spanned)?.getSpans(0, 9, BackgroundColorSpan::class.java)?.size ?: 0)
    }

    @Test
    @Uat("PY-420")
    fun besideSyllablesTheLastLettersRightHalfIsTheEnd() {
        open(ImKeyboards.Chosen(pinyin = ImKeyboard.KEYS14))
        typing("ni hao", syllables = arrayOf("ni", "mi"))
        niHao(-1, 6)
        val end = h.inputView.findViewById<View>(R.id.code_row_end)
        fun tapped(fromTheLastLettersEnd: Float): List<String> {
            h.api.calls.clear()
            val text = codeText()
            val last = text.layout.getPrimaryHorizontal(text.text.length) + text.totalPaddingLeft
            h.touch(text, KeyboardHarness.Touch(last + fromTheLastLettersEnd * dp, text.height / 2f))
            h.idle()
            return h.api.calls.filter { it.startsWith("tapCode(") || it.startsWith("moveCursor(") }
        }
        assertEquals(listOf("moveCursor(6)"), tapped(-1f))
        assertEquals("no place between the code and the syllables", View.GONE, end.visibility)
        assertEquals(listOf("tapCode(5)"), tapped(-9f))
    }

    @Test
    @Uat("PY-423")
    fun aScreenReaderReachesEachSyllable() {
        open()
        niHao(1, 4)
        val nodes = ViewCompat.getAccessibilityDelegate(codeText())!!.getAccessibilityNodeProvider(codeText())!!
        val said = (0..1).map { nodes.createAccessibilityNodeInfo(it)!! }
        val ctx = h.inputView.context
        assertEquals(
            listOf("ni" to false, "hao" to true).mapIndexed { i, (s, on) -> ctx.getString(R.string.a11y_code_syllable, s, i + 1, 2) to on },
            said.map { it.contentDescription to it.isSelected },
        )
        h.api.calls.clear()
        nodes.performAction(0, AccessibilityNodeInfoCompat.ACTION_CLICK, null)
        h.idle()
        assertTrue(h.api.calls.toString(), "tapCode(2)" in h.api.calls)
    }

    @Test
    @Uat("ST-48")
    fun dockedTheStripTakesTouchesAndTheAppTheRest() {
        open()
        typing("ni")
        val insets = InputMethodService.Insets()
        h.service.onComputeInsets(insets)
        val box = h.box(strip())
        val keyboard = h.box(h.keyboard)
        // the app is laid out to the keyboard's top: the strip comes and goes over it
        assertEquals(keyboard.top, insets.contentTopInsets)
        assertEquals(InputMethodService.Insets.TOUCHABLE_INSETS_REGION, insets.touchableInsets)
        assertTrue(insets.touchableRegion.contains(box.centerX(), box.centerY()))
        assertTrue(insets.touchableRegion.contains(keyboard.centerX(), keyboard.centerY()))
        assertFalse("over the strip, the app's", insets.touchableRegion.contains(box.centerX(), box.top - (20 * dp).toInt()))
        assertFalse("beside the strip, the app's", insets.touchableRegion.contains(box.right + (20 * dp).toInt(), box.centerY()))
        cleared()
        h.service.onComputeInsets(insets)
        assertEquals(InputMethodService.Insets.TOUCHABLE_INSETS_VISIBLE, insets.touchableInsets)
    }

    @Test
    @Uat("ST-49", "ST-118")
    fun theKeyboardIsAsHighOnEveryKeyboardAndLowerThanEmbedded() {
        fun heights(style: CodeRowStyle, keyboards: ImKeyboards.Chosen): Pair<Int, Int> {
            open(keyboards, style = style)
            drawn()
            return h.box(h.keyboard).height() to h.box(h.board).height()
        }
        val full = heights(CodeRowStyle.Floating, ImKeyboards.Chosen())
        val fourteen = heights(CodeRowStyle.Floating, ImKeyboards.Chosen(pinyin = ImKeyboard.KEYS14))
        val embedded = heights(CodeRowStyle.Embedded, ImKeyboards.Chosen())
        val embedded14 = heights(CodeRowStyle.Embedded, ImKeyboards.Chosen(pinyin = ImKeyboard.KEYS14))
        assertEquals("the same height on the 14 keys", full.first, fourteen.first)
        // the keys keep their height; the keyboard loses the embedded row's 18 dp (32 on the 14 keys)
        assertEquals(full.second, embedded.second)
        assertEquals(CodeRowHeight.THIN_DP.toFloat(), (embedded.first - full.first) / dp, 1f)
        assertEquals(CodeRowHeight.STRIP_DP.toFloat(), (embedded14.first - fourteen.first) / dp, 1f)
        assertEquals(full, heights(CodeRowStyle.InField, ImKeyboards.Chosen()))
        assertEquals(fourteen, heights(CodeRowStyle.InField, ImKeyboards.Chosen(pinyin = ImKeyboard.KEYS14)))
    }

    @Test
    @Uat("ST-118")
    fun withTheCodeInTheFieldTheStripShowsTheSyllablesAlone() {
        open(ImKeyboards.Chosen(pinyin = ImKeyboard.KEYS14), style = CodeRowStyle.InField)
        typing("ni", InputMethodCatalog.PINYIN, "ni", "mi")
        assertTrue("the syllables shown", shownStrip())
        assertEquals("ni", h.field.text.toString())
        val code = KeyboardHarness.all(h.inputView.findViewById<HorizontalScrollView>(R.id.code_row_text)).filterIsInstance<TextView>()
            .filter { h.shown(it) }.joinToString("") { it.text }
        assertEquals("none of the code on it", "", code)
        assertEquals(listOf("ni", "mi"), syllableItems().map { it.text.toString() })
    }

    private fun syllables(): SyllableStrip = h.inputView.findViewById(R.id.code_row_syllables)

    private fun syllableItems() = (syllables().getChildAt(0) as ViewGroup).children.filterIsInstance<TextView>().filter { it.isVisible }.toList()

    @Test
    @Uat("ST-49")
    fun theSyllablesAreInTheStripBesideTheCode() {
        open(ImKeyboards.Chosen(pinyin = ImKeyboard.KEYS14))
        typing("bn ui", InputMethodCatalog.PINYIN, "ni", "bu", "mi")
        val box = h.box(strip())
        assertEquals(CodeRowHeight.STRIP_DP.toFloat(), box.height() / dp, 1f)
        assertTrue(syllables().isShown)
        assertEquals(listOf("ni", "bu", "mi"), syllableItems().map { it.text.toString() })
        val s = h.box(syllables())
        assertTrue("$s in $box", s.left >= h.box(h.inputView.findViewById<View>(R.id.code_row_text)).right - 1 && s.right <= box.right)
        h.api.calls.clear()
        h.tap(syllableItems().first())
        assertTrue(h.api.calls.toString(), h.api.calls.any { it.startsWith("sendKey") })
        open(KeyboardHarness.NINE_KEYS)
        typing("64", InputMethodCatalog.PINYIN, "ni", "mi")
        assertFalse(syllables().isShown)
        assertEquals(CodeRowHeight.FLOAT_DP.toFloat(), h.box(strip()).height() / dp, 1f)
    }

    @Test
    @Uat("ST-50")
    fun oneHandedTheStripIsAtTheBoardsLeft() {
        prefs.setStyle(KeyboardStyle.ONE_HANDED, side = OneHanded.Right)
        open()
        typing("ni hao")
        val bar = h.box(h.bar)
        assertTrue("at a side: $bar", bar.left > 0)
        assertEquals(bar.left + h.bar.paddingLeft, h.box(strip()).left)
        assertEquals(h.box(h.keyboard).top, h.box(strip()).bottom)
        h.capture("FloatingCodeStripUatTest/one_handed", h.inputView)
    }

    @Test
    @Uat("ST-50")
    fun floatingTheStripIsOutsideTheKeyboardAndUnderItAtTheTop() {
        prefs.setStyle(KeyboardStyle.FLOATING)
        open()
        typing("ni hao")
        val keyboard = h.box(h.keyboard)
        assertTrue("floating: $keyboard", keyboard.width() < h.inputView.width * 0.9)
        assertEquals(keyboard.left, h.box(strip()).left)
        assertEquals(keyboard.top, h.box(strip()).bottom)
        val insets = InputMethodService.Insets()
        h.service.onComputeInsets(insets)
        val box = h.box(strip())
        assertTrue(insets.touchableRegion.contains(box.centerX(), box.centerY()))
        assertTrue(insets.touchableRegion.contains(keyboard.centerX(), keyboard.centerY()))
        h.capture("FloatingCodeStripUatTest/floating", h.inputView)
        cleared()
        h.drag(KeyboardHarness.find<FloatingHandle>(h.inputView)!!, 0f, 0f)
        h.after(1000)
        typing("ni hao")
        val top = h.box(h.keyboard)
        assertEquals(top.bottom, h.box(strip()).top)
        assertEquals(top.left, h.box(strip()).left)
        h.capture("FloatingCodeStripUatTest/floating_top", h.inputView)
    }

    @Test
    @Uat("ST-48")
    fun theStripOnEachKeyboardLightAndDark() {
        for ((theme, name) in listOf(TestThemes.PixelLight to "light", TestThemes.PixelDark to "dark")) {
            open(theme = theme)
            typing("jin tian qing")
            h.capture("FloatingCodeStripUatTest/full_$name", h.inputView)
            open(ImKeyboards.Chosen(pinyin = ImKeyboard.KEYS14), theme = theme)
            typing("bn ui", InputMethodCatalog.PINYIN, "ni", "bu", "mi", "o")
            h.capture("FloatingCodeStripUatTest/keys14_$name", h.inputView)
            open(KeyboardHarness.NINE_KEYS, theme = theme)
            typing("ni hao")
            h.capture("FloatingCodeStripUatTest/nine_$name", h.inputView)
            open(ImKeyboards.Chosen(shuangpin = ImKeyboard.KEYS18), im = shuangpin, theme = theme)
            typing("ni hk", InputMethodCatalog.SHUANGPIN, "ni", "nu")
            h.capture("FloatingCodeStripUatTest/shuangpin18_$name", h.inputView)
        }
    }
    // the Transparent themes' bar is 15% / 30% black over the keyboard: the strip the colour that looks
    @Test
    @Uat("ST-48")
    fun onTheTransparentThemesTheStripIsTheBarAsItLooks() {
        for ((theme, name) in listOf(TestThemes.TransparentLight to "light", TestThemes.TransparentDark to "dark")) {
            open(theme = theme)
            typing("jin tian qing")
            val colour = (strip().background as GradientDrawable).color!!.defaultColor
            assertEquals(FloatingCodeStrip.ALPHA, Color.alpha(colour))
            val text = h.inputView.findViewById<HorizontalScrollView>(R.id.code_row_text)
            val ink = KeyboardHarness.all(text).filterIsInstance<TextView>().first().currentTextColor
            val gap = kotlin.math.abs(Color.luminance(colour or 0xff000000.toInt()) - Color.luminance(ink))
            assertTrue("$name: strip ${Integer.toHexString(colour)} text ${Integer.toHexString(ink)}", gap > 0.4f)
            h.capture("FloatingCodeStripUatTest/transparent_$name", h.inputView)
        }
    }

    @Test
    @Uat("ST-48")
    fun aLongCodeScrollsInTheStripToTheCursor() {
        open()
        typing("zhuang bu hao kuo ni hao a ni hao a ni hao a ni hao a ni hao a ni hao")
        val box = h.box(strip())
        assertEquals("as wide as the keyboard at most", h.box(h.keyboard).width(), box.width())
        val codeRow = h.inputView.findViewById<HorizontalScrollView>(R.id.code_row_text)
        val content = codeRow.getChildAt(0)
        assertTrue("${content.width} in ${codeRow.width}", content.width > codeRow.width)
        assertTrue("scrolled ${codeRow.scrollX}", codeRow.scrollX + codeRow.width >= content.width - 32 * dp)
    }

    @Test
    @Uat("ST-48")
    fun theSwitchFlippedWithTheKeyboardUp() {
        open()
        typing("ni")
        assertTrue(shownStrip())
        prefs.set(ThemeManager.prefs.codeRow, CodeRowStyle.Embedded)
        h.idle()
        h.relayout()
        assertNull("no strip embedded", KeyboardHarness.find<FloatingCodeStrip>(h.inputView))
        assertTrue("the row in the keyboard", inKeyboard(h.inputView.findViewById(R.id.code_row_text)))
        ThemeManager.prefs.codeRow.setValue(CodeRowStyle.Floating)
        h.idle()
        typing("ni")
        assertTrue(shownStrip())
        assertFalse(inKeyboard(h.inputView.findViewById(R.id.code_row_text)))
    }

    // a notice kept as keys are typed: off the strip that comes under it
    @Test
    @Uat("ST-48")
    fun aSteadyNoticeMakesWayForTheStrip() {
        open()
        drawn()
        h.service.say("词库没装上", steady = true)
        h.advance(500)
        val before = h.noticeBox()
        typing("zhuang bu hao kuo ni hao a ni hao a ni hao")
        h.advance(500)
        val strip = region()!!
        val chip = h.noticeBox()
        assertTrue("$chip off $strip (was $before)", !Rect.intersects(chip, strip))
        assertTrue("above it: $chip", chip.bottom <= strip.top)
    }

    @Test
    @Uat("ST-50")
    @Config(qualifiers = "w851dp-h393dp-land-440dpi")
    fun inLandscapeTheStripIsOverTheKeyboard() {
        open()
        typing("jin tian qing")
        val keyboard = h.box(h.keyboard)
        assertEquals(keyboard.top, h.box(strip()).bottom)
        assertEquals(keyboard.left, h.box(strip()).left)
        h.capture("FloatingCodeStripUatTest/landscape", h.inputView)
    }
}
