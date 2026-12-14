/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import kotlin.random.Random
import org.fcitx.fcitx5.android.engine.rs.ffi.use
import org.fcitx.fcitx5.android.input.UndoChipPlacement.Box
import org.fcitx.fcitx5.android.input.picker.EmojiSearchQuery
import org.fcitx.fcitx5.android.input.picker.EmojiTones
import org.fcitx.fcitx5.android.input.picker.PickerLongPress
import org.fcitx.fcitx5.android.input.picker.PickerSections
import org.fcitx.fcitx5.android.input.picker.RecentItems
import org.fcitx.fcitx5.android.input.picker.SymbolPanel
import org.fcitx.fcitx5.android.input.popup.PopupFocus
import org.fcitx.fcitx5.android.input.popup.PopupLayout
import org.fcitx.fcitx5.android.input.popup.PreviewLabel
import org.fcitx.fcitx5.android.input.shortcut.EditMenuLayout
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Test

/** popup_door.rs's doors beside Kotlin's classes, the oracle; the rules themselves are held by ime-eval's golden files. */
class RustPopupTest {
    private val random = Random(13)

    private fun one() = random.nextBoolean()

    private fun <T> orNull(of: () -> T): T? = if (random.nextInt(4) == 0) null else of()

    private fun trigger() = random.nextInt(900).let { x -> random.nextInt(60, 900).let { y -> Box(x, y, x + random.nextInt(40, 200), y + random.nextInt(60, 180)) } }

    private fun outer() = if (random.nextInt(8) == 0) Box(0, 0, 0, 0) else Box(0, random.nextInt(50), 1080, 1200)

    private fun same(kotlin: PopupLayout.Placed, focus: PopupFocus, rust: RustPlaced) {
        assertEquals(listOf(kotlin.x, kotlin.y, kotlin.column, kotlin.first), listOf(rust.x, rust.y, rust.column, rust.first))
        assertEquals(kotlin.rows.map { it.toList() }, rust.rows.map { it.toList() })
        var (x, y) = random.nextInt(200).toFloat() to random.nextInt(200).toFloat()
        repeat(12) {
            assertEquals(focus.moveTo(x, y), rust.moveTo(x, y))
            x += random.nextInt(-90, 91) / 2f
            y += random.nextInt(-60, 61) / 2f
        }
    }

    @Test
    fun theKeysOfALongPressAreKotlins() = repeat(RUNS) {
        val (outer, trigger, count) = Triple(outer(), trigger(), random.nextInt(1, 18))
        val (split, inRow, lift) = Triple(random.nextInt(1, count + 1), if (one()) -1 else 0, random.nextInt(20))
        val own = if (inRow < 0) -1 else random.nextInt(split)
        val (kotlin, rust) = PopupLayout.Keys(outer, trigger, 130, lift, count, split, own) to RustPopupKeys(outer, trigger, 130, lift, count, split, own)
        assertEquals(kotlin.columns to kotlin.room, rust.columns to rust.room)
        // no wider than the room they share, as the engine sizes them
        val (width, opensOn) = minOf(random.nextInt(60, 160), 1080 / kotlin.columns) to random.nextInt(-1, count)
        val placed = kotlin.place(width, opensOn)
        same(placed, kotlin.focus(placed), rust.place(width, opensOn))
    }

    @Test
    fun aMenuIsKotlins() = repeat(RUNS) {
        val (outer, trigger, count) = Triple(outer(), trigger(), random.nextInt(1, 9))
        val start = orNull { random.nextInt(count) }
        val at = if (start == null) null else orNull { EditMenuLayout.Spot(random.nextInt(300), random.nextInt(300)) }
        val down = start != null && one()
        val kotlin = PopupLayout.Menu(outer, trigger, 120, 110, count, 9, start, at, down)
        val placed = kotlin.place()
        same(placed, kotlin.focus(placed), RustPopupMenu.place(outer, trigger, 120, 110, count, 9, start, at, down))
    }

    @Test
    fun thePreviewIsKotlins() = repeat(RUNS) {
        val (key, width, height) = Triple(trigger(), random.nextInt(60, 400), random.nextInt(60, 200))
        val (gap, keyboard) = random.nextInt(20) to listOf(0, 200, 1080).random(random)
        val at = RustPreview.at(key.left, key.right, key.bottom, width, height, gap, keyboard)
        assertEquals(PopupLayout.previewAt(key, width, height, gap, keyboard), RustPreview.left(at) to RustPreview.top(at))
        val since = random.nextLong(0, 260)
        assertEquals(PopupLayout.previewLeft(since).coerceAtLeast(0), RustPreview.stays(since))
        val (appear, going) = orNull { random.nextInt(250) } to orNull { random.nextInt(250) }
        assertEquals(PopupLayout.previewMoves(since, appear, going), RustPreview.moves(since, appear, going))
    }

    @Test
    fun itsWordsAreKotlins() {
        val labels = listOf("a", "❤️", "👨‍👩‍👧", "快速输入", "恢复刚清除的", " a  b\n c ", "", "长".repeat(39) + "👨‍👩‍👧 了", "x".repeat(40) + "  ")
        for (label in labels) repeat(40) {
            assertEquals(label, PreviewLabel.isWords(label), RustPreview.isWords(label))
            val (size, least, width) = Triple(random.nextInt(20, 60).toFloat(), random.nextInt(8, 20).toFloat(), random.nextInt(10, 400).toFloat())
            val (asked, told) = List(2) { ArrayList<Pair<String, Float>>() }
            fun measure(of: MutableList<Pair<String, Float>>) = { s: String, px: Float -> (s.length * px * 0.9f).also { of += s to px } }
            val fit = PreviewLabel.fit(label, size, least, PreviewLabel.room(width, size, 4f), measure(asked))
            assertEquals(label, fit, RustPreview.fit(label, size, least, width, 4f, measure(told)))
            assertEquals(asked, told)
        }
    }

    @Test
    fun itsItemsAreKotlins() {
        val items = arrayOf("a", ",", "1", "。", "Tab", "👍", "é", "", "٣", "第一")
        for (from in listOf(0, 3, items.size)) for (asIs in listOf(true, false)) {
            assertArrayEquals(PopupLayout.labels(items, from, asIs) { "<$it>" }, RustPopupItems.labels(items, from, asIs) { "<$it>" })
        }
        for (i in items) assertEquals(i, PopupLayout.typesAsKey(i), RustPopupItems.typesAsKey(i))
    }

    @Test
    fun theSearchIsKotlins() {
        val (kotlin, rust) = EmojiSearchQuery() to RustSearchQuery()
        repeat(RUNS * 2) {
            val repeats = one()
            val (said, told) = when (random.nextInt(7)) {
                0, 1 -> kotlin.type("ni") to rust.type("ni")
                2, 3 -> kotlin.backspace(repeats) to rust.backspace(repeats)
                4 -> kotlin.clearAll() to rust.clearAll()
                5 -> kotlin.restore() to rust.restore()
                else -> if (random.nextInt(4) == 0) kotlin.clear() to rust.clear() else null to null
            }
            assertEquals(said, told)
            assertEquals(kotlin.text, rust.text)
        }
    }

    @Test
    fun theCategoriesAreKotlins() = repeat(RUNS) {
        val lists = List(random.nextInt(6)) { c -> List(random.nextInt(4)) { "$c$it" } }
        val only = if (lists.isEmpty()) null else orNull { random.nextInt(lists.size) }
        val (kotlin, rust) = PickerSections(lists, only) to RustPickerSections(lists, only)
        fun rows(of: List<PickerSections.Row>) = of.map { Triple(it.text, it.category, it.header) }
        assertEquals(rows(kotlin.rows), rows(rust.rows))
        assertEquals(lists.indices.map(kotlin::startOf), lists.indices.map(rust::startOf))
        for (at in -1..kotlin.rows.size) assertEquals(kotlin.categoryAt(at), rust.categoryAt(at))
    }

    @Test(timeout = 10_000)
    fun aPreviewOfNoSizeEnds() {
        assertEquals("…", RustPreview.fit("快速输入", Float.NaN, Float.NaN, 40f, 2f) { _, size -> size }.text)
    }

    @Test
    fun theRecentlyUsedAreKotlins() = repeat(RUNS / 4) {
        val (kotlin, rust) = random.nextInt(1, 6).let { RecentItems(it) to RustRecentItems(it) }
        repeat(20) { step ->
            val (text, at, habits) = Triple(listOf("😀", "、", "👍🏽", "~").random(random), random.nextLong(99), random.nextInt(4) != 0)
            val (said, told) = when (if (step == 0) 0 else random.nextInt(6)) {
                0 -> List(random.nextInt(7)) { "$it" }.let { s -> s.map { random.nextLong(99) }.drop(random.nextInt(2)).let { t -> kotlin.load(s, t) to rust.load(s, t) } }
                1 -> kotlin.clearSince(at) to rust.clearSince(at)
                else -> kotlin.use(text, at, habits) to rust.use(text, at, habits)
            }
            assertEquals(said, told)
            assertEquals(listOf(kotlin.stored, kotlin.storedTimes, kotlin.shown(habits)), listOf(rust.stored, rust.storedTimes, rust.shown(habits)))
        }
    }

    @Test
    fun theSymbolPanelIsKotlins() = repeat(RUNS) {
        val remembered = orNull { random.nextInt(-1, 8) }
        val (kotlin, rust) = SymbolPanel(6, 2, remembered) to RustSymbolPanel(6, 2, remembered)
        repeat(6) {
            assertEquals(kotlin.selected, rust.selected)
            val (category, empty) = random.nextInt(6) to one()
            assertEquals(kotlin.shows(category, empty), rust.shows(category, empty))
            if (one()) kotlin.open(empty).also { rust.open(empty) } else kotlin.select(category).also { rust.select(category) }
        }
        assertEquals(kotlin.selected, rust.selected)
    }

    @Test
    fun theirLongPressesAreKotlins() {
        for (c in ' '..'~') assertArrayEquals(PickerLongPress["$c"], RustPickerPopups.symbol("$c"))
        assertArrayEquals(PickerLongPress["°"], RustPickerPopups.symbol("°"))
        // as the platform's own tables say of these
        val kotlin = { valid: (String) -> Boolean -> EmojiTones({ it in BASES }, { it != 0x261D }, valid) }
        for (emoji in listOf("👍", "☝️", "😀", "🧑‍🤝‍🧑", "👩‍👦", "👨‍👩‍👧", "a")) for (tone in EmojiTones.TONES.indices) {
            val valid = { e: String -> !e.contains("🏿") }
            assertEquals(emoji, kotlin(valid).preferred(emoji, EmojiTones.TONES[tone]), RustPickerPopups.preferredTone(emoji, tone, valid))
            assertArrayEquals(emoji, kotlin(valid).others(emoji, EmojiTones.TONES[tone]), RustPickerPopups.otherTones(emoji, tone, valid))
        }
    }

    private companion object {
        const val RUNS = 400

        // 👍 ☝ 🧑 🤝 👩 👨 👦 👧
        val BASES = setOf(0x1F44D, 0x261D, 0x1F9D1, 0x1F91D, 0x1F469, 0x1F468, 0x1F466, 0x1F467)
    }
}
