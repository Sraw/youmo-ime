/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.board

import java.util.Locale

/**
 * A stretch of typing on the keys as a debug build records it: what went in (the screen, settings, fields, the raw
 * touches with their times) and what came out (the keys' actions, the host's replies, the edits, the cursor reports),
 * a line each, times in ms from the start. Coordinates are the input view's pixels; each event's points also name the
 * key under them and where across it, so a board of another size can place them; the moves batched into an event
 * ([Touch.history]) are raw, to be placed by the `view` line's keys box.
 *
 * Versions: the head is `board <major>.<minor>`. A new kind of line (always one with a time: the untimed lines
 * after the head are only `display`, `packs` and `pref`) is a new minor: a reader takes any minor of its
 * major, skipping a kind it does not know only in a dump of a later minor than its own (in its own or an earlier one
 * that is a broken line). Any other change (a line's words, their order or meaning, how a value or an action is
 * written) is a new major, and the corpus is recorded anew or rewritten; a reader refuses another major. Both the
 * Kotlin and the Rust reader keep to this, so neither guesses.
 */
data class BoardDump(val display: Display?, val prefs: List<Pref>, val lines: List<Line>, val packs: List<String>? = null) {

    /** As the configuration says: its screen in dp, the density. */
    data class Display(val widthDp: Int, val heightDp: Int, val dpi: Int, val landscape: Boolean)

    sealed interface Line {
        val t: Long
    }

    /** [value] null: removed. Boolean, Int, Long, Float, String or a set of strings, as SharedPreferences holds them. */
    data class Pref(override val t: Long, val key: String, val value: Any?) : Line

    data class Field(
        override val t: Long,
        val inputType: Int,
        val imeOptions: Int,
        val packageName: String,
        val before: String,
        val after: String,
        val selStart: Int,
        val selEnd: Int,
        val im: String,
        val restarting: Boolean,
        /** The input methods turned on, in order. */
        val enabled: List<String> = emptyList(),
    ) : Line

    /** The input view's size and where the bar and keys are in it. */
    data class View(override val t: Long, val width: Int, val height: Int, val keys: Box) : Line

    data class Box(val left: Int, val top: Int, val right: Int, val bottom: Int)

    enum class Action(val word: String) { DOWN("down"), UP("up"), MOVE("move"), POINTER_DOWN("pdown"), POINTER_UP("pup"), CANCEL("cancel") }

    /** Every pointer of the event, [index] the one going down or up; [history]: the moves batched into it, oldest first. */
    data class Touch(override val t: Long, val action: Action, val index: Int, val pointers: List<Pointer>, val history: List<Sample> = emptyList()) : Line

    /** [xy]: x then y of each pointer, in [Touch.pointers]' order. */
    data class Sample(val t: Long, val xy: List<Float>)

    data class Pointer(val id: Int, val x: Float, val y: Float, val key: KeySpot? = null)

    /** [fx], [fy]: 0 to 1 across the key's box. */
    data class KeySpot(val id: String, val copy: Int, val fx: Float, val fy: Float)

    /**
     * What came out, as written: an action ([act]), a reply, an edit, a cursor report, the field at the end. An edit is
     * one write to the field: `commit "<text>" <cursor>`, `compose "<text>" <cursor>`, `region <start>,<end>`, `finish`,
     * `delete <before>,<after>`, `deletecp <before>,<after>`, `select <start>,<end>`, `key <down|up> <Android key code>
     * meta=<meta state>`, `action <editor action>`, `menu <id>`; the end: `text="<text>" sel=<start>,<end>`.
     * On the line the text is escaped once more, `\` as `\\`, a line break as `\n`, a carriage return as `\r`; a reader
     * takes that layer off first, and an action is compared byte for byte after it (so a `\` inside an act's quoted
     * string is `\\\\` in the file).
     */
    data class Said(override val t: Long, val kind: Kind, val text: String) : Line

    enum class Kind(val word: String) { ACT("act"), REPLY("reply"), EDIT("edit"), SEL("sel"), END("end") }

    companion object {
        const val MAJOR = 1
        const val MINOR = 0
        const val HEAD = "board $MAJOR.$MINOR"

        /**
         * An `act` line's words, the same from Kotlin and Rust to the byte: [name], then each field that is not null as
         * ` name=value` in the order given. A value: an integer in decimal; a Float or Double in thousandths, rounded as
         * floor(v × 1000 + 0.5) in doubles, written with three places and a `-` only below zero (`-0.003`, `0.000`), never
         * NaN or infinite (refused); a
         * Boolean `1` or `0`; a String or Char [quote]d; an enum its name; a list `[a,b]`; a [Group] `{k=v k=v}`.
         */
        fun act(name: String, vararg fields: Pair<String, Any?>): String = name + fields(fields)

        private fun fields(fields: Array<out Pair<String, Any?>>) = fields.filter { it.second != null }.joinToString("") { (k, v) -> " $k=${value(v)}" }

        private fun value(v: Any?): String = when (v) {
            is Int, is Long -> v.toString()
            is Float -> thousandths(v.toDouble())
            is Double -> thousandths(v)
            is Boolean -> if (v) "1" else "0"
            is String -> quote(v)
            is Char -> quote(v.toString())
            is Enum<*> -> v.name
            is List<*> -> v.joinToString(",", "[", "]") { value(it) }
            is Group -> "{" + fields(v.fields).trimStart() + "}"
            else -> error("an act value: ${v?.let { it::class.simpleName }}")
        }

        private fun thousandths(v: Double): String {
            require(v.isFinite()) { "an act value: $v" }
            val m = Math.floor(v * 1000 + 0.5).toLong()
            val a = Math.abs(m)
            return (if (m < 0) "-" else "") + "${a / 1000}." + (a % 1000).toString().padStart(3, '0')
        }

        fun write(d: BoardDump): String = buildString {
            append(HEAD).append('\n')
            d.display?.let { append(line(it)).append('\n') }
            // the resource packs installed: without the voice pack a held space types one
            d.packs?.let { append((listOf("packs") + it).joinToString(" ")).append('\n') }
            d.prefs.forEach { append(line(it, timed = false)).append('\n') }
            d.lines.forEach { append(line(it)).append('\n') }
        }

        fun line(d: Display) = "display ${d.widthDp}x${d.heightDp}dp ${d.dpi}dpi ${if (d.landscape) "land" else "port"}"

        fun line(l: Line, timed: Boolean = true): String {
            val body = when (l) {
                is Pref -> "pref " + when (val v = l.value) {
                    null -> "- ${quote(l.key)}"
                    is Boolean -> "b ${quote(l.key)} $v"
                    is Int -> "i ${quote(l.key)} $v"
                    is Long -> "l ${quote(l.key)} $v"
                    is Float -> "f ${quote(l.key)} $v"
                    is String -> "s ${quote(l.key)} ${quote(v)}"
                    is Set<*> -> "set ${quote(l.key)} " + v.map { it.toString() }.sorted().joinToString(" ") { quote(it) }
                    else -> error("pref ${l.key}: ${v::class.simpleName}")
                }
                is Field -> "field type=${hex(l.inputType)} options=${hex(l.imeOptions)} pkg=${quote(l.packageName)} " +
                    "before=${quote(l.before)} after=${quote(l.after)} sel=${l.selStart},${l.selEnd} im=${quote(l.im)} restarting=${if (l.restarting) 1 else 0} enabled=${quote(l.enabled.joinToString(","))}"
                is View -> "view ${l.width}x${l.height} keys=${l.keys.left},${l.keys.top},${l.keys.right},${l.keys.bottom}"
                is Touch -> "touch ${l.action.word} ${l.index} " + l.pointers.joinToString(" ") { p ->
                    "${p.id}:${num(p.x, 1)},${num(p.y, 1)}" + (p.key?.let { "@${quote(it.id)}#${it.copy}:${num(it.fx, 3)},${num(it.fy, 3)}" } ?: "")
                } + l.history.joinToString("") { h -> " |${h.t} " + h.xy.chunked(2).joinToString(" ") { (x, y) -> "${num(x, 1)},${num(y, 1)}" } }
                is Said -> "${l.kind.word} ${l.text.replace("\\", "\\\\").replace("\n", "\\n").replace("\r", "\\r")}"
            }
            return if (timed) "${l.t} $body" else body
        }

        fun parse(text: String): BoardDump {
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

        private fun hex(v: Int) = "0x" + Integer.toHexString(v)

        private fun num(v: Float, places: Int) = String.format(Locale.ROOT, "%.${places}f", v)

        /**
         * In double quotes, so a value is one word on one line: `"` as `\"`, `\` as `\\`, a line break as `\n`, a tab
         * as `\t`, any other UTF-16 unit below U+0020 and U+007F as `\u` and four lowercase hex digits (a carriage return
         * `\u000d`); everything else as it is, U+0080–U+009F and U+2028 too.
         */
        fun quote(s: String): String = buildString {
            append('"')
            for (c in s) when {
                c == '"' || c == '\\' -> append('\\').append(c)
                c == '\n' -> append("\\n")
                c == '\t' -> append("\\t")
                c < ' ' || c == '\u007f' -> append("\\u").append(String.format(Locale.ROOT, "%04x", c.code))
                else -> append(c)
            }
            append('"')
        }
    }

    /** A value of [act] made of named fields: `{k=v k=v}`, a null field left out. */
    class Group(vararg val fields: Pair<String, Any?>)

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
}
