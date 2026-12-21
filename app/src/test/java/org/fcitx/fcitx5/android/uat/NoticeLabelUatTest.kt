/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.Rect
import android.view.View
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.data.theme.RasterPacks
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.floating.FloatingHandle
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
import org.fcitx.fcitx5.android.input.keyboard.OneHanded
import org.fcitx.fcitx5.android.input.learning.UndoChip
import org.fcitx.fcitx5.android.input.pet.PetView
import org.fcitx.fcitx5.android.input.preedit.CodeRowStyle
import org.fcitx.fcitx5.android.input.preedit.FloatingCodeStrip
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
import java.io.ByteArrayOutputStream

/** The input method's label, up for a second after a switch, with the notice above the keyboard shown. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class NoticeLabelUatTest {

    @get:Rule
    val prefs = PrefsRule()

    private var harness: KeyboardHarness? = null
    private val h: KeyboardHarness get() = harness!!

    @After
    fun close() {
        harness?.close()
        RasterPacks.putBack()
    }

    private fun open(theme: Theme = TestThemes.PixelLight) {
        harness?.close()
        if (ThemeManager.prefs.codeRow.getValue() != CodeRowStyle.Floating) prefs.set(ThemeManager.prefs.codeRow, CodeRowStyle.Floating)
        harness = KeyboardHarness(theme, codeRow = CodeRowStyle.Floating).also { it.start() }
        drawn()
    }

    private fun drawn() = repeat(2) {
        h.relayout()
        h.inputView.viewTreeObserver.dispatchOnPreDraw()
    }

    private fun strip(): FloatingCodeStrip = KeyboardHarness.find<FloatingCodeStrip>(h.inputView)!!

    private fun told(aux: String = "", code: String = "") {
        val panel = HostEvent.InputPanel(text(code), text(aux), FormattedText.Empty, code = code.isNotEmpty())
        h.api.inputPanelCached = panel
        h.emit(panel)
        h.idle()
        drawn()
    }

    private fun text(s: String) = if (s.isEmpty()) FormattedText.Empty else FormattedText(arrayOf(s), intArrayOf(0), -1)

    private fun label(): Rect? = Rect().takeIf { h.inputView.codeStripRegion(it) }

    private var undone = 0

    private fun say(words: String) {
        h.service.say(words, UndoChip.Undo({ undone++ }), ms = 10_000)
        h.advance(500)
    }

    private fun tapUndo() {
        val button = KeyboardHarness.all(h.notice()!!.contentView).first { it is TextView && it.text == h.service.getString(R.string.learning_undo) }
        button.performClick()
        h.advance(500)
    }

    /** The label comes and goes: the notice stays, the label off it and on the screen. Where the label was, and the notice. */
    private fun switched(words: String): Pair<Rect, Rect> {
        told()
        say(words)
        val notice = h.noticeBox()
        told(aux = "拼")
        h.advance(300)
        assertEquals("$words: the notice as the label comes", notice, h.noticeBox())
        val label = label() ?: error("$words: no label")
        assertFalse("$words: label $label on the notice $notice", Rect.intersects(label, notice))
        assertTrue("$words: $label on the screen", label.top >= 0 && label.left >= 0 && label.right <= h.inputView.width && label.bottom <= h.inputView.height)
        assertFalse("$words: label $label on the keys", Rect.intersects(label, h.box(h.board)))
        told()
        h.advance(300)
        assertEquals("$words: the notice as the label goes", notice, h.noticeBox())
        tapUndo()
        return label to notice
    }

    private fun alone(): Rect {
        told(aux = "拼")
        return label()!!.also { told() }
    }

    @Test
    @Uat("MN-05")
    fun theNoticeStaysAsTheLabelComesAndGoes() {
        for (theme in listOf(TestThemes.PixelLight, TestThemes.PixelDark)) {
            undone = 0
            open(theme)
            val usual = alone()
            assertEquals("no notice: on the keyboard's top", h.box(h.keyboard).top, usual.bottom)
            assertEquals("a short notice leaves it where it ever is", usual, switched(SHORT).first)
            val (label, notice) = switched(LONG)
            assertTrue("over a wide one: $label, $notice", label.bottom < notice.top)
            assertEquals("at the same end", usual.left, label.left)
            assertEquals(2, undone)
        }
    }

    @Test
    @Uat("MN-05")
    @Config(qualifiers = "w320dp-h640dp-port-320dpi")
    fun onANarrowScreen() {
        open()
        for (words in listOf(SHORT, LONG, LONG + LONG)) switched(words)
    }

    @Test
    @Uat("MN-05")
    fun oneHandedAndFloating() {
        for (side in OneHanded.entries) {
            prefs.setStyle(KeyboardStyle.ONE_HANDED, side = side)
            open()
            for (words in listOf(SHORT, LONG)) switched(words)
        }
        prefs.setStyle(KeyboardStyle.FLOATING)
        open()
        for (words in listOf(SHORT, LONG)) switched(words)
        // at the top both hang under it
        h.drag(KeyboardHarness.find<FloatingHandle>(h.inputView)!!, 0f, 0f)
        h.after(1000)
        val (label, notice) = switched(LONG)
        assertTrue("under the notice: $label, $notice", label.top > notice.bottom)
    }

    @Test
    @Uat("MN-05")
    @Config(qualifiers = "w851dp-h393dp-land-440dpi")
    fun inLandscape() {
        open()
        for (words in listOf(SHORT, LONG)) switched(words)
        prefs.setStyle(KeyboardStyle.FLOATING)
        open()
        for (words in listOf(SHORT, LONG)) switched(words)
    }

    @Test
    @Uat("MN-05")
    fun withThePetOnTheKeyboard() {
        prefs.set(ThemeManager.prefs.petAbove, true)
        RasterPacks.atOnce()
        val sheet = Bitmap.createBitmap(64, 64, Bitmap.Config.ARGB_8888).apply { eraseColor(Color.MAGENTA) }
        val png = ByteArrayOutputStream().also { sheet.compress(Bitmap.CompressFormat.PNG, 100, it) }.toByteArray()
        val pet = "<pet place=\"above\" size=\"56dp\"><state name=\"idle\" sheet=\"pet-idle.png\" frames=\"1\" fps=\"4\"/></pet>"
        val theme = RasterPacks.pack(pet, mapOf("pet-idle.png" to png))[0]
        ThemeManager.setNormalModeTheme(theme)
        open(theme)
        val at = h.box(KeyboardHarness.find<PetView>(h.inputView)!!)
        for (words in listOf(SHORT, LONG)) {
            val (label, _) = switched(words)
            assertFalse("$label on the pet $at", Rect.intersects(label, at))
        }
    }

    @Test
    @Uat("MN-05")
    fun aNoticeSaidWhileTheLabelIsUpGoesWhereItStays() {
        open()
        told(aux = "拼")
        say(LONG)
        val notice = h.noticeBox()
        // moved as the notice came, no frame of the keyboard's own asked for it
        val label = label()!!
        assertFalse("$label on $notice", Rect.intersects(label, notice))
        told()
        h.advance(300)
        assertEquals(notice, h.noticeBox())
    }

    @Test
    @Uat("MN-05")
    fun aNoticeOverTheCodeComesDownAsTheCodeGoes() {
        open()
        h.service.say(SHORT, steady = true, ms = 10_000)
        h.advance(500)
        val low = h.noticeBox()
        told(code = "ni hao a ni hao a ni hao a ni hao")
        h.advance(300)
        assertTrue("over the code", h.noticeBox().bottom <= label()!!.top)
        told(aux = "拼")
        h.advance(300)
        assertEquals(low, h.noticeBox())
        assertEquals(View.VISIBLE, strip().visibility)
    }

    // the docked code row is tall where the syllable strip shows, thin elsewhere: the keyboard's top moves with it
    @Test
    @Uat("PY-354")
    fun theNoticeStaysOnTheKeyboardAsTheCodeRowGrowsAndShrinks() {
        harness = KeyboardHarness(im = KeyboardHarness.ENGLISH, keyboards = ImKeyboards.Chosen(pinyin = ImKeyboard.KEYS14)).also { it.start() }
        drawn()
        say(SHORT)
        fun gapTo(im: InputMethodEntry): Pair<Int, Int> {
            h.emit(HostEvent.InputMethodChanged(im))
            h.advance(500)
            return h.box(h.keyboard).top.let { it to it - h.noticeBox().bottom }
        }
        val (thin, gap) = gapTo(KeyboardHarness.ENGLISH)
        val (tall, gapOverTall) = gapTo(KeyboardHarness.PINYIN)
        assertTrue("the row grew: $thin to $tall", tall < thin)
        assertEquals(gap, gapOverTall)
        assertEquals(thin to gap, gapTo(KeyboardHarness.ENGLISH))
    }

    private companion object {
        const val SHORT = "已删除"
        const val LONG = "记住了『汪小明同学』，成了你的词：五笔拼音 iije"
    }
}
