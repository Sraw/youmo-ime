/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.input.UndoChipPlacement.Box
import org.fcitx.fcitx5.android.input.keys.ItemMark
import org.fcitx.fcitx5.android.input.popup.PopupEditor
import org.fcitx.fcitx5.android.input.popup.PopupFocus
import org.fcitx.fcitx5.android.input.popup.PopupLayout
import org.fcitx.fcitx5.android.input.popup.PopupOverrides
import org.fcitx.fcitx5.android.input.popup.PreviewLabel
import org.fcitx.fcitx5.android.input.scene.CanvasFrame
import org.fcitx.fcitx5.android.input.shortcut.EditMenuLayout
import org.fcitx.fcitx5.android.scene.theme.Argb
import org.fcitx.fcitx5.android.scene.Op
import org.fcitx.fcitx5.android.scene.Scene
import org.fcitx.fcitx5.android.scene.Shape
import org.fcitx.fcitx5.android.scene.TextShadow
import org.fcitx.fcitx5.android.scene.TextStroke
import org.junit.Test
import kotlin.math.min
import kotlin.math.roundToLong
import org.fcitx.fcitx5.android.scene.Box as Bounds

/**
 * The Rust board crate's golden files for a key's popups: where they go, what the finger picks, the preview's words, a list
 * as edited, how far what is drawn reaches. A Float
 * answered is written as its bits, a reach in 1024ths (hypot's last bit is each platform's own).
 * contract: read by lib/engine-rs/board/tests/popup_parity.rs, which has the same state and answers.
 */
class PopupParityTest : KeyParity(SEED, "panels") {

    @Test
    fun kotlinPopupsAsTheGoldenFilesSay() {
        check("popup-keys", ::keysCase, ::keys, cases = 4000)
        check("popup-menu", ::menuCase, ::menu, cases = 3000)
        check("popup-preview", { ints(-20..1100, 0..200, 0..600, 1..400, 1..120, 0..9, 0..1080, -10..250, 0..200, 0..200, 0..3) }, ::preview, cases = 2000)
        check("popup-labels", { listOf(items(ITEMS, 1), "${random.nextInt(0, 7)}", "${random.nextInt(4) / 3}") }, ::labels, cases = 1000)
        check("popup-words", ::wordsCase, ::words, cases = 4000)
        check("popup-editor", script(::editorLine), ::editor, cases = 8000)
        check("ink-extent", ::inkCase, ::ink, cases = 2000)
    }

    private fun bits(v: Float) = v.toRawBits().toUInt().toString(16)

    // the key near an edge of the keyboard as often as not; the keyboard not laid out now and then
    private fun boxes(): String {
        val width = pick(listOf(1080, 720, 2400, random.nextInt(300, 1200)))
        val left = random.nextInt(0, 3) * random.nextInt(0, 60)
        val key = random.nextInt(20, 260).coerceAtMost(width)
        val x = left + pick(listOf(0, width - key, random.nextInt(0, width - key + 1)))
        val y = random.nextInt(0, 700)
        val outer = if (random.nextInt(12) == 0) pick(listOf("0 0 0 0", "0 0 0 90", "5 9 80 9")) else "$left ${random.nextInt(0, 80)} ${left + width} 900"
        return "$outer $x $y ${x + key} ${y + random.nextInt(60, 180)}"
    }

    private fun outer(s: String) = s.split(' ').map(String::toInt).let { Box(it[0], it[1], it[2], it[3]) }

    private fun trigger(s: String) = s.split(' ').map(String::toInt).let { Box(it[4], it[5], it[6], it[7]) }

    // slides of a few keys, in quarters of a pixel
    private fun path(): String {
        val at = floatArrayOf(random.nextInt(-400, 1200) / 4f, random.nextInt(-200, 2400) / 4f)
        return List(random.nextInt(1, 12)) {
            at[it % 2] += random.nextInt(-360, 361) / 4f
            "${at[0]},${at[1]}"
        }.joinToString(" ")
    }

    private fun placed(p: PopupLayout.Placed, focus: PopupFocus, path: String): List<Any?> {
        val start = focus.focused
        return listOf(p.x, p.y, p.rows.joinToString("/") { it.joinToString(" ") }, p.startRow, p.column, p.first, start, path.split(' ').joinToString(" ") { to ->
            to.split(',').map(String::toFloat).let { focus.moveTo(it[0], it[1]) }.toString()
        })
    }

    private fun keysCase(): List<String> {
        val count = random.nextInt(1, 21)
        val split = pick(listOf(count, count, 1, random.nextInt(0, count + 1), count + 2))
        val inRow = if (split == 0 || random.nextInt(3) > 0) -1 else random.nextInt(0, minOf(split, count))
        return listOf(boxes()) + ints(60..160, 0..20) + listOf("$count", "$split", "$inRow", if (random.nextBoolean()) "-1" else "${random.nextInt(0, count)}") + ints(30..300) + path()
    }

    private fun keys(f: List<String>): List<Any?> {
        val n = listOf(0) + f.slice(1..7).map(String::toInt)
        val l = PopupLayout.Keys(outer(f[0]), trigger(f[0]), n[1], n[2], n[3], n[4], n[5])
        val p = l.place(l.room?.let { min(n[7], it / l.columns) } ?: n[7], n[6])
        return listOf(l.columns, l.room) + placed(p, l.focus(p), f[8])
    }

    private fun menuCase(): List<String> {
        val count = random.nextInt(1, 8)
        val start = if (random.nextInt(3) == 0) "-1" else "${random.nextInt(0, count)}"
        val at = if (start == "-1" || random.nextBoolean()) "-" else ints(-20..900, -100..700).joinToString(" ")
        return listOf(boxes()) + ints(40..260, 60..160) + "$count" + ints(60..180) + listOf(start, at, if (start == "-1") "0" else "${random.nextInt(2)}", path())
    }

    private fun menu(f: List<String>): List<Any?> {
        val at = if (f[6] == "-") null else f[6].split(' ').map(String::toInt).let { EditMenuLayout.Spot(it[0], it[1]) }
        val m = PopupLayout.Menu(outer(f[0]), trigger(f[0]), f[1].toInt(), f[2].toInt(), f[3].toInt(), f[4].toInt(), f[5].toInt().takeIf { it >= 0 }, at, f[7] == "1")
        val p = m.place()
        return placed(p, m.focus(p), f[8])
    }

    private fun preview(f: List<String>): List<Any?> {
        val n = f.map(String::toInt)
        val (left, top) = PopupLayout.previewAt(Box(n[0], n[2], n[0] + n[1], n[2] + 90), n[3], n[4], n[5], n[6])
        val moves = PopupLayout.previewMoves(n[7].toLong(), n[8].takeIf { n[10] and 1 == 1 }, n[9].takeIf { n[10] and 2 == 2 })
        return listOf(left, top, PopupLayout.previewLeft(n[7].toLong()).takeIf { it > 0 }, moves)
    }

    private fun items(from: List<String>, least: Int) = List(random.nextInt(least, 7)) { pick(from) }.joinToString(" ")

    private fun labels(f: List<String>): List<Any?> {
        val items = f[0].split(' ').toTypedArray()
        return listOf(PopupLayout.labels(items, f[1].toInt(), f[2] == "1") { "<$it>" }.joinToString(" "), items.joinToString(" ") { "${PopupLayout.typesAsKey(it)}" })
    }

    private fun wordsCase(): List<String> {
        val text = List(pick(listOf(1, 2, 4, 9, 30))) { pick(WORDS) }.joinToString("")
        return listOf(text) + ints(20..300, 30..60, 10..60, 0..20) + "${random.nextInt(8, 70) / 64f}"
    }

    // as wide as its units at the size, a part of it each
    private fun words(f: List<String>): List<Any?> {
        val n = f.slice(1..4).map(String::toFloat)
        val room = PreviewLabel.room(n[0], n[1], n[3])
        val fit = PreviewLabel.fit(f[0], n[1], n[2], room) { s, px -> s.length * px * f[5].toFloat() }
        return listOf(PreviewLabel.isWords(f[0]), bits(room), fit.text, bits(fit.size))
    }

    private var editor = PopupEditor(emptyList(), null)

    private fun mark(name: String) = ItemMark.entries.find { it.name == name }

    private fun editorLine() = when (random.nextInt(12)) {
        0 -> "list|${items(ITEMS, 0)}|${pick(ITEMS)}|${pick(ITEMS)}|${pick(MARKS)}|${random.nextInt(1, 9)}"
        1, 2 -> "tap|${random.nextInt(0, 9)}"
        3 -> "first"
        4 -> "left"
        5 -> "right"
        6 -> "move|${random.nextInt(0, 8)}|${random.nextInt(0, 8)}"
        7 -> "delete"
        8 -> "toggle|${pick(MARKS.drop(1))}"
        else -> "add|${pick(MARKS)}|${List(random.nextInt(0, 5)) { pick(ITEMS) + pick(SPACES) }.joinToString("")}"
    }

    private fun editor(f: List<String>): List<Any?> {
        val op = f[0].split('|')
        var said: Any? = ""
        when (op[0]) {
            "new" -> editor = PopupEditor(emptyList(), null)
            "list" -> editor = PopupEditor(op[1].split(' ').filter { it.isNotEmpty() }, op[2], mark(op[4])?.let { mapOf(op[3] to it) }.orEmpty(), op[5].toInt())
            "tap" -> editor.tap(op[1].toInt())
            "first" -> editor.makeFirst()
            "left" -> editor.moveLeft()
            "right" -> editor.moveRight()
            "move" -> editor.move(op[1].toInt(), op[2].toInt())
            "delete" -> editor.delete()
            "toggle" -> editor.toggle(mark(op[1])!!)
            "add" -> said = "${editor.add(op[2], mark(op[1]), KEYS)} ${PopupOverrides.tokens(op[2]).firstOrNull(PopupOverrides::rejects)}"
        }
        val can = listOf(editor.canMakeFirst, editor.canMoveLeft, editor.canMoveRight) + ItemMark.entries.map { editor.canMark(it, KEYS) }
        return listOf(said, editor.items.joinToString("|") { "$it ${editor.marks[it]}" }, editor.first, editor.selected, can.joinToString(" ") { if (it) "1" else "0" })
    }

    private fun quarters(of: IntRange) = "${of.random(random) / 4.0}"

    // kind, box, then what a text has more: rotation, spacing, stroke or blur, the shadow's
    private fun inkCase() = listOf(quarters(200..800), quarters(100..400), List(random.nextInt(0, 4)) {
        (listOf(pick(OPS)) + listOf(quarters(-40..400), quarters(-40..200), quarters(400..840), quarters(200..440)) + listOf(pick(listOf("0.0", "0.0", "90.0")), quarters(-2..4), quarters(0..60), quarters(-30..30), quarters(-30..30))).joinToString(" ")
    }.joinToString("|"))

    private fun op(s: String): Op {
        val p = s.split(' ')
        val v = p.drop(1).map(String::toDouble)
        val box = Bounds(v[0], v[1], v[2], v[3])
        val shape = Shape.Rect(box)
        val black = Argb(0)
        return when (p[0]) {
            "fill" -> Op.Fill(shape, black)
            "shadow" -> Op.Shadow(shape, v[6], black)
            "stroke" -> Op.Stroke(shape, v[6], black)
            "inner" -> Op.InnerShadow(shape, shape, box, v[6], black)
            "icon" -> Op.Icon("x", box, black, v[4])
            "sticker" -> Op.Sticker("x", box, 1.0, listOf(Op.Shadow(shape, v[6], black)))
            else -> Op.Text(
                "字a😀", v[0], v[1], "f", 400, v[6], black, 0.75, v[4], v[5],
                TextStroke(v[7], black).takeIf { p[0] == "stroked" }, TextShadow(v[7], v[8], 3.5, black).takeIf { p[0] == "shadowed" },
            )
        }
    }

    private fun ink(f: List<String>): List<Any?> {
        val ops = f[2].split('|').filter { it.isNotEmpty() }.map(::op)
        val (w, h) = f.take(2).map(String::toDouble)
        val e = CanvasFrame.extent(Bounds(0.0, 0.0, w, h), ops, 1.5)
        return listOf(e.left, e.top, e.right, e.bottom).map { (it * 1024).roundToLong() } + CanvasFrame.popupOutset(Scene(w, h, ops, emptyList(), emptyList())).joinToString(" ")
    }

    private companion object {
        const val SEED = 20261209
        val ITEMS = listOf("a", "B", "1", "é", "ß", "!", ".", "，", "¥", "½", "²", "字", "𠀀", "😀", "", "x", "Tab", "你好", "\$year", "x1", "--", "٣", "ⅷ", "abcdefghijklmnop", "abcdefghijklmnopq")
        val SPACES = listOf(" ", " ", "　", " ", "\n", "\r\n", "\r", "\t", "  ", "abcdefghijklmnopqrstuvwxyz ")
        val WORDS = listOf("a", "B", " ", "  ", "\n", "　", "字", "快速", "é", "é", "😀", "❤️", "🇨🇳", "👨‍👩‍👧", "👍🏽", "1", "。", "𠀀", "\u001C")
        val MARKS = listOf("-", "Variables", "AsIs")
        val KEYS = setOf(".", "!", "\$year", "Tab", "--")
        val OPS = listOf("fill", "shadow", "stroke", "inner", "icon", "sticker", "text", "stroked", "shadowed")
    }
}
