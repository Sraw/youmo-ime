/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.learn.LearnClock
import org.fcitx.fcitx5.android.input.keyboard.KeyGesture.GestureType
import org.fcitx.fcitx5.android.input.keyboard.KeyGesture
import org.fcitx.fcitx5.android.input.keyboard.KeySwipe
import org.fcitx.fcitx5.android.input.keyboard.KeySwipeTouch
import org.fcitx.fcitx5.android.input.keyboard.LongPopup
import org.fcitx.fcitx5.android.input.keyboard.SpaceCursor
import org.fcitx.fcitx5.android.input.keyboard.SwipeFirst
import org.fcitx.fcitx5.android.input.keyboard.SwipeKey
import org.fcitx.fcitx5.android.input.keys.KeyLists
import org.fcitx.fcitx5.android.input.keys.KeyOutput
import org.fcitx.fcitx5.android.input.keys.KeyPopup
import org.fcitx.fcitx5.android.input.keys.KeyResolver
import org.fcitx.fcitx5.android.input.keys.KeyState
import org.fcitx.fcitx5.android.input.keys.ScrollListMenu
import org.fcitx.fcitx5.android.input.keys.ScrollListStore
import org.fcitx.fcitx5.android.input.scene.KeyRef
import org.fcitx.fcitx5.android.input.scene.SceneAction
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.input.shortcut.SwipeOrientation
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.engine.MarkContent
import org.fcitx.fcitx5.android.scene.keys.Commit
import org.fcitx.fcitx5.android.scene.keys.DefaultMarks
import org.fcitx.fcitx5.android.scene.keys.Item
import org.fcitx.fcitx5.android.scene.keys.KeyId
import org.fcitx.fcitx5.android.scene.keys.KeyboardVariant
import org.fcitx.fcitx5.android.scene.keys.KeyboardVariant.Form
import org.fcitx.fcitx5.android.scene.keys.NodeFacts
import org.fcitx.fcitx5.android.scene.keys.ScrollItem
import org.fcitx.fcitx5.android.scene.layout.LayoutReader
import org.fcitx.fcitx5.android.scene.layout.Popup
import org.fcitx.fcitx5.android.scene.rules.KeyMarks
import org.junit.Test
import java.io.File
import java.lang.reflect.Proxy
import java.util.Calendar
import java.util.GregorianCalendar

/**
 * The Rust board crate's golden files for what a touch of a key types: every built-in key resolved with made-up user
 * lists and slots, its swipes, the scripts of a key's whole touch with all the keyboard was told, and the space's lines.
 * contract: read by lib/engine-rs/board/tests/key_touch_parity.rs and replay/src/key_swipe_touch.rs, which have the same boards, keys and answers.
 */
class KeyTouchParityTest : KeyParity(SEED) {
    @Test
    fun kotlinKeyTouchesAsTheGoldenFilesSay() {
        val builtIn = BOARDS.flatMap { b -> listOf(listOf(b, "", "", "*", "0,0,0,0,3,0,2,0,0,0", "1,1,1,0,3,0,2,0,0,0", "1,0,1,1,1,6,0,0,0,1")) }.iterator()
        check("key-resolver", { if (builtIn.hasNext()) builtIn.next() else resolverCase() }, ::resolved)
        check("scene-actions", { listOf(pick(RAW) + pick(RAW_ARGS), "${random.nextInt(4)}") }, ::action)
        check("key-swipe", ::swipeCase, ::swipe)
        check("key-swipe-touch", { listOf(touchLine(), if (began) slotText(KEYS.mapNotNull { it.shortcut }) else "") }, ::touched, cases = 8000)
        check("scroll-menu", ::menuCase, ::menu)
        check("space-cursor", { listOf(cursorLine(), pick(SIDES), pick(SIDES)) }, ::cursor, cases = 2000)
    }

    // shared by all: only the minute moves
    private var minute = 0
    private val clock = object : LearnClock {
        override fun now() = error("the calendar alone")
        override fun offset(at: Long) = 0
        override fun calendar(): Calendar = GregorianCalendar(2026, 11, 8, 9, minute, 7)
    }

    private val nodes = HashMap<String, List<Pair<String, NodeFacts>>>()

    private fun nodes(board: String) = nodes.getOrPut(board) {
        fun read(file: String) = File("../keyboard-scene/src/$file.xml").readText()
        val fragments = mapOf("grouped-bottom" to (LayoutReader.fragment(read("commonMain/layouts/grouped-bottom")) as Parsed.Ok).value)
        val file = if (board == "mint") "commonTest/data/mint-k17/layouts/k18" else "commonMain/layouts/${board.removeSuffix(";")}"
        DefaultMarks.nodes((LayoutReader.layout(read(file)) as Parsed.Ok).value, fragments) + MADE_UP
    }

    private fun variant(board: String) = KeyboardVariant(
        when (board) {
            "qwerty", "luan17" -> Form.Full
            "nine" -> Form.Nine
            "k14" -> Form.Grouped14
            "k18", "k18;", "mint" -> Form.Grouped18
            "zhuyin" -> Form.ZhuyinFull
            "zhuyin-nine" -> Form.ZhuyinNine
            "number" -> Form.Number
            else -> Form.Panel
        },
        semicolon = board == "k18;",
    )

    private fun slotText(names: List<String>) = listOf("@1\t${pick(listOf("first-up", "first-down"))}").plus(
        names.flatMap { name ->
            val key = "${KeyId.of(name).name}.${pick(listOf("up", "down"))}"
            val value = pick(listOf("none", "first", "text:${pick(TEXTS)}", "vtext:${pick(TEXTS)}") + COMMANDS.map { it.key } + pick(KeyCommand.entries).key)
            when (random.nextInt(5)) {
                0 -> emptyList()
                1 -> listOf("$key\t$value", "$key.look\ttext", "$key.label\t${pick(TEXTS)}")
                2 -> listOf("$key\t$value", "$key.look\ttext")
                else -> listOf("$key\t$value")
            }
        },
    ).joinToString("\n")

    private fun resolverCase(): List<String> {
        val board = pick(BOARDS)
        val names = List(3) { pick(if (random.nextInt(4) == 0) MADE_UP else nodes(board)).first }.distinct()
        val r = KeyResolver(variant(board), KeyLists.Empty, SwipeSlots.Default, nodes(board), clock)
        val lists = listOf("@3") + names.mapNotNull { name ->
            val own = r.defaultOf(KeyId.of(name))?.items.orEmpty().map { it.text.replace("\\", "\\\\") } + TEXTS
            val items = List(random.nextInt(7)) { pick(listOf("", "", "", "|", "v|", "r|")) + pick(own) }
            val first = pick(listOf("*", "*", "!", ":" + pick(own), ":" + (items.randomOrNull(random)?.substringAfter('|') ?: "")))
            when (random.nextInt(8)) {
                0 -> null
                1 -> "${KeyId.of(name).name}\toff"
                else -> (listOf(KeyId.of(name).name, "set", first) + items).joinToString("\t")
            }
        }
        var last = ""
        val states = List(4) {
            // the same state again, the clock moved on
            last = if (last.isNotEmpty() && random.nextInt(3) == 0) last.split(',').toMutableList().also { it[8] = "${random.nextInt(60)}" }.joinToString(",")
            else (List(4) { random.nextInt(2) } + random.nextInt(4) + List(2) { random.nextInt(7) } + random.nextInt(2) + random.nextInt(60) + random.nextInt(2)).joinToString(",")
            last
        }
        return listOf(board, lists.joinToString("\n"), slotText(names), names.joinToString(" ")) + states
    }

    private fun state(f: List<Int>) = KeyState(
        caps = f[0] == 1,
        roots = ROOTS.takeIf { f[1] == 1 },
        punctuation = if (f[2] == 1) PUNCTUATION else emptyMap(),
        letterCorners = f[3] == 1,
        ways = ways(f[4]),
        spots = KeyMarks.Spots(KeyMarks.At.entries[f[5]], KeyMarks.At.entries[f[6]]),
        minute = f[7].toLong(),
        commandTexts = if (f[9] == 1) COMMAND_TEXTS else emptyMap(),
    )

    private fun ways(bits: Int) = KeySwipe.Ways(bits and 1 != 0, bits and 2 != 0)

    private fun resolved(f: List<String>): List<Any?> {
        val named = nodes(f[0])
        val r = KeyResolver(variant(f[0]), KeyLists.parse(f[1]) ?: KeyLists.Empty, SwipeSlots.parse(f[2]), named, clock)
        val keys = if (f[3] == "*") named.map { it.first } else f[3].split(' ')
        return f.drop(4).flatMap { spec ->
            val s = spec.split(',').map(String::toInt)
            minute = s[8]
            val state = state(s)
            val marks = r.marks(state)
            val readings = r.readings(state)
            val said = keys.map { name ->
                val k = r.resolve(KeyId.of(name), state)
                minute++
                val made = "${k.first?.let { r.output(it, k.firstTemplate) }} ${k.first?.let(KeyOutput::of)?.let(::said)}"
                listOf(name, said(k.popup), k.first?.let(::said), k.firstShown, said(k.swipe), mark(k.upMark), mark(k.downMark), k.corner, k.firstTemplate, made, readings[name])
                    .joinToString(" ")
            }
            said + "${marks.upAt} ${marks.downAt} ${marks.symbols} ${marks.charShortcuts} ${marks.upOn} ${marks.downOn} ${marks.firstUp} ${marks.user.sorted()}" +
                keys.joinToString(" ") { mark(marks.of(it, true)) + mark(marks.of(it, false)) } + "${marks.shortcuts.size} ${readings.size}"
        } + r.fillsIn + keys.map { name -> r.edit(KeyId.of(name)).let { "${it.items.joinToString(" ")} ${it.first} ${it.user != null}" } } +
            (keys + UNKNOWN).map { r.defaultOf(KeyId.of(it), caps = true)?.items?.joinToString(" ", transform = ::said) }
    }

    private fun said(i: Item) = i.text + when (val c = i.commit) {
        Commit.AsKey -> ""
        Commit.AsIs -> "="
        is Commit.Keypad -> "#${c.digit}"
        is Commit.Action -> "@${c.send}"
    }

    private fun said(p: KeyPopup?) = when (p) {
        null -> "-"
        is KeyPopup.Roots -> "roots ${p.text}"
        is KeyPopup.Items -> "${p.items.joinToString(" ", transform = ::said)} ${p.labels.joinToString("")} ${p.inRow} ${p.focus} ${p.own} ${p.templates.joinToString(",")}"
    }

    private fun said(o: KeyOutput) = when (o) {
        is KeyOutput.Press -> "press ${o.text}"
        is KeyOutput.Text -> "text ${o.text}"
        is KeyOutput.Keypad -> "keypad ${o.digit}"
        is KeyOutput.Action -> "action ${said(o.action)}"
    }

    private fun said(a: SceneAction?) = when (a) {
        null -> "null"
        is SceneAction.Key -> "Key ${a.text}"
        is SceneAction.Sym -> "Sym ${a.name}"
        is SceneAction.Layout -> "Layout ${a.name}"
        is SceneAction.Picker -> "Picker ${a.name}"
        is SceneAction.Commit -> "Commit ${a.text}"
        is SceneAction.Code -> "Code ${a.codePoint}"
        is SceneAction.Keypad -> "Keypad ${a.digit}"
        is SceneAction.Caps -> "Caps ${a.lock}"
        is SceneAction.Shortcut -> "Shortcut ${a.name}"
        is SceneAction.EmojiSearch -> "EmojiSearch ${a.arg}"
        is SceneAction.Command -> "Command ${a.name}"
        is SceneAction.Placeholder -> "Placeholder ${a.name}"
        is SceneAction.Group -> "Group ${a.letters}"
    }

    private fun said(k: KeySwipe.Key) = "${k.char} ${said(k.up)} ${said(k.down)} ${k.hasFirst}"

    private fun said(s: SwipeSlot) = when (s) {
        SwipeSlot.First -> "first"
        SwipeSlot.Empty -> "none"
        is SwipeSlot.Text -> "text ${s.variables} ${s.label} ${s.text}"
        is SwipeSlot.Command -> "command ${s.asText} ${s.label} ${s.command.key}"
    }

    private fun said(s: KeyShortcut) = when (s) {
        is KeyShortcut.Command -> s.command.key
        is KeyShortcut.Text -> "text ${s.variables} ${s.text}"
        KeyShortcut.None -> "none"
    }

    private fun mark(m: MarkContent) = when (m) {
        is MarkContent.Symbol -> "s:${m.text}"
        is MarkContent.Icon -> "i:${m.name}"
        is MarkContent.Text -> "t:${m.text},${m.shorter},${m.sign.name},${m.named}${m.shortest?.let { ",$it" }.orEmpty()}"
        MarkContent.Empty -> "-"
    }

    private fun action(f: List<String>): List<Any?> {
        val commit = listOf(Commit.AsKey, Commit.AsIs, Commit.Keypad('5'), Commit.Action(f[0]))[f[1].toInt()]
        return listOf(said(SceneAction.of(f[0])), KeyOutput.of(Item(f[0], commit))?.let(::said))
    }

    private fun swipeCase(): List<String> {
        val name = pick(KEYS).shortcut.orEmpty()
        return listOf(slotText(List(2) { pick(KEYS).shortcut ?: name }), name) + random.nextInt(4).toString() + "${random.nextInt(-2, 3)}" +
            List(5) { "${random.nextInt(if (it in 1..2) 6 else 2) == 1}" }
    }

    private fun swipe(f: List<String>): List<Any?> {
        val slots = SwipeSlots.parse(f[0])
        val b = f.drop(4).map { it == "true" }
        val id = KeyId.of(f[1]).name
        val key = if (f[1].isEmpty()) KeySwipe.Key.unnamed(slots.orientation, b[4]) else KeySwipe.Key(SwipeSlots.typesAChar(id), slots.resolve(id, true), slots.resolve(id, false), b[4])
        val ways = ways(f[2].toInt())
        val y = f[3].toInt()
        val outcome = when (val o = KeySwipe.decide(key, ways, y, b[0], b[1], b[2], b[3], clock::calendar)) {
            is KeySwipe.Outcome.Shortcut -> said(o.shortcut)
            else -> "$o"
        }
        val preview = when (val p = KeySwipe.preview(key, ways, y, b[3], clock::calendar)) {
            is KeySwipe.Preview.Shortcut -> said(p.shortcut)
            else -> "$p"
        }
        val own = KeySwipe.ownWays(slots, id, ways)
        return listOf(outcome, preview, "${own.up} ${own.down}")
    }

    private val told = mutableListOf<String>()
    private var began = false
    private var line = 0
    private val totals = IntArray(KEYS.size)
    private val swiped = BooleanArray(KEYS.size)

    /** A touch script's next line; `new` and `slots` come with slots. */
    private fun touchLine(): String {
        began = line++ % 80 == 0 || random.nextInt(40) == 0
        val k = random.nextInt(KEYS.size).let { if (random.nextInt(3) == 0) it else line / 80 % KEYS.size }
        val set = "${pick(listOf(3, 3, 3, 1, 2, 0))} ${random.nextInt(4) / 3} ${List(3) { minOf(random.nextInt(4), 1) }.joinToString(" ")}"
        if (began) return if (line % 80 == 1) "new $set" else "slots"
        fun at() = "${pick(listOf(0, 0, 0, 7, 25, -25))} ${random.nextInt(-60, 61)}"
        return when (random.nextInt(17)) {
            0 -> "set $set"
            1 -> "${pick(listOf("remake", "long", "ways", "attach"))} $k"
            2, 16 -> "first $k ${pick(SwipeFirst.Kind.entries)}"
            in 3..5 -> "down $k ${at()} 0 0 0 0 0 1".also {
                totals[k] = 0
                swiped[k] = false
            }
            in 6..12 -> {
                val step = if (random.nextInt(2) == 0) 0 else pick(listOf(-1, 1, -2, 2))
                totals[k] += step
                swiped[k] = swiped[k] || step != 0
                "move $k ${at()} $step ${totals[k]} ${if (swiped[k]) 1 else 0} 0 ${random.nextInt(4) / 3} 1"
            }
            else -> "up $k ${at()} 0 ${totals[k]} ${if (swiped[k]) 1 else 0} ${random.nextInt(6) / 5} 0 ${minOf(random.nextInt(4), 1)} ${random.nextInt(8) / 7}"
        }
    }

    private lateinit var touch: KeySwipeTouch<First>
    private lateinit var keys: List<Key>
    private var slots = SwipeSlots.Default
    private var set = emptyList<Int>()

    private inner class First(val name: String, override val kind: SwipeFirst.Kind) : SwipeFirst {
        override fun preview(alternative: String) = "$name $alternative"
    }

    private val port = object : KeySwipeTouch.Port {
        override val inPasswordField get() = set[1] == 1
        override val slots get() = this@KeyTouchParityTest.slots
        override val ways get() = ways(set[0])
        override fun lines(steps: Int) = SpaceCursor.vertical(steps, multiLine = true, composing = false)
        override fun swipeSelect(steps: Int, lines: List<SpaceCursor.Line>) = tell("select $steps $lines")
        override fun beginSwipeSelect() = tell("begin")
        override fun endSwipeSelect() = tell("end")
        override fun runShortcut(shortcut: KeyShortcut) = tell("run ${said(shortcut)}")
        override fun commandLabel(command: KeyCommand) = "<${command.key}>"
        override fun previewUpdate(key: KeyRef, content: String, words: Boolean, shown: Boolean) = tell("preview ${key.id} ${key.copy} $content $words $shown")
        override fun dismiss(key: KeyRef) = tell("dismiss ${key.id}")
        override fun popupChangeFocus(key: KeyRef, x: Float, y: Float): Boolean = true.also { tell("focus ${key.id} ${x.toInt()} ${y.toInt()}") }
        override fun popupTrigger(key: KeyRef, cancelled: Boolean): Boolean = (set[4] == 1).also { tell("trigger ${key.id} $cancelled") }
    }

    private fun tell(what: String) {
        told += what
    }

    private inner class Key(i: Int) : KeySwipeTouch.Target<First> {
        override val ref = KeyRef("k$i", copy = i == 1)
        override var key = KEYS[i].let { SwipeKey(it.shortcut, it.ownSwipe, it.bothWays) }
        val held = KeySwipeTouch.Held()
        val popup = LongPopup()
        var kind = SwipeFirst.Kind.Output
        private var asked = 0

        override fun first() = First("first${++asked}", kind).also { tell("first") }
        override fun buzz() = tell("buzz")
        override fun click() = tell("click")
        override fun showBubble(content: String) = tell("bubble $content")
        override fun showEditMenu(password: Boolean, down: Boolean): Boolean = (set[2] == 1).also { tell("edit menu $password $down") }
        override fun showInputMethodMenu(down: Boolean): Boolean = (set[2] == 1).also { tell("method menu $down") }
        override val placed get() = set[3] == 1
        override fun typeFirst(first: First) = tell("type ${first.name} ${first.kind}")
    }

    private fun touched(f: List<String>): List<Any?> {
        told.clear()
        val op = f[0].split(' ')
        val key = if (op[0] in listOf("new", "slots", "set")) null else keys[op[1].toInt()]
        when (op[0]) {
            "new" -> {
                minute = 5
                touch = KeySwipeTouch(24f, 800f, 10f, 28f, clock::calendar, port)
                keys = KEYS.indices.map(::Key)
                slots = SwipeSlots.parse(f[1])
                set = op.drop(1).map(String::toInt)
            }
            "slots" -> slots = SwipeSlots.parse(f[1])
            "set" -> set = op.drop(1).map(String::toInt)
            "remake" -> key!!.key = key.key.let { SwipeKey(it.shortcut, it.ownSwipe, it.bothWays) }
            "long" -> key!!.popup.shown = true
            "ways" -> tell("${touch.ownWays(key!!.key)} ${touch.ownWays(null)}")
            "attach" -> {
                val g = KeyGesture(none<KeyGesture.Key>(), none<KeyGesture.Platform>(), 20f)
                val taken = touch.attach(g, key!!.key)
                tell("$taken ${g.cancelDistanceKeys.toInt()} ${g.swipeEnabled} ${g.swipeThresholdX.toInt()} ${g.swipeThresholdY.toInt()} ${g.axisLock} ${g.swipesOff()}")
            }
            "first" -> key!!.kind = SwipeFirst.Kind.valueOf(op[2])
            else -> touched(key!!, op)
        }
        return told.toList().ifEmpty { listOf("") }
    }

    private fun touched(key: Key, op: List<String>) {
        val n = op.drop(2).map(String::toInt)
        val type = GestureType.entries.first { it.name.lowercase() == op[0] }
        val event = KeyGesture.Event(
            type, n.getOrNull(8) == 1, n[0].toFloat(), n[1].toFloat(), 0, n[2], 0, n[3],
            cancelled = n[5] == 1, swipedY = n[4] == 1, tapGone = n[6] == 1, lastFinger = n[7] == 1,
        )
        tell("${touch.touched(key, event, key.held, key.popup)}")
        if (type == GestureType.Move) touch.bubble(key, event, "alt", "own", key.popup)
        if (type == GestureType.Up) touch.bubbleLifted(key.ref, event)
    }

    private inline fun <reified T> none(): T = Proxy.newProxyInstance(T::class.java.classLoader, arrayOf(T::class.java)) { _, m, _ -> error(m.name) } as T

    private fun menuCase() = listOf(
        listOf(pick(listOf("@1", "@1", "@1", "@9")), "nine" + List(random.nextInt(5)) { "\t" + pick(listOf("t|a", "t|b", "r|c", "c|copy", "c|unheard_of")) }.joinToString("")).joinToString("\n"),
        pick(listOf("nine", "nine", "nine", "number", "none")), "${random.nextInt(4)}", pick(listOf("same", "same", "same", "other")), pick(listOf("nine", "nine", "number", "")),
        pick(ScrollListMenu.Op.entries).name, "${random.nextInt(5) == 0}", "${random.nextInt(3)}",
    )

    private fun menu(f: List<String>): List<Any?> {
        val store = ScrollListStore.parse(f[0])
        val at = f[2].toInt()
        val item = store[f[1]].getOrNull(at)?.takeIf { f[3] == "same" } ?: ScrollItem.Text("zz")
        val menu = ScrollListMenu(f[1], at, item)
        val readOnly = f[6] == "true"
        val change = menu.change(store, f[4].ifEmpty { null }, ScrollListMenu.Op.valueOf(f[5]), readOnly)
        // the list changed since for 2
        val later = change?.store?.let { if (f[7] == "2") it.toFront(f[1], 1) else it }
        return listOf(
            menu.entries(store, readOnly)?.joinToString(" ") { "${it.op} ${it.enabled}" }, (change?.store ?: store).serialize(), change != null,
            later?.let { change.undo.undone(it, f[7] == "1") }?.serialize(),
        )
    }

    private var now = 0

    private fun cursorLine(): String {
        if (now == 0 || random.nextInt(50) == 0) {
            now++
            return "new"
        }
        now += pick(listOf(0, 5, 30, 79, 80, 81))
        val way = pick(SpaceCursor.Line.entries).takeIf { random.nextInt(4) == 0 } ?: SpaceCursor.Line.Up
        return when (random.nextInt(4)) {
            0 -> "lines ${random.nextInt(-3, 4)} ${random.nextInt(4) > 0} ${random.nextInt(4) == 0}"
            1 -> "sent $way $now ${random.nextInt(8)} ${random.nextInt(4)}"
            else -> "ask $way $now ${random.nextInt(4)} ${random.nextBoolean()}"
        }
    }

    private var rush = SpaceCursor.LineRush()

    private fun cursor(f: List<String>): List<Any?> {
        val op = f[0].split(' ')
        if (op[0] == "new") {
            rush = SpaceCursor.LineRush()
            return listOf("")
        }
        if (op[0] == "lines") return listOf(SpaceCursor.vertical(op[1].toInt(), op[2] == "true", op[3] == "true"))
        val way = SpaceCursor.Line.valueOf(op[1])
        val now = op[2].toLong()
        if (op[0] == "sent") {
            rush.sent(way, now, op[3].toInt(), op[4].toInt())
            return listOf(rush.rushed(way, now))
        }
        val (before, after) = f.drop(1).map { it.takeIf { it != "-" } }
        val rushed = op[3].toInt()
        val read = before?.length ?: -1
        return listOf(
            SpaceCursor.sendable(way, before, after, rushed), SpaceCursor.toEdge(way, before, after, rushed, op[4] == "true"),
            rush.rushed(way, now), rush.unmoved(way, now, read), rush.unlanded(way, now, before),
        )
    }

    private companion object {
        const val SEED = 20261213
        val BOARDS = listOf(
            "qwerty", "nine", "k14", "k18", "k18;", "luan17", "zhuyin", "zhuyin-nine", "number", "stroke", "symbols", "emoji", "emoticon", "emoji-search", "expanded-side", "mint",
        )

        // what no built-in layout has: a first of an action no build reads, `;` on another board's key, a full key of no letter
        val MADE_UP = listOf(
            "own/a" to NodeFacts(popup = Popup("list", null, listOf("x" to "zz:1", "y" to "caps"), emptyMap())),
            "own/l" to NodeFacts(letters = "l;", place = 2), "full/;" to NodeFacts(text = ";"),
        )
        val UNKNOWN = listOf("g14/as", "g18/l", "t9/5", "full/x", "own/b")
        val TEXTS = listOf("a", "b", "B", "1", ":", ":", ".", "，", "ß", "é", "你好", "\$minute", "\$second", "\$hour:\$minute", "\$no", "a\$no", "😀", "xyz", "\\\\")
        val COMMANDS = listOf(KeyCommand.SwipeSelect, KeyCommand.SwipeSelect, KeyCommand.SwipeSelect, KeyCommand.EditMenu, KeyCommand.EditMenu, KeyCommand.ChooseInputMethod, KeyCommand.Copy, KeyCommand.StrokeZhe)
        val COMMAND_TEXTS = mapOf(KeyCommand.SwipeSelect to "滑选", KeyCommand.Copy to "复制", KeyCommand.StrokeZhe to "")
        val PUNCTUATION = mapOf("." to "。", "," to "，", "?" to "？", "!" to "！", ":" to "：", ";" to "；", "a" to "啊", "~" to "")
        val ROOTS: (Char) -> String? = { c -> if (c == 'z' || c !in 'a'..'z') null else if (c in "aeiou") "" else "R$c" }
        val RAW = listOf("", "a", "sym:", "layout:", "picker:", "commit:", "code:", "keypad:", "caps:", "shortcut:", "emoji-search:", "action:", "x:", "Sym:", ":", "caps", "-:")
        val RAW_ARGS = listOf("", "", "a", "5", "-0", "+7", "10", "on", "off", "lock", "U+4E00", "4E00", "U+D800", "U+110000", "x:y", "a\nb", " ", "😀")
        val KEYS = listOf(
            SwipeKey("full/a", ownSwipe = false, bothWays = false), SwipeKey("space", ownSwipe = false, bothWays = true), SwipeKey("comma", ownSwipe = true, bothWays = false),
            SwipeKey(null, ownSwipe = true, bothWays = false), SwipeKey(null, ownSwipe = false, bothWays = false), SwipeKey("fn/backspace", ownSwipe = false, bothWays = true),
        )
        val SIDES = listOf("-", "", "a", "a\nb", "\n\n", "a\nb\nc\nd", "😀\n")
    }
}
