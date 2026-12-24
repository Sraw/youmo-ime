/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import kotlin.math.max
import kotlin.math.min
import kotlin.random.Random
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.reading.ReadingStyle
import org.fcitx.fcitx5.android.engine.runtime.KeyedKeyboards
import org.fcitx.fcitx5.android.input.bar.Calculation
import org.fcitx.fcitx5.android.input.bar.HideSwipe
import org.fcitx.fcitx5.android.input.bar.IdleUiPolicy.Display
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig.Place
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig.Room
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.input.keyboard.KeyGesture
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

/** bar_door.rs's doors; `parity/bar/` holds the row, the cut and the grid against the real views. */
class RustBarTest {
    @get:Rule
    val t = Told()

    private val random = Random(9)

    private fun one() = random.nextBoolean()

    // expanded_layout.rs' FilterBar codes and the bar's height through the door
    @Test
    fun theFilterBarByInputMethodAndItsHeight() {
        assertEquals(
            listOf(RustBar.FILTER_KINDS, RustBar.FILTER_KINDS, RustBar.FILTER_TONES, RustBar.FILTER_NONE),
            listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.WUBI, InputMethodCatalog.STROKE, InputMethodCatalog.ENGLISH).map(RustBar::filterBar),
        )
        assertEquals(80, RustBar.filterBarHeight(100))
        // Kotlin's own list, the guide's
        val ims = InputMethodCatalog.TABLES.keys + KeyedKeyboards.KEYED + listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.SHUANGPIN, InputMethodCatalog.STROKE, InputMethodCatalog.ENGLISH, "")
        assertEquals(ims.filter { RustBar.filterBar(it) == RustBar.FILTER_KINDS }, ims.filter(InputMethodCatalog::filtersByStrokes))
    }

    @Test
    fun anIconAsLargeAsAskedWithinItsSlotAndRow() {
        assertEquals(listOf(44, 55, 77), listOf(80.0, 100.0, 140.0).map { RustBar.iconSide(20, it, 110, 110, 2.75f) })
        assertEquals(listOf(24, 22), listOf(30 to 40, 40 to 28).map { (cell, row) -> RustBar.iconSide(20, 140.0, cell, row, 1f) })
    }

    @Test
    fun aButtonsTwoStatesTakeOneSizeFromTheSceneThatWins() {
        val rules = "key-sound-off\t\t140.0\nkey-sound\tlandscape\t80.0\nlock\tcompact landscape\t90.0"
        assertEquals(listOf(80.0, 80.0, 90.0, null), listOf("key-sound", "key-sound-off", "lock-open", "emoji").map { RustBar.iconPercent(it, rules) })
        assertEquals(140.0, RustBar.iconPercent("key-sound", rules.lineSequence().first()))
    }

    // toolbar.rs' reading_flipped and letter_board.rs' chaizi_key through the door
    @Test
    fun theCandidateReadingAndChaiziCommands() {
        assertEquals(listOf("Pinyin", "Zhuyin", "Off"), listOf("Off" to "", "Off" to "Zhuyin", "Zhuyin" to "").map { (now, last) -> RustBarRules.readingFlipped(now, last) })
        fun key(im: String, layout: ImKeyboards.Layout, groups: List<String>? = null, on: Boolean = true) = RustBarRules.chaiziKey(im, ImKeyboards.TypedWith(layout, null, groups), on)
        assertEquals('u'.code, key(InputMethodCatalog.PINYIN, ImKeyboards.Layout.TEXT))
        assertEquals('U'.code, key(InputMethodCatalog.SHUANGPIN, ImKeyboards.Layout.TEXT))
        assertTrue(key(InputMethodCatalog.PINYIN, ImKeyboards.Layout.PINYIN_NINE)!! > Char.MAX_VALUE.code)
        assertEquals(null, key(InputMethodCatalog.WUBI, ImKeyboards.Layout.TEXT))
        assertEquals(null, key(InputMethodCatalog.PINYIN, ImKeyboards.Layout.TEXT, on = false))
    }

    @Test
    fun theBarsMeasures() {
        for (sp in 14..28) {
            t += RustBar.paddingDp(sp)
            for (style in ReadingStyle.entries) for (percent in listOf(80.0, 92.5, 100.0, 140.0)) {
                t += RustBar.heightDp(sp, style, percent)
            }
        }
        assertEquals(listOf(8, 6), listOf(RustBar.columns(landscape = true), RustBar.columns(landscape = false)))
    }

    @Test
    fun theWordsShareTheBar() = repeat(RUNS) {
        val width = random.nextInt(100, 1500)
        val trailing = random.nextInt(1, 12)
        val english = random.nextInt(3) == 0
        val least = if (english) (if (random.nextInt(9) == 0) 0 else width) / 3 - trailing else 0
        if (english && least > 0) t += RustBar.englishSlot(width, trailing)
        val wanted = List(random.nextInt(1, 17)) { random.nextInt(1, if (random.nextInt(9) == 0) width + 99 else 200) }
        val total = listOf(-1, wanted.size, wanted.size + 5).random(random)
        val fills = random.nextInt(5) > 0
        // as the layout manager measures: up to the first past the bar
        var used = 0
        val measured = wanted.takeWhile { w -> (used <= width).also { used += max(w, least) + trailing } }
        val sizes = measured.toIntArray()
        val shown = RustBar.row(sizes, measured.size, wanted.size, total, width, trailing, least, english, fills)
        t += sizes.take(shown)
    }

    // bar_layout.rs' most_slot through the door: 候选栏最多显示几个词
    @Test
    fun aCapShowsAtMostSoManyWiderWords() {
        val sizes = IntArray(10) { 60 }
        assertEquals(4, RustBar.row(sizes, 10, 10, 10, 1000, 1, 0, english = false, fills = true, most = 4))
        assertEquals(List(4) { 249 }, sizes.take(4))
        assertEquals(10, RustBar.row(IntArray(10) { 60 }, 10, 10, 10, 1000, 1, 0, english = false, fills = true))
    }

    @Test
    fun aLongWordIsCut() = repeat(RUNS) {
        val word = List(random.nextInt(1, 30)) { LETTERS.random(random) }.joinToString("")
        val em = random.nextInt(5, 40) + random.nextFloat()
        val widths = object : RustBar.Word() {
            override fun start(end: Int) = if (end < 0) em else end * em
        }
        val bar = random.nextInt(0, 1500)
        val aside = random.nextInt(3) * em
        t += RustBar.cut(widths, word, bar, word.length * em, aside)
    }

    @Test
    fun whatMeasuringAWordThrowsIsThrown() {
        val widths = object : RustBar.Word() {
            override fun start(end: Int): Float = error("no font")
        }
        assertEquals("no font", runCatching { RustBar.cut(widths, "a".repeat(20), 100, 900f, 0f) }.exceptionOrNull()?.message)
    }

    @Test
    fun theExpandedPagesCells() = repeat(RUNS) {
        val columns = listOf(6, 8).random(random)
        val ems = List(random.nextInt(1, 60)) { if (one()) random.nextInt(0, 8) * 0.75f else random.nextFloat() * 15 }
        val found = mutableListOf<Int>()
        // a part at a time, as the page scrolls
        while (found.size < ems.size) {
            val until = min(ems.size, found.size + random.nextInt(1, 20))
            val part = ems.subList(found.size, min(ems.size, until + 1)).toFloatArray()
            val into = IntArray(part.size)
            RustBar.cells(columns, found.sum() % columns, part, part.size, until == ems.size, into)
            found += into.take(until - found.size)
        }
        t += found
    }

    @Test
    fun theBarsFacesTurn() {
        val told = mutableListOf<Any>()
        val face = RustBarState { told += it }
        val button = RustExpandButton { told += it }
        repeat(RUNS) {
            val empty = one()
            when (random.nextInt(7)) {
                0 -> face.preedit(empty)
                1 -> face.candidates(empty)
                2 -> face.panelOpened()
                3 -> face.windowClosed()
                4 -> button.updated(empty)
                5 -> button.attached()
                else -> button.detached(empty)
            }
            t += told
            told.clear()
        }
    }

    @Test
    fun theIdleBar() {
        val rust = RustIdleBar()
        var now = 1000L
        repeat(RUNS * 2) {
            now += random.nextInt(40_000)
            val on = one()
            val (a, b) = random.nextInt(4) to random.nextInt(4)
            val worked = Calculation.Worked("$a", "$b=", "$a")
            val told = when (random.nextInt(13)) {
                0, 1 -> rust.decide(on)
                2 -> rust.menuTapped(now)
                3 -> rust.swiped(now)
                4 -> rust.copied(on, now)
                5 -> rust.dropClip()
                6 -> rust.fieldStarted(on)
                7 -> rust.layoutSwitched(on)
                8 -> rust.askNumberRow(on)
                9 -> rust.inlineSuggestions(on)
                10 -> rust.offer(worked, a, reported = false)
                11 -> if (on) rust.dropCalculation() else rust.keyboardsRemade()
                else -> (if (on) a else b).let { rust.cursorMoved(a, it) }
            }
            t += told
            t += listOf(rust.wakeAt, rust.calculation, rust.offersNumberRow)
        }
    }

    private fun gesture() = KeyGesture.Event(
        KeyGesture.GestureType.entries.random(random), consumed = one(), x = random.nextFloat() * 300 - 100, y = random.nextFloat() * 300 - 100,
        countX = 0, countY = 0, totalX = random.nextInt(-9, 9), totalY = random.nextInt(-9, 9), cancelled = random.nextInt(5) == 0,
    )

    @Test
    fun theHideKeysSwipes() = repeat(RUNS) {
        val (e, offers, rtl) = Triple(gesture(), one(), one())
        val button = HideSwipe.Button(random.nextInt(50, 150), random.nextInt(50, 150), random.nextFloat() * 90, random.nextFloat() * 90)
        val rust = RustBarRules.hideSwipe(e, button, offers, rtl)
        t += rust.does
        t += floatArrayOf(rust.turn ?: -999f)
        t += RustBarRules.hides(e)
    }

    @Test
    fun theClipAndTheSum() = repeat(RUNS) {
        val clip = List(random.nextInt(0, 99)) { LETTERS.random(random) }.joinToString("")
        for (masked in listOf(true, false)) t += RustBarRules.clipPreview(clip, masked)
        val age = listOf(0L, 29_999, 30_000, 30_001).random(random)
        t += RustBarRules.clipRecent(5, 5 + age)
        val sum = List(random.nextInt(0, 9)) { SUM.random(random) }.joinToString("") + "="
        val (sensitive, notText) = (random.nextInt(9) == 0) to (random.nextInt(9) == 0)
        val chars = if (random.nextInt(4) == 0) sum.length else 64
        t += RustBarRules.calculation(sensitive, notText, chars, { sum }) { "" }
    }

    // what follows the cursor crosses, read only where a sum ends at it
    @Test
    fun aSumWithoutItsEqualsAndOneTheCursorIsInside() {
        fun sum(before: String, after: String?): Calculation.Worked? = RustBarRules.calculation(sensitive = false, notText = false, 64, { before }) { after }
        assertEquals(Calculation.Worked("6", "3+3", "=6"), sum("价格 3+3", ""))
        assertEquals(Calculation.Worked("6", "3+3", "=6"), sum("价格 3+3", null))
        assertEquals(Calculation.Worked("6", "3+3", "=6"), sum("3+3", "元5"))
        assertNull(sum("3+3", "5"))
        assertEquals(Calculation.Worked("6", "3+3=", "6"), sum("3+3=", "元"))
        assertNull(sum("3+3=", "5"))
        assertNull(RustBarRules.calculation(sensitive = false, notText = false, 64, { "3+" }) { error("read though no sum ends at the cursor") })
    }

    @Test
    fun theToolbar() = repeat(RUNS) {
        val tokens = ToolbarButton.entries.map { (if (one()) "-" else "") + it.key } + "|" + "gone"
        val stored = if (random.nextInt(9) == 0) "" else tokens.shuffled(random).take(random.nextInt(1, tokens.size)).joinToString(",")
        val situation = ToolbarConfig.Situation(one(), one(), one(), one(), one(), one(), one(), one(), one(), one())
        val layout = RustBarRules.toolbar(stored, situation)
        t += layout
        val (row, preferred, reserved) = Triple(listOf(0, random.nextInt(100, 1500)).random(random), random.nextInt(1, 150), random.nextInt(3))
        t += RustBarRules.slots(layout, row, preferred, reserved)
        val (im, capabilities) = listOf("pinyin", "keyboard-us").random(random) to (1L shl random.nextInt(40))
        t += RustBarRules.wordHintOffered(im, capabilities)
    }

    @Test
    @Uat("PR-05")
    fun aPasswordsDigitsOnABarWithNothingToOpen() {
        val nine = "undo,|,emoji,handwriting,voice,hide,|,theme,globe,redo,clipboard,cursor_move"
        val password = everywhere.copy(voice = false, numberRow = true)
        val s = RustBarRules.slots(RustBarRules.toolbar("$nine,+", password), 1000, 100)
        assertTrue(s.digits && s.moreOnly && ToolbarButton.NumberRow !in s.overflow)
        val full = RustBarRules.slots(RustBarRules.toolbar("$nine,+", password.copy(voice = true)), 1000, 100)
        assertTrue(!full.digits && full.overflow.first() == ToolbarButton.NumberRow)
        val old = RustBarRules.slots(RustBarRules.toolbar(nine, password.copy(voice = true)), 1000, 100)
        assertEquals("never arranged in 0.8.0: two between as ever", 12 to false, old.count to old.moreOnly)
        val moved = RustBarRules.toolbarMoved("undo,redo,cursor_move,|,emoji,handwriting,voice,hide,+", ToolbarButton.Theme, Place.Toolbar, Room(900, 100, menu = true, digits = true))!!
        assertEquals(listOf(ToolbarButton.Redo), moved.displaced)
    }

    @Test
    fun everyButtonIsOnThePageOnceWhereTheListHasIt() = repeat(RUNS) {
        val marks = listOf("", "-", "+", "!")
        val stored = (ToolbarButton.entries.map { marks.random(random) + it.key } + "|" + "|" + "gone").shuffled(random).take(random.nextInt(1, 40)).joinToString(",")
        val p = RustBarRules.toolbarPage(stored, Room(random.nextInt(300, 1500), 110, one()))
        val all = p.left + p.toolbar + p.pinned + p.overflow + p.panel + p.hidden
        assertEquals(stored, ToolbarButton.settable.sorted(), all.sorted())
        for (b in p.left + p.toolbar + p.pinned) assertTrue("$b in $stored", RustBarRules.toolbarShows(stored, b))
    }

    @Test
    @Uat("TB-87")
    fun theWordHintComesInHiddenOnABarArrangedBefore() {
        for (stored in listOf("undo,|,hide", "")) assertTrue(ToolbarButton.WordHint in RustBarRules.toolbarPage(stored, room).hidden)
    }

    @Test
    fun theMicrophoneIsOnTheBarWhereverItIsTicked() {
        assertTrue("the default bar has it at the right", RustBarRules.toolbarShows("", ToolbarButton.Voice))
        assertTrue("on the toolbar", RustBarRules.toolbarShows("voice,undo,|,hide", ToolbarButton.Voice))
        assertTrue("pinned left", RustBarRules.toolbarShows("undo,|,hide,|,voice", ToolbarButton.Voice))
        assertFalse("unticked", RustBarRules.toolbarShows("undo,|,emoji,-voice,hide", ToolbarButton.Voice))
        assertFalse("not in the list: put in hidden", RustBarRules.toolbarShows("undo,|,hide", ToolbarButton.Voice))
    }

    @Test
    @Uat("TB-372")
    fun aLongPressPinsAButtonWhereTheBarHasRoom() {
        val clipboard = ToolbarButton.Clipboard
        val menu = RustBarRules.toolbarMenu("", clipboard, room)!!
        assertEquals(Place.Toolbar, menu.here)
        assertEquals(listOf(Place.Left, Place.Right, Place.Toolbar, Place.Panel, Place.Hidden).map { it to true }, menu.places)
        val pinned = RustBarRules.toolbarMoved("", clipboard, Place.Left, room)!!.stored
        assertEquals(listOf(clipboard), RustBarRules.toolbar(pinned, everywhere).left)
        assertEquals(Place.Left, RustBarRules.toolbarMenu(pinned, clipboard, room)!!.here)
        val narrow = Room(480, 120, menu = true)
        val full = "undo,redo,|,emoji,handwriting,voice,hide,|,theme,globe,+"
        assertNull("no room on a narrow bar", RustBarRules.toolbarMoved(full, clipboard, Place.Left, narrow))
        assertEquals(false, RustBarRules.toolbarMenu(full, clipboard, narrow)!!.places.first().second)
        val two = RustBarRules.toolbarMenu("undo,|,emoji,handwriting,voice,hide,|,theme,+", clipboard, narrow)!!
        assertTrue("one slot free, two wanted", two.places.first().second && !two.places[2].second && two.twoFree)
        assertNotNull("the slot left", RustBarRules.toolbarMoved("undo,|,emoji,handwriting,voice,hide,|,theme", clipboard, Place.Left, narrow))
        assertNull(RustBarRules.toolbarMenu("", ToolbarButton.NumberRow, room))
        assertTrue("on the toolbar every button has the menu", RustBarRules.longPressIsMenu("globe,|,hide", ToolbarButton.Globe))
        assertFalse("🌐 pinned keeps its list of input methods", RustBarRules.longPressIsMenu("undo,|,globe", ToolbarButton.Globe))
    }

    @Test
    @Uat("TB-394")
    fun moreGoesToEitherSideOrAwayAndNotInItsOwnPanel() {
        val more = ToolbarButton.More
        assertEquals(listOf(Place.Left, Place.Right, Place.Toolbar, Place.Hidden).map { it to true }, RustBarRules.toolbarMenu("", more, room)!!.places)
        for (to in listOf(Place.Left, Place.Right, Place.Hidden)) {
            val stored = RustBarRules.toolbarMoved("", more, to, room, here = listOf(ToolbarButton.Undo))!!.stored
            val page = RustBarRules.toolbarPage(stored, room)
            assertEquals(to, listOf(Place.Left to page.left, Place.Right to page.pinned, Place.Hidden to page.hidden).single { more in it.second }.first)
        }
        val nothing = RustBarRules.toolbar("-undo,-redo,-cursor_move,-clipboard,-globe,|,hide,|,more", everywhere)
        val none = RustBarRules.slots(nothing, 1000, 100)
        assertTrue(none.moreOnly && !none.menu)
        assertEquals(emptyList<ToolbarButton>(), none.toolbar)
        val full = RustBarRules.toolbar("undo,redo,cursor_move,clipboard,globe,more,|,emoji,handwriting,voice,hide", everywhere)
        assertEquals("with no slot of its own it takes the last", more, RustBarRules.slots(full, 1000, 100).toolbar.last())
    }

    @Test
    @Uat("TB-396")
    fun evenlySpacedTheButtonsHaveTheirSpotsAndTheAddressesTheBar() {
        val spots = RustBarRules.spread(1080, 108, left = 1, right = 2)
        assertEquals(listOf(ToolbarConfig.Spot(0, 0, 297), ToolbarConfig.Spot(486, 297, 783), ToolbarConfig.Spot(972, 783, 1080)), spots)
        assertEquals(listOf(0, 670, 972), RustBarRules.spread(1080, 108, 1, 2, petStartPx = 476).map { it.at })
        assertEquals(listOf(0, 302, 972), RustBarRules.spread(1080, 108, 1, 2, petEndPx = 476).map { it.at })
        assertEquals(Place.Right to 1, RustBarRules.toolbarHeld("undo,|,emoji,hide", ToolbarButton.Undo, open = false, 0.5f, room.copy(menu = false), even = true))
        val bar = RustIdleBar()
        bar.evenly(true)
        bar.addresses(true)
        assertEquals(Display.Addresses, bar.decide(moreOnly = true))
        assertEquals(Display.Empty, bar.menuTapped(0))
        bar.evenly(false)
        bar.addresses(true)
        assertNull(bar.decide(moreOnly = true))
    }

    @Test
    @Uat("TB-390", "TB-391")
    fun aButtonGoesWhereItIsPutAndSaysWhoMadeWay() {
        val globe = RustBarRules.toolbarMoved("", ToolbarButton.Globe, Place.Toolbar, room, at = 0)!!
        assertEquals(listOf(ToolbarButton.Clipboard), globe.displaced)
        assertEquals(ToolbarButton.Globe, RustBarRules.toolbarPage(globe.stored, room).toolbar.first())
        assertEquals(Place.Toolbar to 2, RustBarRules.toolbarHeld("", ToolbarButton.Theme, open = true, 0.35f, room))
        val back = RustBarRules.toolbarStepped(globe.stored, ToolbarButton.Globe, right = true, room)!!.stored
        assertEquals(listOf(ToolbarButton.Undo, ToolbarButton.Globe), RustBarRules.toolbarPage(back, room).toolbar.take(2))
        assertNull(RustBarRules.toolbarStepped(globe.stored, ToolbarButton.Globe, right = false, room))
        val away = RustBarRules.toolbarMoved("", ToolbarButton.Theme, Place.Hidden, room)!!.stored
        assertTrue(ToolbarButton.Theme in RustBarRules.toolbarPage(away, room).hidden)
        assertFalse(ToolbarButton.Theme in RustBarRules.toolbar(away, everywhere).panel)
        assertTrue(ToolbarButton.Theme in RustBarRules.toolbar("", everywhere).panel)
    }

    @Test
    @Uat("TB-372")
    fun onlyAButtonTheKeyboardShowsNowMakesWay() {
        // eight slots: the arrow, ⌄ and ⋯ leave five, and 简繁 is not here
        val (stored, narrow) = "undo,redo,trad_simp,clipboard,cursor_move,-globe,|,hide" to Room(800, 100, menu = true)
        val here = listOf(ToolbarButton.Undo, ToolbarButton.Redo, ToolbarButton.Clipboard, ToolbarButton.CursorMove, ToolbarButton.Hide)
        fun put(button: ToolbarButton, here: List<ToolbarButton>) = RustBarRules.toolbarMoved(stored, button, Place.Left, narrow, here = here)!!.displaced
        assertEquals("the page has them all", listOf(ToolbarButton.CursorMove), put(ToolbarButton.Theme, emptyList()))
        assertEquals(emptyList<ToolbarButton>(), put(ToolbarButton.Theme, here))
        assertEquals(null, RustBarRules.toolbarMenu(stored + ",theme", ToolbarButton.CursorMove, Room(700, 100, menu = true))!!.here)
        assertEquals(Place.Toolbar, RustBarRules.toolbarMenu(stored, ToolbarButton.CursorMove, Room(700, 100, menu = true), here)!!.here)
    }

    @Test
    @Uat("TB-390")
    fun aButtonLetGoWhereItWasChangesNothing() {
        for (stored in listOf("", "undo,-redo,clipboard,|,hide")) {
            val still = RustBarRules.toolbarMoved(stored, ToolbarButton.Clipboard, Place.Toolbar, room, at = if (stored.isEmpty()) 3 else 1)!!
            assertEquals(stored to emptyList<ToolbarButton>(), still.stored to still.displaced)
        }
    }

    @Test
    @Uat("TB-373")
    fun aSwipeAcrossTheBarNotDownIt() {
        assertTrue(RustBarRules.swipedAcross(-90f, 20f, 60f))
        assertFalse("too short", RustBarRules.swipedAcross(50f, 0f, 60f))
        assertFalse("more down than across", RustBarRules.swipedAcross(90f, 60f, 60f))
    }

    @Test
    fun soundAndVibrationFlipWhatTheKeysDoNow() {
        assertEquals("Disabled", RustBarRules.feedbackFlipped("FollowingSystem", systemOn = true))
        assertEquals("Enabled", RustBarRules.feedbackFlipped("FollowingSystem", systemOn = false))
        assertEquals("Disabled", RustBarRules.feedbackFlipped("Enabled", systemOn = false))
        assertEquals("Enabled", RustBarRules.feedbackFlipped("Disabled", systemOn = true))
        assertTrue(RustBarRules.feedbackOn("FollowingSystem", systemOn = true))
        assertFalse(RustBarRules.feedbackOn("FollowingSystem", systemOn = false))
        assertTrue(RustBarRules.feedbackOn("Enabled", systemOn = false))
        assertFalse(RustBarRules.feedbackOn("Disabled", systemOn = true))
    }

    private companion object {
        val everywhere = ToolbarConfig.Situation(voice = true, tradSimp = true, oneHanded = true, keyboards = true)
        val room = Room(1080, 110, menu = true)
        const val RUNS = 4000
        val LETTERS = listOf("你", "好", "a", "W", "😀", "é", "，")
        val SUM = listOf("1", "2", "30", "4.5", "1,000", "+", "-", "×", "/", "(", ")", "%", "^", " ", "a")
    }
}
