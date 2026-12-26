/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.learn.LearnClock
import org.fcitx.fcitx5.android.input.keyboard.KeySwipe
import org.fcitx.fcitx5.android.input.keyboard.SpaceCursor
import org.fcitx.fcitx5.android.input.keyboard.SwipeLayers
import org.fcitx.fcitx5.android.input.keys.KeyLists
import org.fcitx.fcitx5.android.input.keys.KeyState
import org.fcitx.fcitx5.android.input.keys.ScrollListMenu
import org.fcitx.fcitx5.android.input.keys.ScrollListStore
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.scene.keys.KeyId
import org.fcitx.fcitx5.android.scene.keys.KeyboardVariant
import org.fcitx.fcitx5.android.scene.keys.NodeFacts
import org.fcitx.fcitx5.android.scene.keys.ScrollItem
import org.fcitx.fcitx5.android.scene.layout.Popup
import org.fcitx.fcitx5.android.scene.rules.KeyMarks
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import java.util.Calendar
import java.util.GregorianCalendar
import kotlin.random.Random

/** keys_door.rs's doors; the rules themselves are held by the golden files of their crates' own tests. */
class RustKeyResolverTest {
    @get:Rule
    val t = Told()

    private val random = Random(11)
    private var minute = 0

    private fun one() = random.nextBoolean()

    private val clock = object : LearnClock {
        override fun now() = 0L
        override fun offset(at: Long) = 0
        override fun calendar(): Calendar = GregorianCalendar(2026, 11, 8, 9, minute, 7)
    }

    private fun facts(name: String) = NodeFacts(
        text = TEXTS.random(random).takeIf { one() },
        label = TEXTS.random(random).takeIf { one() },
        typing = one(),
        popup = if (random.nextInt(4) == 0) Popup("own", null, List(random.nextInt(3)) { TEXTS.random(random) to listOf(null, "sym:KP_1").random(random) }, mapOf("row" to "2")) else null,
        letters = listOf(null, "ab", "l;").random(random),
        layoutFirst = TEXTS.random(random).takeIf { random.nextInt(4) == 0 },
        place = random.nextInt(-1, 5),
        function = '/' !in name,
        markOff = random.nextInt(4) == 0,
    )

    private fun lists(names: List<String>) = "@3\n" + names.shuffled(random).take(5).joinToString("\n") { name ->
        val items = List(random.nextInt(1, 6)) { listOf("", "", "|", "v|", "r|").random(random) + TEXTS.random(random) }
        if (random.nextInt(6) == 0) "${KeyId.of(name).name}\toff" else (listOf(KeyId.of(name).name, "set", listOf("*", "!", ":1").random(random)) + items).joinToString("\t")
    }

    private fun slots(names: List<String>) = "@1\t${listOf("first-up", "first-down").random(random)}\n" + names.shuffled(random).take(5).joinToString("\n") { name ->
        val key = "${KeyId.of(name).name}.${listOf("up", "down").random(random)}"
        val value = listOf("none", "first", "text:hi", "vtext:\$minute", "copy", "voice").random(random)
        if (one()) "$key\t$value" else "$key\t$value\n$key.look\ttext\n$key.label\t短"
    }

    private fun state() = KeyState(
        caps = one(),
        roots = ROOTS.takeIf { random.nextInt(3) == 0 },
        punctuation = if (one()) mapOf("," to "，", "." to "。") else emptyMap(),
        letterCorners = one(),
        ways = KeySwipe.Ways(one(), one()),
        spots = KeyMarks.Spots(KeyMarks.At.entries.random(random), KeyMarks.At.entries.random(random)),
        moment = random.nextInt(2).toLong(),
        commandTexts = if (one()) mapOf(KeyCommand.Copy to "复制", KeyCommand.Voice to "语音") else emptyMap(),
    )

    @Test
    fun aKeysLongPressSwipesAndMarks() = repeat(BOARDS) {
        val nodes = NAMES.filter { random.nextInt(4) > 0 }.map { it to facts(it) }
        val names = nodes.map { it.first }
        val variant = KeyboardVariant(KeyboardVariant.Form.entries.random(random), semicolon = one())
        val (lists, slots) = (KeyLists.parse(lists(names)) ?: KeyLists.Empty) to SwipeSlots.parse(slots(names))
        val rust = RustKeyResolver(variant, lists, slots, nodes, clock)
        t += rust.moment(clock.calendar())
        repeat(STATES) {
            val state = state()
            repeat(2) {
                minute = random.nextInt(60)
                t += rust.marks(state)
                t += rust.readings(state)
                // a key the layout has not is asked of letters alone
                for (name in names + "full/q" + "full/z") {
                    val id = KeyId.of(name)
                    val k = rust.resolve(id, state)
                    t += k
                    k.first?.let { first -> t += rust.output(first, k.firstTemplate) }
                    t += rust.edit(id)
                    t += rust.defaultOf(id, state.caps)
                }
            }
        }
    }

    @Test
    fun settingsMoved() {
        val nine = KeyboardVariant.STANDARD_NINE
        for (old in listOf(null, "", "a\t1\t2", ",\t。\t、", "q\t")) for (t9 in listOf(null, "", "1\t@\t#", "5\t(\t)")) {
            val rust = RustKeySettings.lists(old, t9, nine)!!
            t += rust.text to rust.lost
        }
        val renames = mapOf("full/q" to "luan17/q", "t9/1" to "stroke/1", "fn/space" to "fn/other")
        repeat(BOARDS) {
            val (lists, slots) = lists(NAMES) to slots(NAMES)
            t += RustKeySettings.renamedLists(lists, renames)
            t += RustKeySettings.renamedSwipes(slots, renames)
            val layers = if (one()) null else LAYERS.random(random)
            val (upgraded, shortcuts) = one() to listOf("", "full/q\tcopy", "fn/space.up\tvoice\nfull/a\tpaste").random(random)
            val (symbolAt, shortcutAt) = KeyMarks.At.entries.random(random) to KeyMarks.At.entries.random(random)
            t += RustKeySettings.swipes(layers, upgraded, shortcuts, symbolAt, shortcutAt)
        }
        assertEquals(null, RustKeySettings.renamedLists(null, renames))
    }

    @Test
    fun markPlacesCrossTheDoor() {
        val at = listOf(KeyMarks.At.Left, KeyMarks.At.TopLeft, KeyMarks.At.Left, KeyMarks.At.Right)
        val places = RustKeySettings.markPlaces(listOf(true, true, true, false), at)!!
        assertEquals(
            listOf(
                KeyMarks.At.TopRight, KeyMarks.At.BottomRight, KeyMarks.At.TopLeft, KeyMarks.At.BottomLeft, KeyMarks.At.Top,
                KeyMarks.At.Bottom, KeyMarks.At.Left, KeyMarks.At.Right, KeyMarks.At.None,
            ),
            places.map { it.first },
        )
        // up before left at 左侧; right off holds no place; 不显示 no one's
        assertEquals(listOf(null, null, 1, null, null, null, 0, null, null), places.map { it.second })
    }

    @Test
    fun aScrollColumnsMenu() = repeat(RUNS) {
        val store = ScrollListStore.parse(listOf("", "@1", "@1\nnine\tt|a\tr|b\tc|copy\tc|no_such", "@1\nnine\tt|a", "@3\nlater").random(random))
        val list = listOf("nine", "number", "none").random(random)
        val at = random.nextInt(4)
        val item = store[list].getOrNull(at).takeIf { random.nextInt(5) > 0 } ?: listOf(ScrollItem.Text("a"), ScrollItem.Command("copy")).random(random)
        val (menu, readOnly) = ScrollListMenu(list, at, item) to (random.nextInt(4) == 0)
        t += RustScrollMenu.entries(menu, store, readOnly)
        val (shows, op) = listOf(list, list, null, "url").random(random) to ScrollListMenu.Op.entries.random(random)
        val rust = RustScrollMenu.change(menu, store, shows, op, readOnly)
        t += rust?.text
        if (rust != null) {
            for (now in listOf(ScrollListStore.parse(rust.text), store)) for (locked in listOf(true, false)) {
                t += RustScrollMenu.undone(rust.undo, now, locked)
            }
        }
    }

    @Test
    fun theLinesASlideSends() {
        val rust = RustLineRush()
        var now = 1L shl 33
        repeat(RUNS) {
            now += listOf(1L, 40L, 79L, 80L).random(random)
            val line = SpaceCursor.Line.entries.random(random)
            val side = listOf(null, "", "a\nb", "a\nb\n", "\n\n\n").random(random)
            val (before, after) = side.takeIf { line == SpaceCursor.Line.Up } to side.takeIf { line == SpaceCursor.Line.Down }
            val (rushed, whole) = rust.unlanded(line, now, side) to one()
            t += rust.unlanded(line, now, side)
            t += rust.unmoved(line, now, side?.length ?: -1)
            t += rust.sendable(line, before, after, rushed)
            t += rust.toEdge(line, before, after, rushed, whole)
            if (random.nextInt(3) > 0) {
                val (read, lines) = (side?.length ?: -1) to (side?.count { it == '\n' } ?: 0)
                rust.sent(line, now, read, lines)
            }
        }
    }

    private companion object {
        const val BOARDS = 150
        const val STATES = 4
        const val RUNS = 2000
        val ROOTS: (Char) -> String? = { c -> if (c in 'a'..'m' || c == ';') "根$c" else null }
        val TEXTS = listOf("1", "a", "A", ",", "。", "\$minute", "\$no", "ß", ":", "😀", "ab")
        val NAMES = listOf("full/q", "full/a", "full/z", "full/;", "t9/1", "t9/5", "k18/l", "k14/qw", "luan17/h", "zy9/1", "stroke/1", "num/1", "space", "backspace", "comma", "period")
        val LAYERS = SwipeLayers.Layer.entries.flatMap { up -> SwipeLayers.Layer.entries.filter { it != up || up == SwipeLayers.Layer.Off }.map { SwipeLayers(up, it) } }
    }
}
