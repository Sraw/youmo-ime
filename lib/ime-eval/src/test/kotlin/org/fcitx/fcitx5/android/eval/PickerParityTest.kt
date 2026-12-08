/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.input.picker.EmojiSearchQuery
import org.fcitx.fcitx5.android.input.picker.EmojiTones
import org.fcitx.fcitx5.android.input.picker.PickerLongPress
import org.fcitx.fcitx5.android.input.picker.PickerSections
import org.fcitx.fcitx5.android.input.picker.RecentItems
import org.fcitx.fcitx5.android.input.picker.SymbolPanel
import org.junit.Test

/**
 * The Rust board crate's golden files for the emoji and symbol panels, and an emoji's skin tones by Java's emoji properties.
 * contract: read by lib/engine-rs/board/tests/picker_parity.rs, which has the same state and answers.
 */
class PickerParityTest : KeyParity(SEED, "panels") {

    @Test
    fun kotlinPickersAsTheGoldenFilesSay() {
        check("emoji-search", script { pick(listOf("type ni", "type h", "back 0", "back 0", "back 1", "clear", "clearAll", "restore")) }, ::search, cases = 2000)
        check("picker-sections", { listOf(List(random.nextInt(0, 6)) { "${random.nextInt(0, 4)}" }.joinToString(" "), "${random.nextInt(-3, 6).coerceAtLeast(-1)}") + ints(0..12) }, ::sections, cases = 500)
        check("picker-recent", script(::recentLine), ::recent, cases = 4000)
        check("symbol-panel", script(::panelLine), ::panel, cases = 2000)
        var symbol = 0
        check("picker-long-press", { listOf("${(' '.code + symbol++ % 160).toChar()}") }, { f -> listOf(PickerLongPress[f[0]]?.joinToString(" ")) }, cases = 160)
        check("emoji-tones", { listOf(emoji()) + ints(0..5, 1..9) }, ::tones, cases = 6000)
    }

    private var query = EmojiSearchQuery()

    private fun search(f: List<String>): List<Any?> {
        val op = f[0].split(' ')
        val said = when (op[0]) {
            "type" -> query.type(op[1])
            "back" -> query.backspace(op[1] == "1")
            "clearAll" -> query.clearAll()
            "restore" -> query.restore()
            else -> query.clear().let { "" }
        }
        return listOf(said, query.text)
    }

    private fun sections(f: List<String>): List<Any?> {
        val lists = f[0].split(' ').filter { it.isNotEmpty() }.mapIndexed { i, n -> List(n.toInt()) { "$i.$it" } }
        val s = PickerSections(lists, f[1].toInt().takeIf { it >= 0 })
        return listOf(s.rows.joinToString(" ") { if (it.header) "#${it.category}" else "${it.text}:${it.category}" }, lists.indices.joinToString(" ") { "${s.startOf(it)}" }, s.categoryAt(f[2].toInt()))
    }

    private var recentItems = RecentItems(3)

    private fun recentLine() = when (random.nextInt(12)) {
        0 -> "load ${random.nextInt(1, 6)} ${List(random.nextInt(0, 7)) { pick(SYMBOLS) }.joinToString("")} ${List(random.nextInt(0, 7)) { random.nextInt(0, 60) }.joinToString(",")}"
        1 -> "clear ${pick(listOf(0, random.nextInt(0, 60)))}"
        else -> "use ${pick(SYMBOLS)} ${random.nextInt(0, 60)} ${pick(listOf(0, 1, 1, 1))}"
    }

    private fun recent(f: List<String>): List<Any?> {
        val op = f[0].split(' ')
        val said: Any = when (op[0]) {
            "load" -> "".also { recentItems = RecentItems(op[1].toInt()).apply { load(op[2].map(Char::toString), op[3].split(',').filter { it.isNotEmpty() }.map(String::toLong)) } }
            "clear" -> recentItems.clearSince(op[1].toLong())
            "use" -> recentItems.use(op[1], op[2].toLong(), op[3] == "1")
            else -> "".also { recentItems = RecentItems(3) }
        }
        return listOf(said, recentItems.stored.zip(recentItems.storedTimes).joinToString(" ") { "${it.first}${it.second}" }, recentItems.shown(true).joinToString(""), recentItems.shown(false).size)
    }

    private var symbolPanel = SymbolPanel(5, 1)

    private fun panelLine() = pick(listOf("open 0", "open 1", "open 1", "select ${random.nextInt(0, 5)}", "made ${random.nextInt(0, 5)} ${random.nextInt(-3, 8)}"))

    private fun panel(f: List<String>): List<Any?> {
        val op = f[0].split(' ')
        when (op[0]) {
            "open" -> symbolPanel.open(op[1] == "1")
            "select" -> symbolPanel.select(op[1].toInt())
            "made" -> symbolPanel = SymbolPanel(5, op[1].toInt(), op[2].toInt().takeIf { it >= 0 })
            else -> symbolPanel = SymbolPanel(5, 1)
        }
        return listOf(symbolPanel.selected)
    }

    // each code point Java knows of the blocks with emoji, else a sequence
    private fun emoji(): String {
        if (random.nextInt(3) == 0) return List(random.nextInt(1, 6)) { pick(PARTS) }.joinToString("")
        if (random.nextInt(8) == 0) return pick(WHOLE)
        var at: Int
        do at = pick(listOf(0x2600..0x27BF, 0x1F300..0x1F64F, 0x1F680..0x1F6FF, 0x1F900..0x1FAFF)).random(random) while (!Character.isDefined(at))
        return String(Character.toChars(at)) + if (random.nextBoolean()) "️" else ""
    }

    // the platform's say made up: not one of so many
    private fun tones(f: List<String>): List<Any?> {
        val tones = EmojiTones(Character::isEmojiModifierBase, Character::isEmojiPresentation) { it.codePoints().sum() % f[2].toInt() != 1 }
        val tone = EmojiTones.TONES[f[1].toInt()]
        return listOf(tones.preferred(f[0], tone), tones.others(f[0], tone)?.joinToString(" "))
    }

    private companion object {
        const val SEED = 20261210
        val SYMBOLS = listOf("a", "b", "c", "。", "！", "x")
        val PARTS = listOf("☝", "✌", "🤝", "🧑", "👩", "❤", "💻", "‍", "‍", "️", "️", "🏽", "♂", "😀", "⛹")
        val WHOLE = listOf("🧑‍🤝‍🧑", "👩‍❤️‍👨", "👨‍👩‍👧", "👩‍🤝‍👨", "🕵️‍♂️", "☝️", "⛹️‍♀️", "🫱", "👍", "❤️")
    }
}
