/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.board

import org.fcitx.fcitx5.android.input.board.BoardDump.Action
import org.fcitx.fcitx5.android.input.board.BoardDump.Box
import org.fcitx.fcitx5.android.input.board.BoardDump.Companion.MAJOR
import org.fcitx.fcitx5.android.input.board.BoardDump.Companion.MINOR
import org.fcitx.fcitx5.android.input.board.BoardDump.Display
import org.fcitx.fcitx5.android.input.board.BoardDump.Field
import org.fcitx.fcitx5.android.input.board.BoardDump.KeySpot
import org.fcitx.fcitx5.android.input.board.BoardDump.Kind
import org.fcitx.fcitx5.android.input.board.BoardDump.Line
import org.fcitx.fcitx5.android.input.board.BoardDump.Pointer
import org.fcitx.fcitx5.android.input.board.BoardDump.Pref
import org.fcitx.fcitx5.android.input.board.BoardDump.Said
import org.fcitx.fcitx5.android.input.board.BoardDump.Sample
import org.fcitx.fcitx5.android.input.board.BoardDump.Touch
import org.fcitx.fcitx5.android.input.board.BoardDump.View

/** A `.board` recording ([BoardDump]). */
fun BoardDump.Companion.parse(text: String): BoardDump {
    // \n only: a \r in a value is written escaped
    val rows = text.split('\n').map { it.removeSuffix("\r") }.filter { it.isNotBlank() && !it.startsWith("#") }
    val version = rows.firstOrNull()?.let { VERSION.matchEntire(it) }
    require(version != null && version.groupValues[1].toInt() == MAJOR) { "not a board $MAJOR.x dump: ${rows.firstOrNull()}" }
    val later = version.groupValues[2].toInt() > MINOR
    var display: Display? = null
    var packs: List<String>? = null
    val prefs = mutableListOf<Pref>()
    val lines = mutableListOf<Line>()
    for ((n, row) in rows.withIndex().drop(1)) {
        // a line cut short, a key=value pair missing, a number that is none: all the same misreading
        runCatching {
            when {
                row.startsWith("display ") -> display = parseDisplay(row)
                row == "packs" || row.startsWith("packs ") -> packs = row.split(' ').drop(1)
                row.startsWith("pref ") -> prefs += parsePref(0, row.removePrefix("pref "))
                else -> parseTimed(row, later)?.let { lines += it }
            }
            Unit
        }.exceptionOrNull()?.let { throw IllegalArgumentException("line ${n + 1}: ${it.message}: $row", it) }
    }
    return BoardDump(display, prefs, lines, packs)
}

private fun parseDisplay(row: String): Display {
    val words = row.split(' ')
    val (size, dpi, turn) = Triple(words[1], words[2], words[3])
    require(size.endsWith("dp")) { "display" }
    val (w, h) = size.removeSuffix("dp").split('x').map(String::toInt)
    require(dpi.endsWith("dpi") && turn in setOf("port", "land")) { "display" }
    return Display(w, h, dpi.removeSuffix("dpi").toInt(), turn == "land")
}

// null: a kind of line a later minor added
private fun parseTimed(row: String, later: Boolean): Line? {
    val t = requireNotNull(row.substringBefore(' ').toLongOrNull()) { "no time" }
    val rest = row.substringAfter(' ')
    val kind = rest.substringBefore(' ')
    val args = rest.substringAfter(' ', "")
    Kind.entries.firstOrNull { it.word == kind }?.let { k ->
        return Said(t, k, args.replace(Regex("\\\\([\\\\nr])")) { m -> when (m.groupValues[1]) { "n" -> "\n"; "r" -> "\r"; else -> "\\" } })
    }
    val words = Words(args)
    return when (kind) {
        "pref" -> parsePref(t, args)
        "field" -> {
            val f = words.pairs()
            val (s, e) = f.getValue("sel").split(',').map(String::toInt)
            Field(
                t, f.getValue("type").removePrefix("0x").toLong(16).toInt(), f.getValue("options").removePrefix("0x").toLong(16).toInt(),
                f.getValue("pkg"), f.getValue("before"), f.getValue("after"), s, e, f.getValue("im"), f.getValue("restarting") == "1",
                f["enabled"].orEmpty().split(',').filter(String::isNotEmpty),
            )
        }
        "view" -> {
            val (size, keys) = args.split(' ')
            val (w, h) = size.split('x').map(String::toInt)
            val box = keys.removePrefix("keys=").split(',').map(String::toInt)
            View(t, w, h, Box(box[0], box[1], box[2], box[3]))
        }
        "touch" -> {
            val word = words.next()
            val action = requireNotNull(Action.entries.firstOrNull { it.word == word }) { "action $word" }
            val index = words.next().toInt()
            val pointers = mutableListOf<Pointer>()
            while (words.more() && !words.take('|', peek = true)) pointers += parsePointer(words)
            val history = mutableListOf<Sample>()
            while (words.more()) {
                require(words.take('|')) { "history" }
                val at = words.next().toLong()
                val xy = (pointers.indices).flatMap { words.next().split(',').also { require(it.size == 2) { "a point" } }.map(String::toFloat) }
                history += Sample(at, xy)
            }
            Touch(t, action, index, pointers, history)
        }
        else -> if (later) null else throw IllegalArgumentException("unknown $kind")
    }
}

// id:x,y then @"key"#copy:fx,fy, the key quoted
private fun parsePointer(w: Words): Pointer {
    val head = w.until('@', ' ')
    val id = head.substringBefore(':').toInt()
    val (x, y) = head.substringAfter(':').split(',').map(String::toFloat)
    if (!w.take('@')) return Pointer(id, x, y)
    val key = w.quoted()
    val spot = w.until(' ')
    require(spot.startsWith("#")) { "key spot" }
    val copy = spot.substring(1).substringBefore(':').toInt()
    val (fx, fy) = spot.substringAfter(':').split(',').map(String::toFloat)
    return Pointer(id, x, y, KeySpot(key, copy, fx, fy))
}

private fun parsePref(t: Long, args: String): Pref {
    val w = Words(args)
    val type = w.next()
    val key = w.quoted()
    val value: Any? = when (type) {
        "-" -> null
        "b" -> w.next().toBooleanStrict()
        "i" -> w.next().toInt()
        "l" -> w.next().toLong()
        "f" -> w.next().toFloat()
        "s" -> w.quoted()
        "set" -> buildSet { while (w.more()) add(w.quoted()) }
        else -> throw IllegalArgumentException("pref type $type")
    }
    return Pref(t, key, value)
}

private val VERSION = Regex("board (\\d+)\\.(\\d+)")

private class Words(private val s: String) {
    private var i = 0

    private fun skip() {
        while (i < s.length && s[i] == ' ') i++
    }

    fun more(): Boolean {
        skip()
        return i < s.length
    }

    fun next(): String {
        skip()
        val start = i
        while (i < s.length && s[i] != ' ') i++
        require(i > start) { "a word missing" }
        return s.substring(start, i)
    }

    fun until(vararg stops: Char): String {
        val start = i
        while (i < s.length && s[i] !in stops) i++
        return s.substring(start, i)
    }

    fun take(c: Char, peek: Boolean = false): Boolean = (i < s.length && s[i] == c).also { if (it && !peek) i++ }

    fun quoted(): String {
        skip()
        require(take('"')) { "a quoted word missing" }
        val out = StringBuilder()
        while (true) {
            require(i < s.length) { "an open quote" }
            when (val c = s[i++]) {
                '"' -> return out.toString()
                '\\' -> {
                    require(i < s.length) { "an open escape" }
                    when (val e = s[i++]) {
                        'n' -> out.append('\n')
                        't' -> out.append('\t')
                        'u' -> {
                            require(i + 4 <= s.length) { "a short \\u" }
                            out.append(s.substring(i, i + 4).toInt(16).toChar())
                            i += 4
                        }
                        else -> out.append(e)
                    }
                }
                else -> out.append(c)
            }
        }
    }

    // key=value pairs, a value quoted or bare
    fun pairs(): Map<String, String> = buildMap {
        while (more()) {
            val key = until('=')
            require(take('=')) { "$key without =" }
            put(key, if (i < s.length && s[i] == '"') quoted() else next())
        }
    }
}
