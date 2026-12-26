/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import kotlin.random.Random
import org.fcitx.fcitx5.android.engine.rs.ffi.use
import org.fcitx.fcitx5.android.input.UndoChipPlacement.Box
import org.fcitx.fcitx5.android.input.motion.Motion
import org.fcitx.fcitx5.android.input.picker.PickerSections
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.EditMenuLayout
import org.fcitx.fcitx5.android.scene.engine.PopupMotion
import org.fcitx.fcitx5.android.scene.theme.Appear
import org.fcitx.fcitx5.android.scene.theme.Transition
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test

/** popup_door.rs's doors; the rules themselves are held by the golden files of their crates' own tests. */
class RustPopupTest {
    @get:Rule
    val t = Told()

    private val random = Random(13)

    private fun one() = random.nextBoolean()

    private fun <T> orNull(of: () -> T): T? = if (random.nextInt(4) == 0) null else of()

    private fun trigger() = random.nextInt(900).let { x -> random.nextInt(60, 900).let { y -> Box(x, y, x + random.nextInt(40, 200), y + random.nextInt(60, 180)) } }

    private fun outer() = if (random.nextInt(8) == 0) Box(0, 0, 0, 0) else Box(0, random.nextInt(50), 1080, 1200)

    private fun tell(rust: RustPlaced) {
        t += listOf(rust.x, rust.y, rust.column, rust.first)
        t += rust.rows.map { it.toList() }
        var (x, y) = random.nextInt(200).toFloat() to random.nextInt(200).toFloat()
        repeat(12) {
            t += rust.moveTo(x, y)
            x += random.nextInt(-90, 91) / 2f
            y += random.nextInt(-60, 61) / 2f
        }
    }

    @Test
    fun theKeysOfALongPress() = repeat(RUNS) {
        val (outer, trigger, count) = Triple(outer(), trigger(), random.nextInt(1, 18))
        val (split, inRow, lift) = Triple(random.nextInt(1, count + 1), if (one()) -1 else 0, random.nextInt(20))
        val own = if (inRow < 0) -1 else random.nextInt(split)
        val rust = RustPopupKeys(outer, trigger, 130, lift, count, split, own)
        t += rust.columns to rust.room
        // no wider than the room they share, as the engine sizes them
        val (width, opensOn) = minOf(random.nextInt(60, 160), 1080 / rust.columns) to random.nextInt(-1, count)
        tell(rust.place(width, opensOn))
    }

    @Test
    fun aMenu() = repeat(RUNS) {
        val (outer, trigger, count) = Triple(outer(), trigger(), random.nextInt(1, 9))
        val start = orNull { random.nextInt(count) }
        val at = if (start == null) null else orNull { EditMenuLayout.Spot(random.nextInt(300), random.nextInt(300)) }
        val down = start != null && one()
        tell(RustPopupMenu.place(outer, trigger, 120, 110, count, 9, start, at, down))
    }

    @Test
    fun thePreview() = repeat(RUNS) {
        val (key, width, height) = Triple(trigger(), random.nextInt(60, 400), random.nextInt(60, 200))
        val (gap, keyboard) = random.nextInt(20) to listOf(0, 200, 1080).random(random)
        val at = RustPreview.at(key.left, key.right, key.bottom, width, height, gap, keyboard)
        t += RustPreview.left(at) to RustPreview.top(at)
        val since = random.nextLong(0, 260)
        t += RustPreview.stays(since)
        val (appear, going) = orNull { random.nextInt(250) } to orNull { random.nextInt(250) }
        val motion = PopupMotion(appear?.let { Appear("fade", it) }, going?.let { Transition(it, "ease") })
        val moves = RustPopupMotion.shown("preview", motion, since, Motion.Settings.DEFAULT)
        t += moves.coming != null || moves.going != null || appear == null && going == null
    }

    @Test
    fun howItComesAndGoes() {
        val motion = PopupMotion(Appear("rise", 150), Transition(90, "ease-in"))
        val moves = RustPopupMotion.shown("preview", motion, 150, Motion.Settings.DEFAULT)
        moves.coming!!.let {
            assertEquals(listOf(150L, 1f, 12f), listOf(it.ms, it.scale, it.riseDp))
            assertEquals(listOf(0.05f, 0.7f, 0.1f, 1f), it.curve.toList())
        }
        moves.going!!.let { assertEquals(90L to listOf(0.42f, 0f, 1f, 1f), it.ms to it.curve.toList()) }
        val own = RustPopupMotion.shown("popup", null, 0, Motion.Settings.DEFAULT)
        assertEquals(listOf(100L, 0.9f, null), listOf(own.coming?.ms, own.coming?.scale, own.going))
        assertEquals(null, RustPopupMotion.shown("menu", null, 0, Motion.Settings(1f, true)).coming)
    }

    @Test
    fun itsWords() {
        val labels = listOf("a", "❤️", "👨‍👩‍👧", "快速输入", "恢复刚清除的", " a  b\n c ", "", "长".repeat(39) + "👨‍👩‍👧 了", "x".repeat(40) + "  ")
        for (label in labels) repeat(40) {
            t += RustPreview.isWords(label)
            val (size, least, width) = Triple(random.nextInt(20, 60).toFloat(), random.nextInt(8, 20).toFloat(), random.nextInt(10, 400).toFloat())
            val told = ArrayList<Pair<String, Float>>()
            fun measure(of: MutableList<Pair<String, Float>>) = { s: String, px: Float -> (s.length * px * 0.9f).also { of += s to px } }
            t += RustPreview.fit(label, size, least, width, 4f, measure(told))
            t += told
        }
    }

    @Test
    fun itsItems() {
        val items = arrayOf("a", ",", "1", "。", "Tab", "👍", "é", "", "٣", "第一")
        for (from in listOf(0, 3, items.size)) for (asIs in listOf(true, false)) {
            t += RustPopupItems.labels(items, from, asIs) { "<$it>" }
        }
        for (i in items) t += RustPopupItems.typesAsKey(i)
    }

    @Test
    fun theSearch() {
        val rust = RustSearchQuery()
        repeat(RUNS * 2) {
            val repeats = one()
            val told = when (random.nextInt(7)) {
                0, 1 -> rust.type("ni")
                2, 3 -> rust.backspace(repeats)
                4 -> rust.command(KeyCommand.Clear)
                5 -> rust.command(KeyCommand.Restore)
                else -> if (random.nextInt(4) == 0) rust.clear() else null
            }
            t += told
            t += rust.text
        }
    }

    @Test
    fun theCategories() = repeat(RUNS) {
        val lists = List(random.nextInt(6)) { c -> List(random.nextInt(4)) { "$c$it" } }
        val only = if (lists.isEmpty()) null else orNull { random.nextInt(lists.size) }
        val rust = RustPickerSections(lists, only)
        fun rows(of: List<PickerSections.Row>) = of.map { Triple(it.text, it.category, it.header) }
        t += rows(rust.rows)
        t += lists.indices.map(rust::startOf)
        for (at in -1..rust.rows.size) t += rust.categoryAt(at)
    }

    @Test(timeout = 10_000)
    fun aPreviewOfNoSizeEnds() {
        assertEquals("…", RustPreview.fit("快速输入", Float.NaN, Float.NaN, 40f, 2f) { _, size -> size }.text)
    }

    @Test
    fun theRecentlyUsed() = repeat(RUNS / 4) {
        val rust = random.nextInt(1, 6).let { RustRecentItems(it) }
        repeat(20) { step ->
            val (text, at, habits) = Triple(listOf("😀", "、", "👍🏽", "~").random(random), random.nextLong(99), random.nextInt(4) != 0)
            val told = when (if (step == 0) 0 else random.nextInt(6)) {
                0 -> List(random.nextInt(7)) { "$it" }.let { s -> s.map { random.nextLong(99) }.drop(random.nextInt(2)).let { t -> rust.load(s, t) } }
                1 -> rust.clearSince(at)
                else -> rust.use(text, at, habits)
            }
            t += told
            t += listOf(rust.stored, rust.storedTimes, rust.shown(habits))
        }
    }

    @Test
    fun theSymbolPanel() = repeat(RUNS) {
        val remembered = orNull { random.nextInt(-1, 8) }
        val rust = RustSymbolPanel(6, 2, remembered)
        repeat(6) {
            t += rust.selected
            val (category, empty) = random.nextInt(6) to one()
            t += rust.shows(category, empty)
            if (one()) rust.open(empty) else rust.select(category)
        }
        t += rust.selected
    }

    @Test
    fun theirLongPresses() {
        for (c in ' '..'~') t += RustPickerPopups.symbol("$c")
        t += RustPickerPopups.symbol("°")
        // as the platform's own tables say of these
        for (emoji in listOf("👍", "☝️", "😀", "🧑‍🤝‍🧑", "👩‍👦", "👨‍👩‍👧", "a")) for (tone in 0 until TONES) {
            val valid = { e: String -> !e.contains("🏿") }
            t += RustPickerPopups.preferredTone(emoji, tone, valid)
            t += RustPickerPopups.otherTones(emoji, tone, valid)
        }
    }

    private companion object {
        const val RUNS = 400

        // none and the five
        const val TONES = 6

        // 👍 ☝ 🧑 🤝 👩 👨 👦 👧
        val BASES = setOf(0x1F44D, 0x261D, 0x1F9D1, 0x1F91D, 0x1F469, 0x1F468, 0x1F466, 0x1F467)
    }
}
