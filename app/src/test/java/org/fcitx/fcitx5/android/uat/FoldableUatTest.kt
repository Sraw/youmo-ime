/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.graphics.Rect
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
import org.fcitx.fcitx5.android.input.keyboard.OneHanded
import org.fcitx.fcitx5.android.input.keyboard.SplitDock
import org.fcitx.fcitx5.android.input.keyboard.WideSide
import org.fcitx.fcitx5.android.input.keyboard.WideSideKeyboard
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** An unfolded foldable upright (7.6 in, as the fold76 AVD): the side area beside the nine keys. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w673dp-h841dp-port-420dpi")
class FoldableUatTest {

    private var harness: KeyboardHarness? = null
    private val h: KeyboardHarness
        get() = harness ?: KeyboardHarness(im = KeyboardHarness.PINYIN, keyboards = KeyboardHarness.NINE_KEYS).also { harness = it }

    @get:Rule
    val prefs = PrefsRule()

    @After
    fun close() {
        harness?.close()
    }

    private fun side(): WideSideKeyboard? =
        KeyboardHarness.all(h.inputView).filterIsInstance<WideSideKeyboard>().firstOrNull { h.shown(it) }

    private fun sent() = h.api.calls.filter { it.startsWith("sendKey") && "up=false" in it }

    private fun board(): Rect = h.box(h.board)

    private val width get() = h.keyboard.width

    private val arrows get() = listOf(R.string.split_dock_move_left, R.string.split_dock_move_right).map(h.service::getString)

    private fun arrow() = KeyboardHarness.all(h.inputView).firstOrNull { h.shown(it) && it.contentDescription?.toString() in arrows }

    private fun sideKey(label: String) = h.keys(side()!!).first { it.label == label }

    @Test
    @Uat("LS-60")
    fun aPadBesideTheNineKeysTypesAsTheNumberPad() {
        prefs.set(ThemeManager.prefs.splitDock, SplitDock.Right)
        h.start()
        val pad = side() ?: error("no side area")
        assertEquals(WideSideKeyboard.PAD, pad.layout)
        val b = board()
        val p = h.box(pad)
        assertTrue("$p $b", p.left <= 2 && p.right < b.left)
        val a = h.box(arrow()!!)
        assertTrue("$a $p $b", a.left >= p.right && a.right <= b.left)
        h.tap(sideKey("7"))
        val fromSide = sent().last()
        h.tap(h.key("123"))
        h.tap(h.key("7"))
        assertEquals(fromSide, sent().last())
        h.captureBoard("FoldableUatTest/pad_right_pad", pad)
        h.captureBoard("FoldableUatTest/pad_right_nine")
    }

    @Test
    @Uat("LS-63")
    fun theSwapButtonMovesTheKeysAndThePadTogether() {
        prefs.set(ThemeManager.prefs.splitDock, SplitDock.Right)
        h.start()
        h.tap(arrow()!!)
        assertEquals(SplitDock.Left, ThemeManager.prefs.splitDock.getValue())
        val b = board()
        val p = h.box(side()!!)
        assertTrue("$p $b", b.left <= 2 && p.left > b.right && p.right >= width - 2)
    }

    @Test
    @Uat("LS-64")
    fun columnsCentreTheNineKeys() {
        prefs.set(ThemeManager.prefs.wideSide, WideSide.Columns)
        h.start()
        val c = side() ?: error("no columns")
        assertEquals(WideSideKeyboard.COLUMNS, c.layout)
        val b = board()
        val r = h.box(c)
        assertTrue("$r $b", r.left < b.left && r.right > b.right)
        assertTrue("$b", Math.abs((b.left + b.right) / 2 - width / 2) < width / 20)
        assertNull(arrow())
        val comma = h.keys(c).first { it.label == "，" || it.label == "," }
        assertTrue("${comma.bounds} $b", comma.bounds.right <= b.left)
        h.tap(comma)
        assertTrue(sent().toString(), sent().isNotEmpty())
        h.captureBoard("FoldableUatTest/columns", c)
    }

    @Test
    @Uat("LS-65", "LS-66")
    fun noneAndFullLeaveNoSideArea() {
        prefs.set(ThemeManager.prefs.wideSide, WideSide.None)
        h.start()
        assertNull(side())
        assertNotNull(arrow())
        h.close()
        harness = null
        prefs.set(ThemeManager.prefs.wideSide, WideSide.Pad)
        prefs.set(ThemeManager.prefs.splitDock, SplitDock.Full)
        h.start()
        assertNull(side())
    }

    @Test
    @Uat("LS-67")
    fun oneHandedOrFloatingHasNoSideArea() {
        prefs.setStyle(KeyboardStyle.ONE_HANDED, side = OneHanded.Right)
        h.start()
        assertNull(side())
        h.close()
        harness = null
        prefs.setStyle(KeyboardStyle.FLOATING)
        h.start()
        assertNull(side())
    }

    @Test
    @Uat("LS-60")
    fun panelsStayDockedWithoutAPad() {
        h.start()
        h.tap(h.key("123"))
        assertNull(side())
        assertNotNull(arrow())
    }

    @Test
    @Config(qualifiers = "w337dp-h841dp-port-420dpi")
    @Uat("LS-34")
    fun theOuterScreenHasNoSideArea() {
        h.start()
        assertNull(side())
    }

    @Test
    @Config(qualifiers = "w851dp-h393dp-land-440dpi")
    @Uat("LS-34")
    fun aPhoneOnItsSideSplitsWithoutASideArea() {
        h.start()
        assertNull(side())
    }

    @Test
    @Config(qualifiers = "w1280dp-h800dp-land-240dpi")
    @Uat("LS-72")
    fun aTabletTurnedIsLarge() {
        h.start()
        val pad = side() ?: error("no side area")
        assertTrue("${h.box(pad)} ${board()}", h.box(pad).right < board().left)
        h.captureBoard("FoldableUatTest/tablet_pad", pad)
    }
}
