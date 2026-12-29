/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.content.Context
import android.content.res.Configuration
import android.graphics.Color
import android.graphics.Insets
import android.graphics.Rect
import android.os.Build
import android.text.InputType
import android.view.DisplayCutout
import android.view.View
import android.view.WindowManager
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.data.RecentlyUsed
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.PinyinKeyboard
import org.fcitx.fcitx5.android.data.prefs.ShuangpinKeyboard
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.ShownKey
import org.fcitx.fcitx5.android.input.keyboard.GroupedKeyboard
import org.fcitx.fcitx5.android.input.keyboard.KeyboardArea
import org.fcitx.fcitx5.android.input.keyboard.KeyboardHeightCap
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyles
import org.fcitx.fcitx5.android.input.keyboard.OneHanded
import org.fcitx.fcitx5.android.input.keyboard.SplitDock
import org.fcitx.fcitx5.android.input.keyboard.TextKeyboard
import org.fcitx.fcitx5.android.input.preedit.CodeRowStyle
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.utils.windowManager
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import kotlin.math.abs
import java.io.File
import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.utils.appContext
import org.fcitx.fcitx5.android.core.TinyEngine
import org.fcitx.fcitx5.android.core.keyboardOn
import org.fcitx.fcitx5.android.core.startedHost
import org.fcitx.fcitx5.android.host.EngineOptions
import org.fcitx.fcitx5.android.until as waitUntil

/** At redroid's screen turned: 851 × 393 dp. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w851dp-h393dp-land-440dpi")
class LandscapeUatTest {

    private var harness: KeyboardHarness? = null
    private var settings: SettingsHarness? = null

    private val h: KeyboardHarness get() = harness ?: KeyboardHarness().also { harness = it }

    @get:Rule
    val prefs = PrefsRule()

    @After
    fun close() {
        harness?.close()
        settings?.close()
        FcitxApplication.getInstance().directBootAwareContext
            .getSharedPreferences(RecentlyUsed.PREFERENCE_NAME, Context.MODE_PRIVATE).edit().clear().commit()
    }

    private fun x(v: View) = IntArray(2).also { v.getLocationInWindow(it) }[0]

    private fun x(k: ShownKey) = k.bounds.left

    private fun keys(label: String) = h.keysLabelled(label)

    private fun split() = keys("g").size == 2

    // the device's run turns a phone with a cutout both ways (keyboard_view reaches the display's edge on the cutout's side)
    @Test
    @Uat("LS-58")
    fun theKeyboardsWindowGoesUnderACutout() {
        val expected = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
        } else {
            WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
        }
        assertEquals(expected, h.service.window.window!!.attributes.layoutInDisplayCutoutMode)
    }

    // below API 35 the system paints this colour over a window's top inset; 35 and up (targetSdk 36) paint none
    @Test
    @Uat("LS-80")
    @Suppress("DEPRECATION")
    fun theKeyboardsWindowPaintsNoStripUnderTheCutout() {
        val window = h.service.window.window!!
        h.start()
        fun paintsNone(way: String) {
            assertEquals(way, Color.TRANSPARENT, window.statusBarColor)
            assertFalse(way, window.isStatusBarContrastEnforced)
        }
        paintsNone("docked")
        // NavigationBarManager gives the window's bars back to the system
        KeyboardStyles.floatingOn(KeyboardArea.screen(h.service))
        h.idle()
        assertTrue(KeyboardStyles.floating(h.service))
        paintsNone("floating")
        h.turn()
        paintsNone("started again")
    }

    @Test
    @Uat("LS-80")
    fun uprightTheKeyboardsWindowStaysBelowACutout() {
        val window = h.service.window.window!!
        val turned = window.attributes.layoutInDisplayCutoutMode
        fun turn(qualifiers: String, cutout: DisplayCutout? = null): Int {
            RuntimeEnvironment.setQualifiers(qualifiers)
            @Suppress("DEPRECATION")
            shadowOf(h.service.windowManager.defaultDisplay).setDisplayCutout(cutout)
            h.service.onConfigurationChanged(Configuration(h.service.resources.configuration))
            h.idle()
            return window.attributes.layoutInDisplayCutoutMode
        }
        assertEquals(WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_DEFAULT, turn("w393dp-h851dp-port"))
        assertEquals(turned, turn("w851dp-h393dp-land"))
        // a display landscape at rest, held upright: its cutout is beside the keys
        val left = DisplayCutout(Insets.of(100, 0, 0, 0), Rect(0, 400, 100, 500), null, null, null)
        assertEquals(turned, turn("w393dp-h851dp-port", left))
    }

    private fun union(views: Sequence<View>): Rect? = views.map(h::box).filter { !it.isEmpty }
        .reduceOrNull { a, b -> Rect(a).apply { union(b) } }

    private val arrows get() = listOf(R.string.split_dock_move_left, R.string.split_dock_move_right).map(h.service::getString)

    private fun arrow(): View? = KeyboardHarness.all(h.inputView)
        .firstOrNull { h.shown(it) && it.contentDescription?.toString() in arrows }

    private fun barButtons() = listOf(R.string.expand_toolbar, R.string.hide_keyboard, R.string.a11y_key_emoji).map(h.service::getString)

    private fun bar(): Rect = h.box(h.bar)

    private fun board(): Rect = h.box(h.board)

    private val width get() = h.keyboard.width

    private fun onRight(b: Rect) = b.left > width * 0.35 && b.right > width * 0.9 && b.width() < width * 0.5
    private fun onLeft(b: Rect) = b.left < width * 0.1 && b.right < width * 0.65 && b.width() < width * 0.5
    private fun full(b: Rect) = b.left < width * 0.1 && b.right > width * 0.9

    private fun sent() = h.api.calls.filter { it.startsWith("sendKey") && "up=false" in it }

    @Test
    @Uat("LS-01")
    fun landscapeSplitsTheLetters() {
        h.start()
        val width = h.keyboard.width
        fun row(letters: String) = letters.map { c -> keys(c.toString()).map(::x).sorted() }
        assertEquals(2, row("g").single().size)
        assertEquals(2, row("v").single().size)
        val top = row("qwertyuiop").map { it.single() }
        val keyWidth = h.key("q").width
        val left = top.take(5)
        val right = top.drop(5)
        assertTrue("$top", left.last() + keyWidth < width / 2 && right.first() > width / 2)
        assertTrue("$top", right.first() - left.last() > 2 * keyWidth)
        assertEquals(keyWidth, h.key("p").width)
        val space = h.keyNamed("space")
        assertTrue(x(space) < width / 2 && x(space) + space.width > width / 2)
        h.capture("LandscapeUatTest/split")
    }

    @Test
    @Uat("LS-04")
    fun bothGsAndVsTypeTheSame() {
        harness = KeyboardHarness(im = KeyboardHarness.ENGLISH)
        h.start()
        val (gl, gr) = keys("g").sortedBy(::x)
        val (vl, vr) = keys("v").sortedBy(::x)
        for (k in listOf(gl, gr, vl, vr)) h.tap(k)
        val typed = sent()
        assertEquals(typed.toString(), 4, typed.size)
        assertEquals(typed[0], typed[1])
        assertEquals(typed[2], typed[3])
        assertTrue(typed.toString(), typed[0] != typed[2])
    }

    @Test
    @Uat("LS-05")
    fun swipeAndLongPressOnTheHalves() {
        h.start()
        h.swipe(h.key("o"), 0f, -h.key("o").height * 1.3f)
        h.longPress(h.key("q"), "Q")
        val typed = sent()
        assertEquals(typed.toString(), 2, typed.size)
        assertTrue(typed.toString(), "key=9," in typed[0])
        assertTrue(typed.toString(), "key=Q," in typed[1])
    }

    @Test
    @Uat("LS-09")
    fun splitOffTakesAtOnce() {
        h.start()
        assertTrue(split())
        prefs.setStyle(KeyboardStyle.NORMAL)
        h.start()
        assertFalse(h.texts().toString(), split())
        assertEquals(1, keys("g").size)
    }

    @Test
    @Uat("LS-10")
    fun thePreviewSplitsToo() {
        // the preview as shipped, the tests' baseline embedded (OneDefaultPreferencesShadow)
        prefs.set(ThemeManager.prefs.codeRow, CodeRowStyle.Floating)
        val st = SettingsHarness().also { settings = it }
        st.open(SettingsRoute.Theme)
        fun gs() = KeyboardHarness.keysOf(st.activity.window.decorView) { it.isShown }.count { it.label == "g" }
        assertEquals(2, gs())
        st.capture("LandscapeUatTest/preview_split")
        prefs.setStyle(KeyboardStyle.NORMAL)
        st.idle()
        assertEquals(1, gs())
    }

    @Test
    @Uat("LS-13")
    fun addressFieldSplitBottomRow() {
        h.start(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI)
        val keys = h.texts()
        assertTrue(keys.toString(), "/" in keys && "." in keys && ".com" in keys)
        val space = h.keyNamed("space")
        assertTrue(x(space) < width / 2 && x(space) + space.width > width / 2)
        h.tap(h.key(".com"))
        assertEquals(".com", h.field.text.toString())
    }

    @Test
    @Uat("LS-14")
    fun numbersAtTheRightWithTheirBar() {
        h.start()
        h.tap(h.key("123"))
        val b = board()
        assertTrue("$b of $width", onRight(b))
        val bar = bar()
        assertTrue("bar $bar, board $b", abs(bar.left - b.left) < 60 && bar.right >= width - 2)
        val a = arrow()!!
        assertEquals(h.service.getString(R.string.split_dock_move_left), a.contentDescription)
        assertTrue(h.box(a).right <= b.left)
        h.captureBoard("LandscapeUatTest/numbers_right")
    }

    @Test
    @Uat("LS-15")
    fun theArrowMovesItAcrossAndItStays() {
        prefs.set(ThemeManager.prefs.splitDock, SplitDock.Right)
        h.start()
        h.tap(h.key("123"))
        h.tap(arrow()!!)
        val b = board()
        assertTrue("$b", onLeft(b))
        assertTrue("${bar()}", bar().left <= 2)
        val a = arrow()!!
        assertEquals(h.service.getString(R.string.split_dock_move_right), a.contentDescription)
        assertTrue(h.box(a).left >= b.right)
        h.tap(h.key(h.service.getString(R.string.picker_back)))
        h.close()
        harness = null
        h.start()
        h.tap(h.key("123"))
        assertTrue("${board()}", onLeft(board()))
        assertEquals(SplitDock.Left, ThemeManager.prefs.splitDock.getValue())
    }

    @Test
    @Uat("LS-16")
    fun lettersAgainFullAndSplit() {
        h.start()
        h.tap(h.key("123"))
        h.tap(h.key(h.service.getString(R.string.picker_back)))
        assertTrue(split())
        assertTrue("${bar()}", full(bar()))
        assertNull(arrow())
    }

    @Test
    @Uat("LS-17")
    fun symbolsAtTheSide() {
        h.start()
        h.tap(h.key("符"))
        val b = board()
        assertTrue("$b", onRight(b))
        h.capture("LandscapeUatTest/symbols_right")
        val sym = KeyboardHarness.cells(h.inputView)
            .first { h.shown(it) && KeyboardHarness.cellText(it).let { t -> t.length == 1 && !t[0].isLetterOrDigit() } }
        val ch = KeyboardHarness.cellText(sym)
        h.tap(sym)
        assertEquals(ch, h.field.text.toString())
        assertTrue(split())
    }

    @Test
    @Uat("LS-18")
    fun emojiAtTheSide() {
        h.start()
        h.tap(h.described(h.service.getString(R.string.a11y_key_emoji)))
        val b = board()
        assertTrue("$b", onRight(b))
        val emoji = KeyboardHarness.cells(h.inputView)
            .first { h.shown(it) && KeyboardHarness.cellText(it).let { t -> t.isNotEmpty() && t[0].code > 0x2000 } && h.box(it).left >= b.left }
        val e = KeyboardHarness.cellText(emoji)
        h.tap(emoji)
        assertEquals(e, h.field.text.toString())
    }

    @Test
    @Uat("LS-19")
    fun clipboardAtTheSide() {
        h.start()
        h.copied("横屏的剪贴板条目")
        h.tap(h.described(h.service.getString(R.string.expand_toolbar)))
        h.after(1000)
        h.relayout()
        h.tap(h.described(h.service.getString(R.string.clipboard)))
        h.waitFor("横屏的剪贴板条目 listed") {
            h.relayout()
            KeyboardHarness.all(h.inputView).any { h.shown(it) && it is TextView && it.text == "横屏的剪贴板条目" }
        }
        assertTrue("${board()}", onRight(board()))
        val entry = KeyboardHarness.all(h.inputView).first { h.shown(it) && it is TextView && it.text == "横屏的剪贴板条目" }
        h.tap(generateSequence(entry) { it.parent as? View }.first { it.hasOnClickListeners() })
        assertEquals("横屏的剪贴板条目", h.field.text.toString())
        assertTrue(split())
    }

    @Test
    @Uat("LS-54")
    fun clipboardsTabsAtTheSideAndAFavouritePastes() {
        h.start()
        h.copied("横屏收藏")
        h.tap(h.described(h.service.getString(R.string.expand_toolbar)))
        h.after(1000)
        h.relayout()
        h.tap(h.described(h.service.getString(R.string.clipboard)))
        h.waitFor("横屏收藏 listed") { h.relayout(); h.entry("横屏收藏") != null }
        h.entry("横屏收藏")!!.performLongClick()
        h.idle()
        h.menuPick(h.service.getString(R.string.clipboard_favorite))
        assertTrue("${board()}", onRight(board()))
        assertTrue(h.shown(h.described(h.service.getString(R.string.delete_all_recent_description))))
        h.tap(h.entry(h.service.getString(R.string.clipboard_favorites))!!)
        h.waitFor("横屏收藏 in 收藏") { h.relayout(); h.entry("横屏收藏") != null }
        h.capture("LandscapeUatTest/clipboard_favorites")
        h.tap(h.entry("横屏收藏")!!)
        assertEquals("横屏收藏", h.field.text.toString())
    }

    @Test
    @Uat("LS-20")
    fun nineKeysAtTheSide() {
        harness = KeyboardHarness(im = KeyboardHarness.PINYIN, keyboards = KeyboardHarness.NINE_KEYS)
        h.start()
        val b = board()
        assertTrue("$b", onRight(b))
        for (k in listOf("MNO", "GHI", "GHI", "ABC", "MNO")) h.tap(h.key(k))
        assertEquals(sent().toString(), 5, sent().size)
        h.api.candidates = arrayOf(CandidateWord("", "你好", ""))
        h.emit(HostEvent.Candidates(1, h.api.candidates.toList()))
        val word = KeyboardHarness.all(h.inputView).firstOrNull { h.shown(it) && it is TextView && it.text.toString() == "你好" }
            ?: error(h.texts(h.inputView).toString())
        assertTrue("${h.box(word)}", h.box(word).left >= b.left - 60)
        h.captureBoard("LandscapeUatTest/t9_right")
    }

    @Test
    @Uat("LS-22")
    fun fullWidthTakesTheWholeWidth() {
        prefs.set(ThemeManager.prefs.splitDock, SplitDock.Full)
        h.start()
        h.tap(h.key("123"))
        assertTrue("${board()}", full(board()))
        assertNull(arrow())
    }

    @Test
    @Uat("LS-23")
    fun dockGreyedWhenSplitIsOff() {
        prefs.setStyle(KeyboardStyle.NORMAL)
        val st = SettingsHarness().also { settings = it }
        st.open(SettingsRoute.Theme)
        st.tab(1)
        assertFalse(st.pref(R.string.split_dock).isEnabled)
    }

    @Test
    @Uat("LS-24")
    @Config(qualifiers = "w393dp-h851dp-port-440dpi")
    fun portraitPanelsFull() {
        h.start()
        h.tap(h.key("123"))
        assertTrue("${board()}", full(board()))
        assertNull(arrow())
        h.tap(h.key(h.service.getString(R.string.picker_back)))
        h.tap(h.key("符"))
        assertTrue("${board()}", full(board()))
        assertNull(arrow())
    }

    @Test
    @Uat("LS-24a")
    @Config(qualifiers = "w393dp-h851dp-port-440dpi")
    fun portraitAlwaysSplitPanelsFull() {
        prefs.setStyle(KeyboardStyle.SPLIT)
        prefs.set(ThemeManager.prefs.splitDock, SplitDock.Right)
        h.start()
        assertTrue(h.texts().toString(), split())
        h.tap(h.key("123"))
        assertTrue("${board()}", full(board()))
        assertNull(arrow())
        h.tap(h.key(h.service.getString(R.string.picker_back)))
        h.tap(h.key("符"))
        assertTrue("${board()}", full(board()))
        assertNull(arrow())
    }

    @Test
    @Uat("LS-25")
    fun numberFieldDocked() {
        h.start(InputType.TYPE_CLASS_NUMBER)
        val b = board()
        assertTrue("$b", onRight(b))
        assertTrue("${bar()} $b", abs(bar().left - b.left) < 60)
    }

    @Test
    @Uat("LS-27", "LS-48")
    fun tallestLeavesTheApp120dp() {
        // the app keeps 120 dp of the input method's window over the bar
        prefs.set(AppPrefs.getInstance().keyboard.keyboardHeightPercentLandscape, 60)
        h.start()
        val density = h.service.resources.displayMetrics.density
        val top = KeyboardHarness.all(h.inputView).filter { h.shown(it) && it.contentDescription?.toString() in barButtons() }
            .minOf { h.box(it).top }
        val app = top - h.box(h.inputView).top
        assertTrue("app $app px", app >= Shipped.MIN_APP_DP * density - 2)
        assertTrue("keys ${h.box(h.keyboard).height()}", h.box(h.keyboard).height() >= 4 * KeyboardHeightCap.MIN_ROW_DP * density - 2)
        h.capture("LandscapeUatTest/tallest")
    }

    @Test
    @Uat("LS-28")
    fun candidatesAcrossTheWidth() {
        h.start()
        val words = arrayOf("你好", "拟好", "你", "呢", "泥", "尼", "妮", "倪", "逆", "腻")
        h.api.candidates = Array(words.size) { CandidateWord("", words[it], "") }
        // more wait behind ⌄: only then do the shown words share the bar's width; a list that fits whole stays packed
        h.emit(HostEvent.Candidates(words.size + 50, h.api.candidates.toList()))
        val shown = KeyboardHarness.all(h.inputView).filter { h.shown(it) && it is TextView && it.text.toString() in words }.toList()
        assertEquals("你好", (shown.minBy(::x) as TextView).text.toString())
        val across = union(shown.asSequence())!!
        assertTrue("$across of $width", across.left < 400 && across.right > width * 0.6)
    }

    @Test
    @Uat("LS-03")
    fun bothHalvesType() {
        harness = KeyboardHarness(im = KeyboardHarness.ENGLISH)
        h.start()
        val middle = width / 2
        for (c in "women") {
            val k = keys(c.toString()).single()
            assertEquals("$c", c in "we", x(k) < middle)
            h.tap(k)
        }
        h.tap(h.keyNamed("space"))
        val typed = sent().map { Regex("key=([^,]*)").find(it)?.groupValues?.get(1) ?: it }
        assertEquals(listOf("w", "o", "m", "e", "n"), typed.take(5))
        assertEquals(typed.toString(), 6, typed.size)
    }

    private val shuangpin = InputMethodEntry(InputMethodCatalog.SHUANGPIN, "双拼", "", "双", "zh_CN")

    private fun grouped(): Rect = h.box(KeyboardHarness.find<GroupedKeyboard>(h.inputView) ?: error("no grouped keyboard"))

    private fun typing(im: String) {
        val typed = FormattedText(arrayOf("bn ui"), intArrayOf(0), 5)
        h.api.inputPanelCached = HostEvent.InputPanel(typed, FormattedText.Empty, FormattedText.Empty)
        h.emit(h.api.inputPanelCached)
        EngineState.syllablesState.value = EngineState.SyllableState(im, composing = true, syllables = listOf("ni", "bu", "mi"), id = 1)
        h.idle()
        h.relayout()
    }

    private fun rowFollows(keys: Rect) {
        val row = h.box(h.inputView.findViewById<View>(R.id.code_row_text))
        val strip = h.inputView.findViewById<View>(R.id.code_row_syllables)
        assertTrue(h.shown(strip))
        val s = h.box(strip)
        assertTrue("row $row, strip $s over $keys", row.left >= keys.left - 5 && s.left >= keys.left - 5 && s.right <= keys.right + 5 && row.right <= keys.right + 5)
        assertTrue("strip $s over $keys", s.bottom <= keys.top + 5)
    }

    @Test
    @Uat("LS-30")
    fun theFourteenKeysAtTheSideWithTheirCodeRow() {
        prefs.set(AppPrefs.getInstance().keyboard.pinyinKeyboard, PinyinKeyboard.Keys14)
        h.start()
        val keys = grouped()
        assertTrue("$keys of $width", keys.width() < width * 0.5 && (onRight(keys) || onLeft(keys)))
        typing(InputMethodCatalog.PINYIN)
        rowFollows(keys)
        h.captureBoard("LandscapeUatTest/keys14_side")
        EngineState.syllablesState.value = EngineState.SyllableState()
    }

    @Test
    @Uat("LS-30")
    @Config(qualifiers = "w393dp-h851dp-port-440dpi")
    fun theFourteenKeysOneHandedFloatingAndAsTheThemesPreviewHasThem() {
        prefs.set(AppPrefs.getInstance().keyboard.pinyinKeyboard, PinyinKeyboard.Keys14)
        h.start()
        h.relayout()
        val docked = grouped().height()
        val dp = h.service.resources.displayMetrics.density
        h.close()
        harness = null
        assertRows(
            "one-handed: narrower than the screen, the code row over it" to {
                prefs.setStyle(KeyboardStyle.ONE_HANDED, side = OneHanded.Right)
                try {
                    h.start()
                    typing(InputMethodCatalog.PINYIN)
                    assertTrue("${grouped()}", grouped().width() < h.service.resources.displayMetrics.widthPixels * 0.95)
                    rowFollows(grouped())
                } finally {
                    harness?.close()
                    harness = null
                    prefs.setStyleDefault()
                }
            },
            "floating: narrower than the screen, the code row over it" to {
                prefs.setStyle(KeyboardStyle.FLOATING)
                try {
                    h.start()
                    typing(InputMethodCatalog.PINYIN)
                    assertTrue("${grouped()}", grouped().width() < h.service.resources.displayMetrics.widthPixels * 0.95)
                    rowFollows(grouped())
                } finally {
                    harness?.close()
                    harness = null
                    EngineState.syllablesState.value = EngineState.SyllableState()
                    TestStyles.clear()
                }
            },
            "the 外观 page's preview: the full keyboard, its keys as tall as the real ones at the 18 dp row" to {
                val st = SettingsHarness().also { settings = it }
                st.open(SettingsRoute.Theme)
                val preview = KeyboardHarness.find<TextKeyboard>(st.activity.window.decorView) ?: error("no preview")
                assertTrue("preview ${preview.height}, docked $docked", abs(preview.height - docked) <= 3 * dp)
            },
        )
    }

    @Test
    @Uat("LS-31")
    fun theEighteenKeysAtTheSideAsTheFourteen() {
        prefs.set(AppPrefs.getInstance().keyboard.shuangpinKeyboard, ShuangpinKeyboard.Keys18)
        harness = KeyboardHarness(im = shuangpin)
        h.start()
        val keys = grouped()
        assertTrue("$keys of $width", keys.width() < width * 0.5 && (onRight(keys) || onLeft(keys)))
        val labels = h.texts()
        for (l in "Q WE RT Y U IO P A SD FG H JK L Z XC V BN M".split(" ")) assertTrue("$l in $labels", l in labels)
        typing(InputMethodCatalog.SHUANGPIN)
        rowFollows(keys)
        assertTrue(h.texts(h.inputView).toString(), "ni" in h.texts(h.inputView.findViewById(R.id.code_row_syllables)))
        h.captureBoard("LandscapeUatTest/keys18_side")
        EngineState.syllablesState.value = EngineState.SyllableState()
    }

    @Test
    @Uat("LS-29")
    fun splitShuangpinHasNoSemicolonKey() {
        val scheme = EngineState.shuangpinScheme
        EngineState.shuangpinScheme = ShuangpinScheme.MICROSOFT
        prefs.later { EngineState.shuangpinScheme = scheme }
        harness = KeyboardHarness(im = InputMethodEntry(InputMethodCatalog.SHUANGPIN, "双拼", "", "双", "zh_CN"))
        h.start()
        assertTrue(split())
        assertFalse(h.keys().any { it.id == "semicolon" })
        assertTrue(abs(h.box(h.key("l")).right - h.box(h.key("p")).right) <= 12)
        val popup = h.longPress(h.key("l"), null)
        assertTrue(popup.toString(), ";" in popup || "；" in popup)
    }

    /** L's `;` over the real host: ing after an initial, the mark with nothing typed. */
    @Test
    @Uat("LS-29")
    fun splitShuangpinSpellsIngByLsLongPress() {
        val home = File(appContext.filesDir, "kotlin-host").apply { deleteRecursively() }
        File(home, "config/${EngineOptions.PATH}").apply { parentFile!!.mkdirs() }.writeText("ShuangpinProfile=MS\n")
        AppPrefs.getInstance().internal.schemeSettled.setValue(true)
        val scheme = EngineState.shuangpinScheme
        val host = startedHost(TinyEngine(home), firstRun = false)
        try {
            runBlocking {
                host.setEnabledIme(arrayOf(InputMethodCatalog.SHUANGPIN))
                host.activateIme(InputMethodCatalog.SHUANGPIN)
            }
            harness = keyboardOn(host)
            h.start()
            fun until(what: String, done: () -> Boolean) = waitUntil(what, { h.texts(h.inputView) }, step = {
                h.idle()
                h.relayout()
            }, done = done)
            fun shown(text: String) = h.texts(h.inputView).any { it == text }
            assertTrue(split())
            until("微软双拼") { EngineState.shuangpinScheme.types(';') }
            // ying: the tests' small data has no xing
            h.tap(h.key("y"))
            h.longPress(h.key("l"), ";")
            until("ying's candidates") { shown("应") }
            h.tap(h.keys().first { it.id == "space" })
            until("the word") { h.field.text.toString() == "应" }
            // with nothing typed it is the mark
            h.longPress(h.key("l"), ";")
            until("the mark") { h.field.text.length == 2 }
            assertTrue(h.field.text.toString(), h.field.text.last() in ";；")
        } finally {
            host.stop()
            EngineState.shuangpinScheme = scheme
            home.deleteRecursively()
        }
    }
}
