/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.SceneShownKey
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.input.keyboard.KeyDrawing
import org.fcitx.fcitx5.android.input.keyboard.KeyMarkPosition
import org.fcitx.fcitx5.android.input.sent
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.SwipeOrientation
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.input.shortcut.SwipeWay
import org.fcitx.fcitx5.android.scene.Op
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** Each key's two slots: a text drawn as its first two characters and typed whole, the slots flipped with their places. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class SwipeSlotsUatTest {

    @get:Rule
    val prefs = PrefsRule()

    private var made: KeyboardHarness? = null

    @After
    fun close() {
        made?.close()
    }

    private val internal get() = AppPrefs.getInstance().internal

    private fun harness(keyboard: ImKeyboard? = null) =
        KeyboardHarness(TestThemes.PixelLight, keyboards = keyboard?.let { ImKeyboards.Chosen(pinyin = it) }).also { made = it }.start()

    private fun KeyboardHarness.marksOf(label: String): String {
        val m = (keys().first { it.label == label } as SceneShownKey).markPlaces()
        return "${m.shortcuts.joinToString(",").ifEmpty { "-" }} ${m.symbol ?: "-"}"
    }

    @Test
    @Uat("ST-97")
    fun aTextSlotShowsTwoCharactersAndTypesAll() {
        prefs.set(internal.keySwipes, SwipeSlots.Default.with("full/q", up = false, SwipeSlot.Text("你好世界")).with("full/q", up = true, SwipeSlot.Empty).serialize())
        val h = harness()
        assertTrue(h.texts().toString(), "你好…" in h.texts())
        assertFalse(h.texts().toString(), "你好世界" in h.texts())
        assertEquals("the text at 下滑图标位置, no symbol", "TL -", h.marksOf("q"))
        val q = h.key("q")
        h.swipe(q, 0f, q.height * 1.3f)
        h.idle()
        assertEquals("你好世界", h.field.text.toString())
        h.swipe(q, 0f, -q.height * 1.3f)
        h.idle()
        assertTrue(h.sent().toString(), "key=q," in h.sent().last())
    }

    private val keyboard get() = AppPrefs.getInstance().keyboard

    // a narrow letter: on a phone a wide one leaves no room at its side, and the mark is let go (key_mark_yield)
    private val rightText = SwipeSlots.Default.with("full/i", SwipeWay.Right, SwipeSlot.Text("右")).serialize()

    // where "右" is drawn on i, from its centre, by the key's width and height
    private fun KeyboardHarness.sideMark(): Pair<Double, Double>? {
        val i = key("i") as SceneShownKey
        val face = i.node.shape.bounds
        val op = i.node.ops(false).filterIsInstance<Op.Text>().firstOrNull { it.text == "右" } ?: return null
        val x = op.x + op.size * op.scaleX / 2
        val y = op.baseline - op.size * 0.75 / 2
        return (x - face.centerX) / face.width to (y - face.centerY) / face.height
    }

    private fun KeyboardHarness.swipeSideways(label: String, right: Boolean) {
        val k = key(label)
        swipe(k, (if (right) 1.3f else -1.3f) * k.height, 0f)
        idle()
    }

    @Test
    @Uat("KB-373")
    fun aRightSwipeOnTypesItsTextItsMarkAtTheRightSide() {
        prefs.set(internal.keySwipes, rightText)
        prefs.set(keyboard.swipeRight, true)
        val h = harness()
        val (x, y) = h.sideMark()!!
        assertTrue("$x $y", x > 0.2 && kotlin.math.abs(y) < 0.2)
        h.swipeSideways("i", right = true)
        assertEquals("右", h.field.text.toString())
        // left off: the same move that way is a tap
        h.swipeSideways("i", right = false)
        assertTrue(h.sent().toString(), "key=i," in h.sent().last())
    }

    @Test
    @Uat("KB-373")
    fun sidesOffNoMarkAndTheMoveAsBefore() {
        prefs.set(internal.keySwipes, rightText)
        val h = harness()
        assertEquals(null, h.sideMark())
        // as before left and right: off the key sideways, the tap is let go
        h.swipeSideways("i", right = true)
        assertEquals("", h.field.text.toString())
        assertTrue(h.sent().toString(), h.sent().none { "key=i," in it })
    }

    // a screen reader cannot swipe: each way that runs something is an action on the key, done as the lift does it
    @Test
    fun aKeysSwipesAreItsScreenReaderActions() {
        prefs.set(internal.keySwipes, rightText)
        prefs.set(keyboard.swipeRight, true)
        val h = harness()
        val canvas = KeyboardHarness.boardCanvas(h.inputView)!!
        val provider = canvas.accessibilityNodeProvider!!
        fun node(id: String): Pair<Int, AccessibilityNodeInfoCompat> {
            val n = canvas.scene!!.keys.indexOf(canvas.keyAt(id, 0))
            return n to AccessibilityNodeInfoCompat.wrap(provider.createAccessibilityNodeInfo(n)!!)
        }
        val (i, info) = node("i")
        val right = info.actionList.single { it.label?.endsWith("右") == true }
        assertEquals(R.id.key_swipe_right, right.id)
        // a's swipe down selects all, as built in; left is off
        val ways = node("a").second.actionList.filter { it.id in swipeIds }.map { it.id }
        assertEquals(listOf(R.id.key_swipe_down), ways)
        assertTrue(provider.performAction(i, right.id, null))
        h.idle()
        assertEquals("右", h.field.text.toString())
    }

    private val swipeIds = listOf(R.id.key_swipe_up, R.id.key_swipe_down, R.id.key_swipe_left, R.id.key_swipe_right)

    // up and down off, right on: a character key's swipe right is still one past the tap's reach, shown pressed throughout
    @Test
    @Uat("KB-375")
    fun rightAloneOnASwipeRightPastAKeysWidthStaysAndTypes() {
        prefs.set(internal.keySwipes, rightText)
        prefs.set(keyboard.swipeUp, false)
        prefs.set(keyboard.swipeDown, false)
        prefs.set(keyboard.swipeRight, true)
        val h = harness()
        val i = h.key("i")
        val f = h.finger(i, h.at(i))
        val y = i.height / 2f
        for (step in 1..8) f.move(KeyboardHarness.Touch(i.width / 2f + step * 0.2f * i.width, y))
        assertTrue("i let go past a key's width", KeyboardHarness.boardCanvas(h.inputView)!!.shownPressed("i"))
        f.up(KeyboardHarness.Touch(i.width / 2f + 1.6f * i.width, y))
        h.idle()
        assertEquals("右", h.field.text.toString())
    }

    @Test
    @Uat("KB-374")
    fun withGlideTypingPickedNoRightSwipeNorMarkTillItIsOff() {
        prefs.set(internal.keySwipes, rightText)
        prefs.set(keyboard.swipeRight, true)
        prefs.set(keyboard.keyDrawing, KeyDrawing.Glide)
        val h = harness()
        assertEquals(null, h.sideMark())
        h.swipeSideways("i", right = true)
        assertEquals("", h.field.text.toString())
        // the keyboard has them back at once, not remade
        prefs.set(keyboard.keyDrawing, KeyDrawing.Off)
        h.idle()
        assertTrue(h.sideMark() != null)
        h.swipeSideways("i", right = true)
        assertEquals("右", h.field.text.toString())
    }

    // a stroke set on a key's swipe: its icon drawn, swiped up the engine's stroke key sent, nothing committed first;
    // under 笔画筛选 with pinyin typed too, the key's own way winning over the stroke drawn (on 九键's 1 as well)
    @Test
    @Uat("ST-120")
    fun aStrokeSlotSendsItsStroke() {
        val pie = "sym=${UNICODE + Keyboard.strokeKey('p')},"
        class Row(val why: String, val keyboard: ImKeyboard, val drawing: KeyDrawing, val typed: String, val sent: List<Boolean>, val nine: String = "3")
        assertRows(
            listOf(
                Row("nine keys, 在键上划 off, pinyin typed: the slot's stroke, to filter by", ImKeyboard.NINE_KEYS, KeyDrawing.Off, "wang", listOf(true)),
                Row("nine keys, 在键上划 off, nothing typed: the stroke key still, never DEF (the engine drops it)", ImKeyboard.NINE_KEYS, KeyDrawing.Off, "", listOf(true)),
                Row("nine keys, 笔画筛选, nothing typed: no stroke drawn then, so the slot's", ImKeyboard.NINE_KEYS, KeyDrawing.StrokeFilter, "", listOf(true)),
                Row("nine keys, 笔画筛选, pinyin typed: the slot's, not the stroke drawn (up, none)", ImKeyboard.NINE_KEYS, KeyDrawing.StrokeFilter, "wang", listOf(true)),
                Row("nine keys' 1, 笔画筛选, pinyin typed: a stroke starts on it too (the 3×3), the slot's all the same", ImKeyboard.NINE_KEYS, KeyDrawing.StrokeFilter, "wang", listOf(true), nine = "1"),
                Row("nine keys' 1, 笔画筛选, nothing typed: no stroke drawn then, so the slot's", ImKeyboard.NINE_KEYS, KeyDrawing.StrokeFilter, "", listOf(true), nine = "1"),
                Row("nine keys' 1, 在键上划 off, pinyin typed: the slot's", ImKeyboard.NINE_KEYS, KeyDrawing.Off, "wang", listOf(true), nine = "1"),
                Row("nine keys' 1, 滑行输入, pinyin typed: no stroke drawn (the nine keys never glide), so the slot's", ImKeyboard.NINE_KEYS, KeyDrawing.Glide, "wang", listOf(true), nine = "1"),
                Row("full keyboard, 在键上划 off, pinyin typed: the same key, any keyboard", ImKeyboard.FULL, KeyDrawing.Off, "wo", listOf(true)),
            ),
            { it.why },
        ) { row ->
            val full = row.keyboard == ImKeyboard.FULL
            prefs.set(internal.keySwipes, SwipeSlots.Default.with(if (full) "full/q" else "t9/${row.nine}", up = true, SwipeSlot.Command(KeyCommand.StrokePie)).serialize())
            prefs.set(AppPrefs.getInstance().keyboard.keyDrawing, row.drawing)
            val h = harness(row.keyboard)
            try {
                val key = (if (full) h.key("q") else h.nineKey(row.nine)) as SceneShownKey
                val icons = key.node.ops(false).filterIsInstance<org.fcitx.fcitx5.android.scene.Op.Icon>().map { it.name }
                assertTrue("$icons", "stroke-p" in icons)
                if (row.typed.isNotEmpty()) {
                    h.api.inputPanelCached = HostEvent.InputPanel(FormattedText(arrayOf(row.typed), intArrayOf(0), row.typed.length), FormattedText.Empty, FormattedText.Empty)
                    h.emit(h.api.inputPanelCached)
                }
                h.api.calls.clear()
                h.swipe(key, 0f, -key.height * 1.3f)
                h.idle()
                assertEquals("${h.sent()}", row.sent, h.sent().map { pie in it })
                assertEquals(emptyList<String>(), h.api.calls.filter { it.startsWith("select(") || it.startsWith("reset(") || it == "clearTyped()" })
                assertEquals("", h.field.text.toString())
            } finally {
                close()
            }
        }
    }

    // GitHub #14: q's 下滑 set to 笔画：横, swiped down while pinyin was typed under 笔画筛选, drew 竖
    @Test
    @Uat("KB-144")
    fun underStrokeFilterAKeysOwnWayWinsItsOtherWaysAndOtherKeysStillDraw() {
        fun stroke(c: Char) = "sym=${UNICODE + Keyboard.strokeKey(c)},"
        prefs.set(internal.keySwipes, SwipeSlots.Default.with("full/q", up = false, SwipeSlot.Command(KeyCommand.StrokeHeng)).serialize())
        prefs.set(AppPrefs.getInstance().keyboard.keyDrawing, KeyDrawing.StrokeFilter)
        val h = harness(ImKeyboard.FULL)
        h.api.inputPanelCached = HostEvent.InputPanel(FormattedText(arrayOf("wo"), intArrayOf(0), 2), FormattedText.Empty, FormattedText.Empty)
        h.emit(h.api.inputPanelCached)
        fun swiped(label: String, dy: Float): List<String> {
            h.api.calls.clear()
            val key = h.key(label)
            h.swipe(key, 0f, key.height * dy)
            h.idle()
            return h.sent().mapNotNull { Regex("sym=\\d+,").find(it)?.value }
        }
        assertEquals("q down: its own 横, no 竖 drawn", listOf(stroke('h')), swiped("q", 1.3f))
        assertEquals("w down, nothing set: 竖 drawn", listOf(stroke('s')), swiped("w", 1.3f))
        assertEquals("q up, nothing set that way: a stroke drawn up, none", emptyList<String>(), swiped("q", -1.3f))
        assertEquals("", h.field.text.toString())
    }

    // 右滑 on, i's set to 笔画：竖: across on i is its own way, across on o (none set) still draws 横
    @Test
    @Uat("KB-376")
    fun underStrokeFilterAKeysOwnRightSwipeWinsAndOtherKeysStillDrawAcross() {
        fun stroke(c: Char) = "sym=${UNICODE + Keyboard.strokeKey(c)},"
        prefs.set(internal.keySwipes, SwipeSlots.Default.with("full/i", SwipeWay.Right, SwipeSlot.Command(KeyCommand.StrokeShu)).serialize())
        prefs.set(keyboard.swipeRight, true)
        prefs.set(keyboard.keyDrawing, KeyDrawing.StrokeFilter)
        val h = harness(ImKeyboard.FULL)
        h.typed("wo")
        fun swiped(label: String, dx: Float): List<String> {
            h.api.calls.clear()
            val key = h.key(label)
            h.swipe(key, key.height * dx, 0f)
            h.idle()
            return h.sent().mapNotNull { Regex("sym=\\d+,").find(it)?.value }
        }
        assertEquals("i right: its own 竖, no 横 drawn", listOf(stroke('s')), swiped("i", 1.3f))
        assertEquals("o right, nothing set: 横 drawn", listOf(stroke('h')), swiped("o", 1.3f))
        assertEquals("", h.field.text.toString())
    }

    private fun KeyboardHarness.typed(pinyin: String) {
        api.inputPanelCached = HostEvent.InputPanel(
            if (pinyin.isEmpty()) FormattedText.Empty else FormattedText(arrayOf(pinyin), intArrayOf(0), pinyin.length),
            FormattedText.Empty, FormattedText.Empty,
        )
        emit(api.inputPanelCached)
    }

    private fun KeyboardHarness.selection() = field.selectionStart to field.selectionEnd

    private fun KeyboardHarness.swipeDown(label: String) {
        val k = key(label)
        swipe(k, 0f, k.height * 1.3f)
        idle()
    }

    @Test
    @Uat("KB-350")
    fun aSwipeThatEditsJustAfterAPickDoesNothingAMomentLaterItRuns() {
        val h = harness()
        h.field.setText("hello")
        h.field.setSelection(5)
        h.idle()
        repeat(4) { i ->
            h.typed("hao")
            h.typed("")
            h.advance(300)
            h.swipeDown("a")
            assertEquals("$i: 全选 not run 300 ms after a pick", 5 to 5, h.selection())
        }
        assertEquals("said the first 3 times", 3, internal.swipeGuardHintShown.getValue())
        h.advance(900)
        h.swipeDown("a")
        assertEquals("全选 a moment later", 0 to 5, h.selection())
    }

    @Test
    @Uat("KB-351")
    fun withoutTheStrokeFilterAnEditingSwipeWhileTypingDoesNothingTheSwitchOffRunsIt() {
        val h = harness()
        h.field.setText("hello")
        h.field.setSelection(5)
        h.idle()
        h.typed("hao")
        h.swipeDown("a")
        assertEquals(5 to 5, h.selection())
        assertTrue(h.sent().toString(), h.sent().none { "key=a," in it })
        prefs.set(AppPrefs.getInstance().keyboard.swipeGuardTyping, false)
        h.typed("hao")
        h.swipeDown("a")
        assertEquals("the switch off: 全选 as in 0.7.2", 0, h.selection().first)
    }

    @Test
    @Uat("KB-352")
    fun whileTypingTheFirstsSwitchesAndTheSpacesSwipesStillRun() {
        prefs.set(internal.keySwipes, SwipeSlots.Default.with("full/w", up = false, SwipeSlot.Command(KeyCommand.FieldStart)).serialize())
        val h = harness()
        h.typed("hao")
        val q = h.key("q")
        val before = h.sent().size
        h.swipe(q, 0f, -q.height * 1.3f)
        h.idle()
        assertEquals("q's swipe up, its long press's first, typed", before + 1, h.sent().size)
        h.field.setText("hello")
        h.field.setSelection(5)
        h.idle()
        h.typed("hao")
        h.swipeDown("w")
        assertEquals("光标到开头 on a letter key while typing: nothing", 5 to 5, h.selection())
    }

    private fun english(): KeyboardHarness {
        val h = KeyboardHarness(TestThemes.PixelLight, im = KeyboardHarness.ENGLISH).also { made = it }.start()
        h.emit(HostEvent.InputMethodChanged(KeyboardHarness.ENGLISH))
        h.field.setText("hello")
        h.field.setSelection(5)
        h.idle()
        return h
    }

    // a tap with its place, as a finger's: only such a tap is a letter whose report is waited for
    private fun KeyboardHarness.tapAt(label: String) {
        val k = key(label)
        touch(k, at(k), at(k, 0f, 0f, 16))
    }

    @Test
    @Uat("KB-352")
    fun inEnglishATappedLetterLeavesTheEditingSwipesBe() {
        // the fake host reports no panel, as English typed as is does not: the keyboard's own word after the key tells
        val h = english()
        h.tapAt("h")
        h.idle()
        assertTrue(h.api.calls.toString(), h.api.calls.any { "sendKey(key=h," in it })
        h.swipeDown("a")
        assertEquals("全选 straight after h", 0 to h.field.length(), h.selection())
    }

    @Test
    @Uat("KB-352")
    fun aLetterWhoseReportNeverComesGuardsOnlyAWhile() {
        val h = english()
        // the key's job held on the host's thread, and the word after it with it
        h.api.keyDelay = { 5000L }
        h.tapAt("h")
        h.swipeDown("a")
        assertEquals("said why", 1, internal.swipeGuardHintShown.getValue())
        h.advance(500)
        h.swipeDown("a")
        h.advance(5000)
        assertEquals("全选 half a second on, though no report came", 0 to h.field.length(), h.selection())
        assertEquals("the first swipe ran nothing", 1, internal.swipeGuardHintShown.getValue())
    }

    @Test
    @Uat("KB-350")
    fun aSwipeDownInTheGraceIsGuardedToItsLiftThoughTheGraceEnds() {
        val h = harness()
        h.field.setText("hello")
        h.field.setSelection(5)
        h.idle()
        h.typed("hao")
        h.typed("")
        h.advance(550)
        val a = h.key("a")
        val f = h.finger(a, h.at(a))
        h.after(16)
        f.move(h.at(a, 0f, a.height * 0.6f))
        h.after(16)
        f.move(h.at(a, 0f, a.height * 1.3f))
        // past the 700 ms grace by the lift
        h.after(250)
        f.up(h.at(a, 0f, a.height * 1.3f))
        h.idle()
        assertEquals("全选 not run", 5 to 5, h.selection())
    }

    @Test
    @Uat("ST-98")
    fun flippedTheSwipesSwapAndTheMarksStay() {
        val k = AppPrefs.getInstance().keyboard
        // as 翻转上下滑 leaves them: the slots flipped, the two places swapped
        prefs.set(internal.keySwipes, SwipeSlots.Default.flippedAll(listOf("fn/space", "fn/backspace")).serialize())
        prefs.set(k.swipeUpPosition, KeyMarkPosition.TopLeft)
        prefs.set(k.swipeDownPosition, KeyMarkPosition.TopRight)
        val h = harness()
        assertEquals("全选 still top left, @ top right", "TL TR", h.marksOf("a"))
        val a = h.key("a")
        h.swipe(a, 0f, a.height * 1.3f)
        h.idle()
        assertTrue(h.sent().toString(), "key=@," in h.sent().last())
        assertEquals(SwipeSlot.Command(KeyCommand.SelectAll), SwipeSlots.parse(internal.keySwipes.getValue()).resolve("full/a", up = true))
        assertEquals(SwipeOrientation.FirstDown, SwipeSlots.parse(internal.keySwipes.getValue()).orientation)
        val backspace = h.keyNamed("backspace") as SceneShownKey
        val face = backspace.node.shape.bounds
        val icons = backspace.node.ops(false).filterIsInstance<org.fcitx.fcitx5.android.scene.Op.Icon>().associate { it.name to it.box }
        val restore = icons.getValue("restore")
        val clear = icons.getValue("delete-sweep")
        assertTrue("恢复 top left: $restore", restore.centerX < face.centerX && restore.centerY < face.centerY)
        assertTrue("清除 top right: $clear", clear.centerX > face.centerX && clear.centerY < face.centerY)
    }

    // 注音九键's ˉ, a key no layout names: its ˙ swiped the way the orientation puts every long press's first
    @Test
    fun anUnnamedKeysSwipeFollowsTheOrientation() {
        val k = AppPrefs.getInstance().keyboard
        prefs.set(internal.zhuyinTraditionalTold, true)
        fun swiped(orientation: SwipeOrientation, down: Boolean): Pair<String, String> {
            prefs.set(internal.keySwipes, SwipeSlots.Default.applied(orientation).serialize())
            // as SwipeMigration leaves an upgrade: the first's mark where 标点位置 was (top right)
            prefs.set(k.swipeUpPosition, if (orientation == SwipeOrientation.FirstUp) KeyMarkPosition.TopRight else KeyMarkPosition.TopLeft)
            prefs.set(k.swipeDownPosition, if (orientation == SwipeOrientation.FirstUp) KeyMarkPosition.TopLeft else KeyMarkPosition.TopRight)
            val h = harness(ImKeyboard.ZHUYIN_NINE)
            val tone = h.key("ˉ")
            h.api.calls.clear()
            h.swipe(tone, 0f, (if (down) 1.3f else -1.3f) * tone.height)
            h.idle()
            val out = h.sent().joinToString() to h.marksOf("ˉ")
            h.close()
            made = null
            return out
        }
        val neutralUp = swiped(SwipeOrientation.FirstUp, down = false)
        val tappedDown = swiped(SwipeOrientation.FirstUp, down = true)
        assertTrue("˙ and ˉ apart: $neutralUp $tappedDown", neutralUp.first.isNotEmpty() && neutralUp.first != tappedDown.first)
        assertEquals("first down: ˙ down", neutralUp.first, swiped(SwipeOrientation.FirstDown, down = true).first)
        assertEquals("first down: up a tap", tappedDown.first, swiped(SwipeOrientation.FirstDown, down = false).first)
        assertEquals("- -", neutralUp.second)
        assertEquals("- -", swiped(SwipeOrientation.FirstDown, down = true).second)
        prefs.set(internal.keySwipes, SwipeSlots.Default.flippedAll(listOf("fn/space", "fn/backspace")).serialize())
        val h = harness(ImKeyboard.ZHUYIN_NINE)
        val tone = h.key("ˉ")
        h.api.calls.clear()
        h.swipe(tone, 0f, 1.3f * tone.height)
        h.idle()
        assertEquals(neutralUp.first, h.sent().joinToString())
    }

    @Test
    @Uat("ST-100")
    fun aGroupKeysLongPressSetByName() {
        prefs.setList("g14/qw", listOf("Q", "W", "1", "q", "w", "①", "②"), first = "①")
        val h = harness(ImKeyboard.KEYS14)
        val qw = h.key("QW")
        val shown = h.longPress(qw)
        assertTrue(shown.toString(), shown.containsAll(listOf("①", "②", "Q", "w")))
        h.idle()
        h.swipe(qw, 0f, -qw.height * 1.3f)
        h.idle()
        assertTrue(h.field.text.toString() + h.sent(), "①" in h.field.text.toString() || h.sent().any { "①" in it })
    }
}
