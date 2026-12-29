/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.scene.SceneConsts
import org.fcitx.fcitx5.android.scene.SceneIconNames
import android.graphics.RectF
import android.text.InputType
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.ManagedPreference
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.rs.RustTables
import org.fcitx.fcitx5.android.engine.table.KeyLabels
import org.fcitx.fcitx5.android.engine.table.TableKeyboard
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.SceneShownKey
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.input.keyboard.KeyMarkPosition
import org.fcitx.fcitx5.android.input.keyboard.KeyShortcutLooks
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
import org.fcitx.fcitx5.android.input.keyboard.OneHanded
import org.fcitx.fcitx5.android.input.keyboard.canvas.AndroidTextMeasurer
import org.fcitx.fcitx5.android.input.keyboard.canvas.KeyboardCanvasView
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneFonts
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcutPages
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.scene.Box
import org.fcitx.fcitx5.android.scene.Op
import org.fcitx.fcitx5.android.scene.rules.KeyTextScale
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * The marks on every key of every keyboard, for every pair of 标点位置 and 快捷键图标位置 and every keyboard style:
 * never two over each other. A symbol is left out only where it does not fit at its class's size.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class)
class KeyMarksEverywhereUatTest {

    @get:Rule
    val prefs = PrefsRule()

    // a later test reads it
    private val schemeWas = EngineState.shuangpinScheme
    private val syllablesWas = EngineState.syllablesState.value

    @After
    fun close() {
        EngineState.tableKeyboardState.value = null
        EngineState.shuangpinScheme = schemeWas
        EngineState.syllablesState.value = syllablesWas
    }

    private fun entry(im: String, name: String) = InputMethodEntry(im, name, "", name.take(1), "zh_CN")

    private val shuangpin = entry(InputMethodCatalog.SHUANGPIN, "双拼")

    private class Board(
        val name: String,
        val im: InputMethodEntry = KeyboardHarness.PINYIN,
        val keyboards: ImKeyboards.Chosen? = null,
        val inputType: Int = InputType.TYPE_CLASS_TEXT,
        val table: TableKeyboard? = null,
        val symbols: Boolean = false,
        val scheme: ShuangpinScheme? = null,
        // 笔画 typing: its 、 and * become 分词 and 通配, another face for the marks
        val typing: Boolean = false,
    )

    private val boards = listOf(
        Board("全键盘", keyboards = ImKeyboards.Chosen()),
        Board("九键", keyboards = ImKeyboards.Chosen(pinyin = ImKeyboard.NINE_KEYS)),
        Board("14 键", keyboards = ImKeyboards.Chosen(pinyin = ImKeyboard.KEYS14)),
        Board("18 键", keyboards = ImKeyboards.Chosen(pinyin = ImKeyboard.KEYS18)),
        Board("双拼九键", shuangpin, ImKeyboards.Chosen(shuangpin = ImKeyboard.NINE_KEYS)),
        Board("双拼 14 键", shuangpin, ImKeyboards.Chosen(shuangpin = ImKeyboard.KEYS14)),
        Board("双拼 18 键", shuangpin, ImKeyboards.Chosen(shuangpin = ImKeyboard.KEYS18)),
        Board("乱序17", shuangpin, ImKeyboards.Chosen(), scheme = ShuangpinScheme.LUAN17),
        Board("英文九键", KeyboardHarness.ENGLISH, ImKeyboards.Chosen(english = ImKeyboard.NINE_KEYS)),
        Board("大千", keyboards = ImKeyboards.Chosen(pinyin = ImKeyboard.ZHUYIN_FULL)),
        Board("注音九键", keyboards = ImKeyboards.Chosen(pinyin = ImKeyboard.ZHUYIN_NINE)),
        Board("笔画", entry(InputMethodCatalog.STROKE, "笔画")),
        Board("笔画（打字）", entry(InputMethodCatalog.STROKE, "笔画"), typing = true),
        Board(
            "五笔两行字根", entry(InputMethodCatalog.WUBI, "五笔"),
            table = TableKeyboard(InputMethodCatalog.WUBI, emptySet(), false, KeyLabels.ROOTS, RustTables.roots(InputMethodCatalog.WUBI)),
        ),
        Board(
            "五笔键名", entry(InputMethodCatalog.WUBI, "五笔"),
            table = TableKeyboard(InputMethodCatalog.WUBI, emptySet(), false, KeyLabels.NAMES, RustTables.roots(InputMethodCatalog.WUBI)),
        ),
        Board("数字键盘", inputType = InputType.TYPE_CLASS_NUMBER),
        Board("符号页", keyboards = ImKeyboards.Chosen(), symbols = true),
    )

    private class Local {
        private val undo = mutableListOf<() -> Unit>()

        fun <T : Any> set(pref: ManagedPreference<T>, value: T) {
            val was = pref.getValue()
            undo += { pref.setValue(was) }
            pref.setValue(value)
        }

        fun setStyle(style: KeyboardStyle, side: OneHanded? = null) {
            side?.let { set(ThemeManager.prefs.oneHandedSide, it) }
            TestStyles.set(style)
            undo += { TestStyles.clear() }
        }

        fun undo() {
            undo.asReversed().forEach { it() }
            undo.clear()
        }
    }

    private class Mode(val name: String, val set: (Local) -> Unit)

    private val upright = listOf(
        Mode("标准") {},
        Mode("紧凑") { compact(it) },
        Mode("悬浮") { it.setStyle(KeyboardStyle.FLOATING) },
        Mode("单手") { it.setStyle(KeyboardStyle.ONE_HANDED, side = OneHanded.Right) },
        Mode("紧凑单手") { p -> compact(p); p.setStyle(KeyboardStyle.ONE_HANDED, side = OneHanded.Right) },
    )

    private val turned = listOf(
        Mode("横屏") {},
        Mode("横屏紧凑") { compact(it) },
    )

    private companion object {
        // content.rs's, written out on purpose: changed there, this checks the old geometry until copied again
        const val SYMBOL_DP = 10.666667
        const val GAP_DP = 1.0

        // Drawn.markAt's hair more
        const val SQUEEZE_SLACK = 0.01

        // upright with every command's way its name, as measured; more means names crowd symbols out where they did not
        const val LET_GO_FOR_NAMES = 206

        fun compact(p: Local) {
            p.set(AppPrefs.getInstance().keyboard.keyboardHeightPercent, 20)
            p.set(AppPrefs.getInstance().keyboard.keyboardHeightPercentLandscape, 34)
        }
    }

    // a text's glyphs (measured), an icon's box
    private fun drawn(k: SceneShownKey): List<Pair<String, RectF>> {
        var labelSeen = false
        return k.node.ops(false).mapNotNull { op ->
        when (op) {
            // an app icon's ink is its paths; a theme's own, its whole square
            is Op.Icon -> "icon ${op.name}" to (SceneIconNames.INK[op.name]?.takeIf { op.name !in themedIcons }?.let { within(op.box, it) } ?: op.box)
                .let { RectF(it.left.toFloat(), it.top.toFloat(), it.right.toFloat(), it.bottom.toFloat()) }
            is Op.Text -> {
                val ink = measurer.measure(op.text, op.font, op.weight, op.size).ink
                val r = RectF((ink.left * op.scaleX).toFloat(), ink.top.toFloat(), (ink.right * op.scaleX).toFloat(), ink.bottom.toFloat())
                val what = when {
                    op.text == k.label && !labelSeen -> "label".also { labelSeen = true }
                    op.text == k.alt -> "symbol"
                    else -> "text ${op.text}"
                }
                if (r.isEmpty) null else what to r.apply { offset(op.x.toFloat(), op.baseline.toFloat()) }
            }
            else -> null
        }
        }
    }

    private val themedIcons by lazy {
        val t = ThemeManager.activeTheme
        org.fcitx.fcitx5.android.input.keyboard.canvas.SceneThemes.of(t, ThemeManager.shownLook(t))?.icons?.keys.orEmpty()
    }

    private val measurer by lazy { AndroidTextMeasurer(SceneFonts(ThemeManager.shownLook(ThemeManager.activeTheme))) }

    // how many px each symbol left out is short of fitting at the marks' least scale
    private val dropped = sortedMapOf<String, Float>()

    // an icon's ink, of its square of 24
    private fun within(box: Box, ink: List<Double>): Box {
        val x = listOf(ink[0], ink[2]).map { box.left + it * box.width / 24 }
        val y = listOf(ink[1], ink[3]).map { box.top + it * box.height / 24 }
        return Box(x[0], y[0], x[1], y[1])
    }

    /** A symbol the board draws, and where on its key's face: how far in from each side. */
    private class Sample(val op: Op.Text, val ink: RectF, face: Box) {
        val left = ink.left - face.left.toFloat()
        val right = face.right.toFloat() - ink.right
        val top = ink.top - face.top.toFloat()
        val bottom = face.bottom.toFloat() - ink.bottom
        val centred = kotlin.math.abs(left - right) < 1f
    }

    // key_mark_yield.rs's rule 4: a symbol is left out only where it still meets what the key draws at [least]'s size; put
    // where the board's [sample] is on its own key; how many px it is short, 0 where it fits
    private fun short(k: SceneShownKey, symbol: String, d: List<Pair<String, RectF>>, sample: Sample?, compact: Boolean, least: Boolean, slack: Float = 0f): Float {
        // an infinite shortfall would pass whatever the engine did
        assertTrue("${k.label.ifEmpty { k.description }}: symbol $symbol left out, no symbol drawn on the board to measure it by", sample != null)
        if (sample == null) return Float.POSITIVE_INFINITY
        val dp = FcitxApplication.getInstance().resources.displayMetrics.density
        // floating, the board's text scale not known here: as docked, larger, so a symbol is no sooner found to fit
        val nominal = SYMBOL_DP * dp * KeyTextScale.of(compact, null)
        val size = if (least) nominal * SceneConsts.number("rules/key_mark_yield.rs", "MIN_MARK_SCALE") else sample.op.size
        val face = k.node.shape.bounds
        val others = d.filter { it.first != "symbol" }.map { it.second }
        fun inkAt(f: Double) = measurer.measure(symbol, sample.op.font, sample.op.weight, size * f).ink
        fun stays(f: Double): Boolean {
            val ink = inkAt(f)
            val (w, h) = (ink.right - ink.left).toFloat() to (ink.bottom - ink.top).toFloat()
            val x = when {
                sample.centred -> ((face.left + face.right) / 2).toFloat() - w / 2
                sample.left < sample.right -> face.left.toFloat() + sample.left
                else -> face.right.toFloat() - sample.right - w
            }
            val y = if (sample.top < sample.bottom) face.top.toFloat() + sample.top else face.bottom.toFloat() - sample.bottom - h
            val gap = GAP_DP.toFloat() * dp + slack
            return others.none { RectF.intersects(it, RectF(x - gap, y - gap, x + w + gap, y + h + gap)) }
        }
        if (stays(1.0)) return 0f
        var lo = 0.0
        var hi = 1.0
        while (hi - lo > 1e-3) ((lo + hi) / 2).let { if (stays(it)) lo = it else hi = it }
        val m = inkAt(1.0)
        return ((1 - lo) * maxOf(m.right - m.left, m.bottom - m.top)).toFloat()
    }

    private fun checkKey(case: String, k: SceneShownKey, symbols: Boolean, sample: Sample?, compact: Boolean) {
        // a table's roots in lines stay as theme 3.0 set them, nothing yielding to them
        if ('\n' in k.label) return
        val d = drawn(k)
        val name = k.label.ifEmpty { k.description }
        for (i in d.indices) for (j in i + 1 until d.size) {
            assertTrue("$case key $name: ${d[i]} meets ${d[j]}", !RectF.intersects(d[i].second, d[j].second))
        }
        if (userShortcuts) {
            k.node.ops(false).filterIsInstance<Op.Text>().filter { it.text in names && it.text != k.label }.forEach {
                assertTrue("$case key $name: ${it.text} squeezed to ${it.scaleX}", it.scaleX >= leastSqueeze - SQUEEZE_SLACK)
            }
        }
        val symbol = k.alt
        if (symbols && symbol != null && d.none { it.first == "symbol" }) {
            // a px less face than the engine's (snapped boxes, unsnapped marks), so only a symbol that fits with room to spare
            // counts as left out wrongly
            val there = short(k, symbol, d, sample, compact, least = false, slack = 1f)
            assertTrue("$case key $name: symbol $symbol left out, but it fits at its class's size", there > 0f)
            val short = short(k, symbol, d, sample, compact, least = true)
            dropped["$case: $name symbol $symbol"] = short
        }
    }

    private val leastSqueeze = SceneConsts.number("engine/content.rs", "LEAST_NAME_SQUEEZE")

    private val places = KeyMarkPosition.entries

    private val legal = places.flatMap { symbol ->
        places.filter { it != symbol || it == KeyMarkPosition.None }.map { symbol to it }
    }

    private fun check(board: Board, mode: Mode, h: KeyboardHarness) {
        var keys = 0
        for ((symbolAt, shortcutAt) in legal) {
            prefs.set(AppPrefs.getInstance().keyboard.swipeUpPosition, symbolAt)
            prefs.set(AppPrefs.getInstance().keyboard.swipeDownPosition, shortcutAt)
            h.idle()
            KeyboardHarness.all(h.inputView).filterIsInstance<KeyboardCanvasView>().forEach { it.invalidateScene() }
            h.relayout()
            val case = "${board.name} ${mode.name} 标点${symbolAt.name} 快捷键${shortcutAt.name}"
            val shown = h.keys().filterIsInstance<SceneShownKey>()
            val sample = shown.mapNotNull { k ->
                val op = k.node.ops(false).filterIsInstance<Op.Text>().firstOrNull { it.text == k.alt } ?: return@mapNotNull null
                drawn(k).firstOrNull { it.first == "symbol" }?.let { Sample(op, it.second, k.node.shape.bounds) }
            }.maxByOrNull { it.op.size }
            val compact = "紧凑" in mode.name
            val before = dropped.size
            // 左侧 and 右侧: held to not meeting what else the key draws, not to how much it was short
            val corner = symbolAt != KeyMarkPosition.None && symbolAt != KeyMarkPosition.Left && symbolAt != KeyMarkPosition.Right
            for (k in shown) checkKey(case, k, corner, sample, compact)
            if (dropped.size > before) println("KeyMarksEverywhere $case: ${dropped.size - before} left out")
            keys += shown.size
        }
        assertTrue("${board.name} ${mode.name}: keys", keys > 0)
    }

    private fun each(modes: List<Mode>) {
        prefs.set(AppPrefs.getInstance().internal.zhuyinTraditionalTold, true)
        for (mode in modes) for (board in boards) {
            val local = Local()
            mode.set(local)
            EngineState.shuangpinScheme = board.scheme ?: schemeWas
            KeyboardHarness(keyboards = board.keyboards, im = board.im).use { h ->
                h.start(board.inputType)
                board.table?.let {
                    EngineState.tableKeyboardState.value = it
                    h.idle()
                    h.relayout()
                }
                if (board.symbols) {
                    h.tap(h.key("符"))
                    h.idle()
                }
                if (board.typing) {
                    EngineState.syllablesState.value = EngineState.SyllableState(im = InputMethodCatalog.STROKE, composing = true)
                    h.idle()
                }
                check(board, mode, h)
                EngineState.tableKeyboardState.value = null
                EngineState.syllablesState.value = syllablesWas
            }
            local.undo()
        }
        println("KeyMarksEverywhere left out (${dropped.size}):")
        dropped.forEach { (it, short) -> println("  $it short ${"%.2f".format(short)} px") }
    }

    @Test
    @Uat("KB-67")
    @Config(qualifiers = "w393dp-h851dp-port-440dpi")
    fun noKeyDrawsTwoThingsOverEachOtherUpright() {
        each(upright)
        assertEquals("corner symbols left out", 0, dropped.size)
    }

    @Test
    @Uat("KB-67")
    @Config(qualifiers = "w851dp-h393dp-land-440dpi")
    fun noKeyDrawsTwoThingsOverEachOtherTurned() {
        each(turned)
        assertEquals("corner symbols left out", 0, dropped.size)
    }

    // a set way's mark is kept before a built-in symbol, so the symbol may give way to it where it would fit beside an icon
    private var userShortcuts = false

    private val names by lazy { KeyShortcutLooks.markTexts(FcitxApplication.getInstance()).values.toSet() }

    // every command's way drawn as its name: the built-in ones, and two long names where a key had none
    private fun commandsAsText() {
        userShortcuts = true
        var s = SwipeSlots.Default
        for (name in KeyShortcutPages.all.flatMap { it.names }) for (up in listOf(true, false)) {
            (s.resolve(name, up) as? SwipeSlot.Command)?.let { s = s.with(name, up, it.copy(asText = true)) }
        }
        s = s.with("full/q", false, SwipeSlot.Command(KeyCommand.ChooseInputMethod, asText = true))
            .with("full/w", false, SwipeSlot.Command(KeyCommand.SelectToStart, asText = true))
        prefs.set(AppPrefs.getInstance().internal.keySwipes, s.serialize())
    }

    @Test
    @Uat("KB-121")
    @Config(qualifiers = "w393dp-h851dp-port-440dpi")
    fun commandsDrawnAsTextOverNothingUpright() {
        commandsAsText()
        each(upright)
        assertTrue("corner symbols let go for names: ${dropped.size}, measured $LET_GO_FOR_NAMES", dropped.size <= LET_GO_FOR_NAMES)
    }

    @Test
    @Uat("KB-121")
    @Config(qualifiers = "w851dp-h393dp-land-440dpi")
    fun commandsDrawnAsTextOverNothingTurned() {
        commandsAsText()
        each(turned)
        assertEquals("corner symbols left out", 0, dropped.size)
    }

    // Not walked at a larger font size: the keys are sized in dp; as a third test here it took the full run's JVM past its 3 GB
}
