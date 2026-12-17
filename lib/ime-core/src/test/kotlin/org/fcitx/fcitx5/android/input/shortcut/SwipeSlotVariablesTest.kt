/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.shortcut

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.phrase.TextVariables
import org.fcitx.fcitx5.android.input.keyboard.KeySwipe
import org.fcitx.fcitx5.android.input.scene.SceneMarks
import org.fcitx.fcitx5.android.scene.engine.MarkContent
import org.fcitx.fcitx5.android.scene.rules.KeyMarks
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.Calendar
import java.util.GregorianCalendar

// a swipe's text of variables: `vtext:`, the mark kept every way it goes
class SwipeSlotVariablesTest {
    private val now = GregorianCalendar(2026, Calendar.NOVEMBER, 14, 9, 5)

    // what Rust does of the few variables here
    private val fill = TextVariables.Fill { t, at ->
        t.replace("\${fullhour}", "%02d".format(at.get(Calendar.HOUR_OF_DAY))).replace("\$minute", "%02d".format(at.get(Calendar.MINUTE)))
            .replace("\$yaer", "").replace("\$\$", "\$")
    }
    private val vars = SwipeSlot.Text("\${fullhour}:\$minute", variables = true)

    // ticked, stored with variables only where they type it differently: `US$$5` is `US$5` with them
    @Test
    fun tickedIsStoredAsVtextWhereItTypesDifferently() {
        val slots = SwipeSlots.Default.with("full/q", false, SwipeSlot.Text.of("US\$\$5", ticked = true))
            .with("full/w", false, SwipeSlot.Text.of("US\$5", ticked = true))
            .with("full/e", false, SwipeSlot.Text.of("\$5", ticked = true))
            .with("full/r", false, SwipeSlot.Text.of("\$day", ticked = false))
        val lines = slots.serialize().lines()
        assertTrue(lines.toString(), "full/q.down\tvtext:US\$\$5" in lines)
        assertTrue(lines.toString(), "full/w.down\ttext:US\$5" in lines)
        assertTrue(lines.toString(), "full/e.down\ttext:\$5" in lines)
        assertTrue(lines.toString(), "full/r.down\ttext:\$day" in lines)
        assertEquals("US\$5", (slots.resolve("full/q", false).shortcut as KeyShortcut.Text).typed(now, fill))
    }

    @Test
    fun theMarkGoesBothWaysAndTellsTwoSlotsApart() {
        assertEquals(KeyShortcut.Text("\$day", variables = true), SwipeSlot.Text("\$day", variables = true).shortcut)
        assertEquals(SwipeSlot.Text("\$day", variables = true), SwipeSlot.of(KeyShortcut.Text("\$day", variables = true)))
        assertNotEquals(SwipeSlot.Text("x"), SwipeSlot.Text("x", variables = true))
        // set over one of the same text without: another slot, kept
        val plain = SwipeSlots.Default.with("full/q", false, SwipeSlot.Text("x"))
        assertEquals(SwipeSlot.Text("x", variables = true), plain.with("full/q", false, SwipeSlot.Text("x", variables = true)).resolve("full/q", false))
    }

    @Test
    @Uat("KB-372")
    fun typedAndDrawnFilledIn() {
        val s = vars.shortcut as KeyShortcut.Text
        assertEquals("09:05", s.typed(now, fill))
        assertEquals("\$minute", KeyShortcut.Text("\$minute").typed(now, fill))
        // run twice, each at its own time
        assertEquals("09:06", s.typed(GregorianCalendar(2026, Calendar.NOVEMBER, 14, 9, 6), fill))
        assertEquals(MarkContent.Text("09:05", "09…", MarkContent.Text.SIGN, named = true, shortest = "0…"), SceneMarks.content(s, fill) { now })
        assertNull(SceneMarks.content(KeyShortcut.Text("\$yaer", variables = true), fill) { now })
        // the clock asked of a text of variables alone, not of every mark made
        var asked = 0
        val counted = { asked++; now }
        SceneMarks.content(KeyShortcut.Text("\$minute"), fill, counted)
        SceneMarks.content(KeyShortcut.Command(KeyCommand.entries.first()), fill, counted)
        SceneMarks.content(s, fill, counted)
        assertEquals(1, asked)
        val marks = SceneMarks.settings(
            SwipeSlots.Default.with("full/q", false, vars), KeySwipe.Ways.Both, KeyMarks.At.SymbolDefault, KeyMarks.At.ShortcutDefault,
            charShortcuts = true, names = listOf("full/q"), now = { now }, fill = fill,
        )
        assertEquals(MarkContent.Text("09:05", "09…", MarkContent.Text.SIGN, named = true, shortest = "0…"), marks.shortcuts["full/q:down"])
    }

    // a board's marks made across a minute's turn show one time, the clock read once, none where no mark has variables
    @Test
    fun aBoardsMarksShowOneTime() {
        var asked = 0
        // each read a minute later than the one before
        val ticking = { GregorianCalendar(2026, Calendar.NOVEMBER, 14, 9, 5 + asked++) }
        fun marks(slots: SwipeSlots) = SceneMarks.settings(
            slots, KeySwipe.Ways.Both, KeyMarks.At.SymbolDefault, KeyMarks.At.ShortcutDefault,
            charShortcuts = true, names = listOf("full/q", "full/w"), now = ticking, fill = fill,
        )
        val minute = SwipeSlot.Text("\$minute", variables = true)
        val both = marks(SwipeSlots.Default.with("full/q", false, minute).with("full/w", false, minute))
        assertEquals(MarkContent.Text("05", "0…", MarkContent.Text.SIGN, named = true), both.shortcuts["full/q:down"])
        assertEquals(both.shortcuts["full/q:down"], both.shortcuts["full/w:down"])
        assertEquals(1, asked)
        marks(SwipeSlots.Default.with("full/q", false, SwipeSlot.Text("\$minute")))
        assertEquals("no mark of variables: the clock not read", 1, asked)
    }

    // 显示为 fills in as the text does: ticked for a label of variables alone, the key drawing the minute now
    @Test
    @Uat("KB-372")
    fun aLabelOfVariablesIsDrawnFilledIn() {
        val slot = SwipeSlot.Text.of("早上好", ticked = true, label = "\${fullhour}:\$minute")
        assertTrue(slot.variables)
        assertFalse(SwipeSlot.Text.of("早上好", ticked = true, label = "早").variables)
        assertEquals(MarkContent.Text("09:05", "09…", MarkContent.Text.SIGN, named = true, shortest = "0…"), SceneMarks.of(slot, emptyMap(), fill) { now })
        // a text of variables with a label of none: the clock is not read for the label
        val plainLabel = SwipeSlot.Text.of("\$minute", ticked = true, label = "分钟")
        assertEquals("分钟", (SceneMarks.of(plainLabel, emptyMap(), fill) { error("the clock asked") } as MarkContent.Text).text)
        val untickedLabel = SwipeSlot.Text.of("早上好", ticked = false, label = "\$minute")
        assertEquals("\$minute", (SceneMarks.of(untickedLabel, emptyMap(), fill) { now } as MarkContent.Text).text)
    }
}
