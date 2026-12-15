/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.input.keyboard.SwipeLayers
import org.fcitx.fcitx5.android.input.keys.First
import org.fcitx.fcitx5.android.input.keys.ItemMark
import org.fcitx.fcitx5.android.input.keys.KeyLists
import org.fcitx.fcitx5.android.input.keys.KeyListsMigration
import org.fcitx.fcitx5.android.input.keys.ScrollListStore
import org.fcitx.fcitx5.android.input.keys.UserList
import org.fcitx.fcitx5.android.input.layout.RenamedKeys
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyMarkText
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcuts
import org.fcitx.fcitx5.android.input.shortcut.SwipeMigration
import org.fcitx.fcitx5.android.input.shortcut.SwipeOrientation
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.input.shortcut.SwipeWay
import org.fcitx.fcitx5.android.scene.keys.DefaultList
import org.fcitx.fcitx5.android.scene.keys.KeyDefaults
import org.fcitx.fcitx5.android.scene.keys.KeyId
import org.fcitx.fcitx5.android.scene.keys.KeyboardVariant
import org.fcitx.fcitx5.android.scene.keys.ScrollDefaults
import org.fcitx.fcitx5.android.scene.keys.ScrollItem
import org.fcitx.fcitx5.android.scene.rules.KeyMarks
import org.junit.Test
import java.util.GregorianCalendar

/**
 * The Rust board crate's golden files for what the user set on the keys (lib/engine-rs/parity/keys/): made-up stored
 * texts of every version, some broken, read, changed, migrated and written back.
 * contract: read by lib/engine-rs/board/tests/key_settings_parity.rs, which has the same numbered slots and lists.
 */
class KeySettingsParityTest : KeyParity(SEED) {
    @Test
    fun kotlinKeySettingsAsTheGoldenFilesSay() {
        check("key-shortcuts", { listOf(shortcutText()) }, ::shortcuts)
        check("swipe-slots", { listOf(slotText(), slotChange()) }, ::slots)
        check("swipe-migration", ::migrationCase, ::migration)
        check("key-lists", { listOf(listText(), listChange()) }, ::lists)
        check("key-lists-migration", { listOf(popupText(), nineText()) }, ::listsMigration)
        check("scroll-lists", { listOf(scrollText(), scrollChange()) }, ::scroll)
        check("renamed-keys", { listOf(listText(), slotText()) }, ::renamed)
        check("mark-text", { listOf(List(random.nextInt(1, 6)) { pick(SHOWN) }.joinToString(""), "${random.nextInt(8)}") }, ::markText)
        // last: the shared random stream of the checks above stays as it was
        check("swipe-slots-ways", { listOf(waysText(), waysChange()) }, ::ways)
    }

    private fun command() = if (random.nextInt(8) == 0) "unheard_of" else pick(KeyCommand.entries).key

    private fun shortcutText() = stored(listOf("", "full/b\tnone")) {
        val name = pick(KEYS) + if (random.nextInt(3) == 0) pick(listOf(".up", ".down")) else ""
        "$name\t${pick(listOf("none", command(), "text:${pick(TEXTS)}"))}"
    }

    private fun shortcuts(f: List<String>): List<Any?> {
        val s = KeyShortcuts.parse(f[0])
        return listOf(s.isEmpty, s.names.joinToString(" "), s.serialize()) +
            listOf("full/a", "t9/2", "fn/space.up", "fn/backspace.down", "fn/backspace", "other/b", "g14/op").map { said(SwipeSlot.of(s.resolve(it))) }
    }

    private fun slotText() = stored(listOf("@1\tfirst-up", "@1\tfirst-down", "@1\tfirst-down", "@1\tsideways", "@1", "", "@2\tfirst-down")) {
        val name = "${pick(KEYS)}.${pick(listOf("up", "up", "down"))}"
        val value = pick(listOf("none", "first", command(), command(), "text:${pick(TEXTS)}", "vtext:${pick(TEXTS)}"))
        when (random.nextInt(8)) {
            0 -> "$name\t$value\n$name.look\t${pick(listOf("text", "text", "icon"))}\n$name.label\t${pick(TEXTS)}"
            1 -> "$name.label\t${pick(TEXTS)}\n$name\t$value"
            2 -> "$name\t$value\n$name.look\ttext"
            3 -> "#copied\t${pick(MARKS)}"
            else -> "$name\t$value"
        }
    }

    private fun keys() = List(random.nextInt(1, 4)) { pick(KEYS) }.joinToString(" ")

    private fun slotChange() = when (random.nextInt(8)) {
        0 -> "reset ${keys()}"
        1 -> "flip ${keys()}"
        2, 3 -> "flipall ${keys()}"
        4 -> "apply first-down"
        5 -> "copied ${pick(MARKS)}"
        6 -> "all ${pick(listOf("up", "down", "both"))} ${random.nextInt(SLOTS.size)} ${keys()}"
        else -> "set ${pick(listOf("up", "down"))} ${random.nextInt(SLOTS.size)} ${pick(KEYS)}"
    }

    private fun slots(f: List<String>): List<Any?> {
        val s = SwipeSlots.parse(f[0])
        val op = f[1].split(' ')
        val changed = when (op[0]) {
            "reset" -> s.without(op.drop(1))
            "flip" -> s.flipped(op.drop(1))
            "flipall" -> s.flippedAll(op.drop(1))
            "apply" -> s.applied(SwipeOrientation.ofKey(op[1])!!)
            "copied" -> s.copied(op[1])
            "all" -> s.withAll(op.drop(3), if (op[1] == "both") null else op[1] == "up", SLOTS[op[2].toInt()])
            else -> s.with(op[3], op[1] == "up", SLOTS[op[2].toInt()])
        }
        return listOf(SwipeSlots.isLater(f[0]), s.fillsIn, s.strokes, s.keys.joinToString(" "), s.serialize(), changed.serialize(), changed == s) +
            op.last().let { listOf(changed.isSet(it, true), said(changed.resolve(it, true)), said(changed.resolve(it, false)), SwipeSlots.typesAChar(it)) }
    }

    private fun said(slot: SwipeSlot) = when (slot) {
        SwipeSlot.First -> "first"
        SwipeSlot.Empty -> "none"
        is SwipeSlot.Text -> "text ${slot.variables} ${slot.label} ${slot.text}"
        is SwipeSlot.Command -> "command ${slot.asText} ${slot.label} ${slot.command.key} ${slot.command.group} ${slot.command.stroke} ${slot.command.readsField}"
    }

    // the same list as the entries before Left and Right, in their order: the seeded picks, so the golden file, stay
    private val beforeSides = KeyMarks.At.entries - setOf(KeyMarks.At.Left, KeyMarks.At.Right)

    private fun migrationCase() = listOf(
        "${random.nextInt(SwipeLayers.entries.size + 1)}", "${random.nextBoolean()}", if (random.nextInt(3) == 0) "" else shortcutText(),
        // the places before left and right: what the older settings migrated from had
        pick(beforeSides).name, pick(beforeSides).name, pick(listOf("Up", "Down", "Disabled", "")),
    )

    private fun migration(f: List<String>): List<Any?> {
        val at = { name: String -> KeyMarks.At.valueOf(name) }
        val shortcuts = KeyShortcuts.parse(f[2])
        return listOf(SwipeLayers.entries.getOrNull(f[0].toInt()), SwipeLayers.fromLegacy(f[5])).flatMap { layers ->
            val r = SwipeMigration.of(layers, f[1] == "true", shortcuts, at(f[3]), at(f[4]))
            listOf(r.slots.serialize(), r.up, r.down, r.upAt, r.downAt)
        }
    }

    private fun listText() = stored(listOf("@2", "@2", "@3", "@3", "@1", "@1", "\uFEFF @2 ", "@", "@4", "")) {
        val items = List(random.nextInt(if (random.nextInt(6) == 0) 20 else 5)) { "\t${pick(listOf("", "", "", "|", "v|", "r|", "rv|", "z|", "V|"))}${pick(TEXTS)}" }
        when (random.nextInt(9)) {
            0 -> "#copied\t${pick(MARKS)}"
            1, 2 -> "${pick(KEYS)}\toff"
            else -> "${pick(KEYS)}\tset\t${pick(listOf("*", "*", "!", ":", ":a", ":${pick(TEXTS)}", "?"))}${items.joinToString("")}"
        }
    }

    private fun listChange() = when (random.nextInt(9)) {
        0 -> "clear"
        1 -> "copied ${pick(MARKS)}"
        2 -> "reset ${keys()}"
        3, 4 -> "put ${random.nextInt(LISTS)} ${pick(KEYS)}"
        else -> "set ${random.nextInt(LISTS)} ${pick(KEYS)} ${random.nextInt(3)}"
    }

    private fun default(i: String): DefaultList? = when (i) {
        "0" -> null
        "1" -> KeyDefaults.function("comma")
        else -> KeyDefaults.nine('2', KeyboardVariant(KeyboardVariant.Form.Nine))
    }

    private fun list(i: String, default: DefaultList?): UserList? = when (i) {
        "0" -> null
        "1" -> UserList.Off
        "2" -> UserList(false, emptyList(), First.None)
        "3" -> UserList(false, default?.items.orEmpty().map { it.text }, default?.first?.let { First.Literal(it.text) } ?: First.None)
        "4" -> UserList(false, listOf("a", "\$year", LONG, "a", "\uE001", " "), First.Literal(LONG), mapOf(LONG to ItemMark.AsIs, "\$year" to ItemMark.Variables))
        "5" -> list("3", default)?.let { l -> l.copy(marks = l.items.take(1).associateWith { ItemMark.AsIs }) }
        else -> UserList(false, ('a'..'t').map { "$it" })
    }

    private fun lists(f: List<String>): List<Any?> {
        val parsed = KeyLists.parse(f[0])
        val op = f[1].split(' ')
        val s = parsed ?: KeyLists.Empty
        val changed = when (op[0]) {
            "clear" -> s.cleared()
            "copied" -> s.copied(op[1])
            "reset" -> s.without(op.drop(1).map(::KeyId))
            "put" -> s.plus(KeyId(op[2]), list(op[1], null) ?: UserList.Off)
            else -> default(op[3]).let { d -> s.with(KeyId(op[2]), list(op[1], d), d) }
        }
        val standard = KeyboardVariant(KeyboardVariant.Form.Nine).nineLetters
        return listOf(
            KeyLists.needsMigration(f[0]), KeyLists.isVersion1(f[0]), parsed?.serialize(), changed.serialize(), changed == s,
            KeyListsMigration.upgrade(f[0], standard), KeyListsMigration.upgrade(f[0], standard + ('2' to "qa")),
            s.lists.values.joinToString(" ") { "${it.firstOf(it.items)}" },
        )
    }

    private fun popupText() = stored(listOf("")) {
        val label = pick("a q A Q , . ? ! ~ ; é 😀 ß".split(' '))
        val items = if (random.nextInt(4) == 0) KeyDefaults.preset(label.lowercase())?.symbols.orEmpty().map { it.text } else List(random.nextInt(5)) { pick(POPUPS) }
        val shown = if (label == "A") items.map { it.uppercase() } else items
        val line = (listOf(label) + shown).joinToString(pick(listOf(" ", "  ", "\u3000")))
        if (label == "A") "a ${items.joinToString(" ")}\n$line" else line
    }

    private fun nineText() = stored(listOf("", "9 : '", "1 … ： ； ~ . - @ 、 “ ”", "2 @ ! \"")) {
        "${random.nextInt(10)} ${List(random.nextInt(if (random.nextInt(5) == 0) 30 else 4)) { pick(POPUPS) }.joinToString(" ")}"
    }

    private fun listsMigration(f: List<String>): List<Any?> {
        val m = KeyListsMigration.migrate(f[0], f[1])
        return listOf(m.text, m.lost.joinToString("\n"), KeyListsMigration.upgrade(m.text, KeyboardVariant(KeyboardVariant.Form.Nine).nineLetters))
    }

    private fun scrollText() = stored(listOf("@1", "@1", "@1", "@1", "@0", "@2", "@99999999999", "@", "")) {
        val id = pick(ScrollDefaults.IDS + listOf("phone", "own\\tlist", ""))
        val items = List(random.nextInt(if (random.nextInt(5) == 0) 90 else 5)) { i ->
            "\t" + pick(listOf("t|${pick(TEXTS)}", "t|$i", "t|$i", "r|${pick(TEXTS)}", "c|${command()}", "copy"))
        }
        id + items.joinToString("")
    }

    private fun scrollChange() = "${pick(listOf("remove", "front", "set", "restore", "reset"))} ${pick(ScrollDefaults.IDS + "own\tlist")} ${random.nextInt(6)}"

    private fun scroll(f: List<String>): List<Any?> {
        val s = ScrollListStore.parse(f[0])
        val (op, id, n) = f[1].split(' ')
        val i = n.toInt()
        // the first few of the default, all of it for 5
        val some = ScrollDefaults.of(id).orEmpty().let { if (i == 5) it else it.take(i) }
        val changed = when (op) {
            "remove" -> s.removed(id, i)
            "front" -> s.toFront(id, i)
            "set" -> s.with(id, some)
            "restore" -> s.restored(id, some)
            else -> s.without(listOf(id))
        }
        fun said(items: List<ScrollItem>) = items.joinToString(" ") { if (it is ScrollItem.Text) "${it.asIs}:${it.text}" else (it as ScrollItem.Command).key }
        return listOf(s.newer, s.serialize(), s.isSet(id), said(s.stored(id)), said(s[id]), changed.serialize())
    }

    private fun renamed(f: List<String>): List<Any?> {
        val renames = mapOf("full/a" to "own/a", "t9/2" to "full/q", "full/q" to "own/q", "fn/space" to "fn/comma")
        return listOf(RenamedKeys.luan17(f[0], f[1]), RenamedKeys.stroke(f[0], f[1]), RenamedKeys.strokeZero(f[0], f[1])).flatMap { it.toList() } +
            RenamedKeys.keyLists(f[0], renames) + RenamedKeys.keySwipes(f[1], renames)
    }

    private fun waysText() = stored(listOf("@1\tfirst-up", "@1\tfirst-down", "")) {
        val name = "${pick(KEYS)}.${pick(SwipeWay.entries).key}"
        val value = pick(listOf("none", "first", command(), "text:${pick(TEXTS)}"))
        when (random.nextInt(6)) {
            0 -> "$name\t$value\n$name.look\ttext\n$name.label\t${pick(TEXTS)}"
            1 -> "$name\t$value\n$name.label\t${pick(TEXTS)}"
            else -> "$name\t$value"
        }
    }

    private fun waysChange() = when (random.nextInt(6)) {
        0 -> "reset ${keys()}"
        1 -> "flip ${keys()}"
        2 -> "flipall ${keys()}"
        3 -> "all ${pick(SwipeWay.entries.map { it.key } + "four")} ${random.nextInt(SLOTS.size)} ${keys()}"
        else -> "set ${pick(SwipeWay.entries).key} ${random.nextInt(SLOTS.size)} ${pick(KEYS)}"
    }

    private fun ways(f: List<String>): List<Any?> {
        val s = SwipeSlots.parse(f[0])
        val op = f[1].split(' ')
        val changed = when (op[0]) {
            "reset" -> s.without(op.drop(1))
            "flip" -> s.flipped(op.drop(1))
            "flipall" -> s.flippedAll(op.drop(1))
            "all" -> s.withAll(op.drop(3), SwipeWay.ofKey(op[1]), SLOTS[op[2].toInt()])
            else -> s.with(op[3], SwipeWay.ofKey(op[1])!!, SLOTS[op[2].toInt()])
        }
        val key = op.last()
        return listOf(s.serialize(), changed.serialize(), changed == s, changed.isSet(key)) + SwipeWay.entries.map { said(changed.resolve(key, it)) }
    }

    private fun markText(f: List<String>): List<Any?> {
        val text = KeyShortcut.Text(f[0], variables = true)
        return listOf(
            KeyMarkText.of(f[0]), KeyMarkText.shorter(f[0]), KeyMarkText.line(f[0]), KeyShortcut.clip(f[0], f[1].toInt()), SwipeSlot.labelOf(f[0]),
            text.typed(GregorianCalendar(2026, 11, 8, 9, 5, 7)), SwipeSlot.Text.of(f[0], ticked = true).variables,
        )
    }

    private companion object {
        const val SEED = 20261212
        const val LISTS = 7
        const val LONG = "twenty characters xx"

        val MARKS = listOf("luan17", "stroke", "stroke0", "another", "")
        val KEYS = listOf(
            "full/a", "full/a", "full/q", "full/q", "full/h", "luan17/h", "t9/1", "t9/2", "t9/2", "t9/9", "stroke/1", "stroke/0", "fn/space", "fn/backspace",
            "fn/comma", "fn/zero", "num/5", "g14/as", "zyfull/a", "zy9/question", "nothing", "Up/a", "full/", "x/\\\\", "o/😀", "o/\uE000",
        )
        val TEXTS = listOf(
            "a", "a", "b", "2", "A", "你好", "a\\tb", "\\", "\\n\\r x", "\\q", "\$year年", "\$\$", "", " ", "\u3000", "\uE123", "\uE123x", "a|b", "copy",
            "y".repeat(16), "y".repeat(16), "y".repeat(17), "x".repeat(199) + "😀", "😀".repeat(17), "\$hour:".repeat(12),
        )
        val POPUPS = listOf("a", "b", "B", "ß", "é", "@", "!", "\"", "1", "\uE123", "ab", "…", "\u0130", "\u212A", "x\ty", "#", "%", "&", "*", "(", ")")
        val SHOWN = listOf("a", "b", "你", " ", "  ", "\n", "\r\n", "\t", "😀", "👨‍👩‍👧", "🇨🇳", "👍🏽", "é", "e\u0301", "한", "\$year", "\$\$", "\$no", "x".repeat(99))
        val SLOTS = listOf(
            SwipeSlot.First, SwipeSlot.Empty, SwipeSlot.Text.of("\$year\t年", ticked = true, label = "年\n"), SwipeSlot.Text("x y"), SwipeSlot.Command(KeyCommand.Copy),
            SwipeSlot.Command(KeyCommand.SelectAll, asText = true, label = "全"), SwipeSlot.Command(KeyCommand.StrokeZhe, asText = true),
        )
    }
}
