/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard.canvas

import org.fcitx.fcitx5.android.scene.SceneConsts
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Rect
import android.view.View
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.keyboard.KeyActionListener
import org.fcitx.fcitx5.android.input.keyboard.KeyDef
import org.fcitx.fcitx5.android.input.keyboard.KeyboardCanvasViewTest
import org.fcitx.fcitx5.android.input.picker.PickerData
import org.fcitx.fcitx5.android.input.picker.PickerGridAdapter
import org.fcitx.fcitx5.android.input.picker.PickerGridView
import org.fcitx.fcitx5.android.input.picker.PickerPolicy
import org.fcitx.fcitx5.android.input.popup.PopupAction
import org.fcitx.fcitx5.android.input.popup.PopupActionListener
import org.fcitx.fcitx5.android.scene.Op
import org.fcitx.fcitx5.android.scene.layout.Text
import org.fcitx.fcitx5.android.scene.look.Insets
import org.fcitx.fcitx5.android.scene.look.KeyFill
import org.fcitx.fcitx5.android.scene.look.NineSlice
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import kotlin.math.abs
import kotlin.math.roundToInt

/** Every 颜文字 whole in its cell at 360 and 393 dp, an emoji centred, a reused cell's words and reading the new item's. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = KeyboardCanvasViewTest.PORTRAIT)
class PickerSceneCellTest {

    @get:Rule
    val prefs = PrefsRule()

    @Before
    fun canvasOn() {
        // 颜文字 is remembered as the panel last shown: put back after, so a later test's 表情 opens the emoji
        prefs.set(AppPrefs.getInstance().internal.lastPickerType, AppPrefs.getInstance().internal.lastPickerType.getValue())
    }

    private val measurer by lazy { AndroidTextMeasurer(SceneFonts(ThemeManager.shownLook(ThemeManager.activeTheme))) }

    private fun KeyboardHarness.emojiPanel() {
        tap(described(service.getString(R.string.a11y_key_emoji)))
        relayout()
        if (keys().none { it.label == ":-)" }) {
            tap(keys().first { it.description == service.getString(R.string.a11y_key_emoji) })
            relayout()
        }
    }

    private fun KeyboardHarness.emoticons() {
        emojiPanel()
        tap(key(":-)"))
        relayout()
    }

    private fun KeyboardHarness.grid() = KeyboardHarness.find<PickerGridView>(inputView)!!

    private fun KeyboardHarness.shownCells(): List<SceneKeyCell> =
        KeyboardHarness.all(grid()).filterIsInstance<SceneKeyCell>().filter(::shown).toList()

    private fun KeyboardHarness.scrolledTo(label: String): SceneKeyCell {
        repeat(60) {
            shownCells().firstOrNull { it.keyNode?.label == label }?.let { return it }
            grid().scrollBy(0, grid().height / 3)
            relayout()
        }
        error("no $label in the grid")
    }

    private fun ink(cell: SceneKeyCell): Pair<Double, Double> {
        val t = cell.keyNode!!.ops(false).filterIsInstance<Op.Text>().single()
        val m = measurer.measure(t.text, t.font, t.weight, t.size)
        return (t.x + m.ink.left * t.scaleX) to (t.x + m.ink.right * t.scaleX)
    }

    // outside the engine's room (the face less 2 dp a side) is cut off; half a px of rounding allowed
    private fun outside(cell: SceneKeyCell): String? {
        val (l, r) = ink(cell)
        val face = cell.keyNode!!.shape.bounds
        val inset = SceneConsts.number("engine/content.rs", "ROOM_H_DP") * cell.resources.displayMetrics.density
        val left = face.left + inset
        val right = face.right - inset
        return if (l < left - HALF_PX || r > right + HALF_PX) "${cell.keyNode?.label} ink $l..$r in $left..$right" else null
    }

    private fun everyEmoticonWhole(width: String) {
        RuntimeEnvironment.setQualifiers(width)
        // put back: a later test in this sandbox starts at the class's
        try {
            everyEmoticonWholeAt()
        } finally {
            RuntimeEnvironment.setQualifiers(KeyboardCanvasViewTest.PORTRAIT)
        }
    }

    private fun everyEmoticonWholeAt() {
        KeyboardHarness().start().use { h ->
            h.emoticons()
            val cell = h.shownCells().first()
            val base = cell.attrs
            val all = PickerData.Emoticon.flatMap { it.second.toList() }
            assertTrue(all.size > 200)
            val cut = all.mapNotNull { e ->
                cell.attrs = base.copy(label = Text.Literal(e), a11y = Text.Literal(e))
                outside(cell)
            }
            assertEquals(emptyList<String>(), cut)
        }
    }

    // a nine-slice theme: the grid's cells have no images, so they show the letters' colour as theme 3.0's did
    @Test
    fun aNineSliceThemesCellShowsTheKeyColour() {
        val light = TestThemes.PixelLight.look
        val slice = NineSlice("/nowhere/k.png", Insets(1, 1, 1, 1), 1)
        val framed = Theme.Custom(
            "framed", false, light.copy(keys = light.keys.copy(letter = light.keys.letter.copy(fill = KeyFill.Image(slice)))),
        )
        KeyboardHarness(framed).start().use { h ->
            h.tap(h.key("符"))
            h.relayout()
            val cell = h.shownCells().first()
            val face = cell.keyNode!!.ops(false).filterIsInstance<Op.NineSlice>().single()
            assertEquals(light.palette.keyBackgroundColor, face.fallback?.value)
            val b = Bitmap.createBitmap(cell.width, cell.height, Bitmap.Config.ARGB_8888)
            cell.draw(Canvas(b))
            val box = face.shape.bounds
            assertEquals(light.palette.keyBackgroundColor, b.getPixel(box.left.roundToInt() + 6, box.centerY.roundToInt()))
        }
    }

    @Test
    fun everyEmoticonWholeInItsCellAt360dp() = everyEmoticonWhole("+w360dp")

    @Test
    fun everyEmoticonWholeInItsCellAt393dp() = everyEmoticonWhole("+w393dp")

    // the long ones two cells wide, at the size the others have
    @Test
    @Uat("PAN-61")
    fun everyAddressPieceWholeAndNotShrunkAt360dp() {
        RuntimeEnvironment.setQualifiers("+w360dp")
        try {
            KeyboardHarness().start().use { h ->
                h.tap(h.key("符"))
                h.tap(KeyboardHarness.all(h.inputView).first { it is TextView && it.text == h.service.getString(R.string.picker_url) })
                h.relayout()
                for (piece in PickerData.Symbol.first { it.first.id == "url" }.second) {
                    val cell = h.scrolledTo(piece)
                    assertEquals(null, outside(cell))
                    assertEquals(piece, cell.contentDescription)
                    val text = cell.keyNode!!.ops(false).filterIsInstance<Op.Text>().single()
                    assertEquals(piece, 1.0, text.scaleX, 0.0)
                    val size = if (piece.length == 1) PANEL_DP else PANEL_DP * LONG
                    assertEquals(piece, size, text.size / cell.resources.displayMetrics.density, 0.1)
                }
                // from the top again: the rows full, no hole before a long one
                h.grid().scrollToPosition(0)
                h.relayout()
                val rows = h.shownCells().groupBy { h.box(it).top }.toSortedMap().values.take(3)
                assertEquals(
                    listOf("www. https:// http://", ".com .cn .com.cn .net", ".org .edu.cn .gov.cn .io"),
                    rows.map { r -> r.sortedBy { h.box(it).left }.joinToString(" ") { it.keyNode!!.label!! } },
                )
                val (www, https) = rows.first().sortedBy { h.box(it).left }
                assertEquals(2.0, https.width / www.width.toDouble(), 0.05)
            }
        } finally {
            RuntimeEnvironment.setQualifiers(KeyboardCanvasViewTest.PORTRAIT)
        }
    }

    @Test
    fun aLongEmoticonShownWholeAndReadAsItIs() = KeyboardHarness().start().use { h ->
        h.emoticons()
        val long = "(｡>﹏<｡)ﾉﾞ✧*。"
        val cell = h.scrolledTo(long)
        assertEquals(null, outside(cell))
        assertEquals(long, cell.contentDescription)
        h.tap(cell)
        assertEquals(long, h.field.text.toString())
    }

    @Test
    fun anEmojiCentredInItsCell() = KeyboardHarness().start().use { h ->
        h.emojiPanel()
        val cell = h.scrolledTo("😀")
        assertEquals(null, outside(cell))
        val (l, r) = ink(cell)
        assertTrue("${(l + r) / 2} in ${cell.width}", abs((l + r) / 2 - cell.width / 2.0) < 1.5)
        assertEquals("😀", cell.contentDescription)
    }

    @Test
    fun aReusedCellShowsAndReadsTheNewItem() = KeyboardHarness().start().use { h ->
        h.emoticons()
        val before = h.shownCells().associateWith { it.keyNode!!.label }
        repeat(4) {
            h.grid().scrollBy(0, h.grid().height)
            h.relayout()
        }
        val all = PickerData.Emoticon.flatMap { it.second.toList() }.toSet()
        val reused = h.shownCells().filter { it in before && it.keyNode!!.label != before[it] }
        assertTrue("no cell reused for another item", reused.isNotEmpty())
        for (c in reused) {
            val label = c.keyNode!!.label!!
            assertTrue(label, label in all)
            assertEquals(label, c.contentDescription)
        }
    }

    @Test
    fun aLongPressShowsThePopupOverTheFaceDrawn() {
        val actions = mutableListOf<PopupAction>()
        val grid = PickerGridView(RuntimeEnvironment.getApplication(), TestThemes.PixelDark, PickerGridView.Density.Medium)
        val policy = object : PickerPolicy {
            override fun filter(raw: String) = true
            override fun transform(raw: String) = raw
            override fun popup(raw: String): KeyDef.Popup.Keyboard = KeyDef.Popup.Keyboard.Explicit(arrayOf("a", "b"))
            override fun invalidateKey(): Any = 0
        }
        val adapter = PickerGridAdapter(
            grid, KeyActionListener { _, _ -> }, PopupActionListener { actions += it },
            listOf(PickerData.Category("a") to arrayOf("x")), "PickerSceneCellTest", bordered = true, policy = policy,
        ).apply { rebuild() }
        val holder = adapter.onCreateViewHolder(grid, adapter.getItemViewType(1))
        adapter.onBindViewHolder(holder, 1)
        val cell = holder.itemView as SceneKeyCell
        // in a parent: the listener says not handled, and the view then asks its parent for a context menu
        android.widget.FrameLayout(RuntimeEnvironment.getApplication()).addView(cell)
        cell.measure(View.MeasureSpec.makeMeasureSpec(W, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(H, View.MeasureSpec.EXACTLY))
        cell.layout(0, 0, W, H)
        cell.performLongClick()
        val face = cell.keyNode!!.ops(false).filterIsInstance<Op.Fill>().first().shape.bounds
        assertTrue("$face", face.left > 0 && face.right < W)
        val shown = actions.filterIsInstance<PopupAction.ShowKeyboardAction>().single()
        assertEquals(Rect(face.left.roundToInt(), 0, face.right.roundToInt(), H), shown.bounds)
    }

    companion object {
        private const val HALF_PX = 0.5
        private const val PANEL_DP = 24.0
        private const val LONG = 0.6
        private const val W = 121
        private const val H = 150
    }
}
