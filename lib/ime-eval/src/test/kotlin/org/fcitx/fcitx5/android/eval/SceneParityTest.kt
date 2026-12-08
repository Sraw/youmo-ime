/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.input.editing.EditorTraits
import org.fcitx.fcitx5.android.input.scene.KeyA11y
import org.fcitx.fcitx5.android.input.scene.KeySpeech
import org.fcitx.fcitx5.android.input.scene.SceneA11y
import org.fcitx.fcitx5.android.input.scene.SceneAction
import org.fcitx.fcitx5.android.input.scene.SceneBehavior
import org.fcitx.fcitx5.android.input.scene.SceneGroups
import org.fcitx.fcitx5.android.input.scene.SceneTyping
import org.fcitx.fcitx5.android.scene.Box
import org.fcitx.fcitx5.android.scene.engine.Env
import org.fcitx.fcitx5.android.scene.KeyNode
import org.fcitx.fcitx5.android.scene.KeyState
import org.fcitx.fcitx5.android.scene.Op
import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.Point
import org.fcitx.fcitx5.android.scene.Scene
import org.fcitx.fcitx5.android.scene.Shape
import org.fcitx.fcitx5.android.scene.engine.SceneBuilder
import org.fcitx.fcitx5.android.scene.engine.TextMeasurer
import org.fcitx.fcitx5.android.scene.engine.TextMetrics
import org.fcitx.fcitx5.android.scene.layout.LayoutReader
import org.fcitx.fcitx5.android.scene.layout.Letters
import org.fcitx.fcitx5.android.scene.layout.MenuItem
import org.fcitx.fcitx5.android.scene.layout.Popup
import org.fcitx.fcitx5.android.scene.theme.Argb
import org.fcitx.fcitx5.android.scene.theme.ThemeReader
import org.junit.Test
import java.io.File

/**
 * The Rust board crate's golden files for what a drawn key does and how a screen reader finds it, of every built-in keyboard's
 * keys and those keys changed; a layout's letter groups; a theme's scenes.
 * contract: read by lib/engine-rs/board/tests/scene_parity.rs, which has the same state and answers.
 */
class SceneParityTest : KeyParity(SEED, "panels") {

    @Test
    fun kotlinSceneKeysAsTheGoldenFilesSay() {
        check("scene-behavior", { nodeCase() }, { f -> behavior(node(f)) }, cases = 4000)
        check("scene-a11y", { nodeCase() + pick(listOf(NONE, "number", "symbols", "k14")) + ints(0..3) }, ::a11y, cases = 4000)
        check("scene-told", { listOf(told(), told()) }, ::changes, cases = 800)
        check("scene-popup-a11y", ::popupCase, ::popup, cases = 1500)
        check("scene-groups", ::groupsCase, ::groups, cases = 2000)
        check("scene-typing", { listOf(pick(METHODS)) + ints(0..1, 0..1, 0..1, 0..1) }, ::typing, cases = 400)
    }

    private val dir = File("../keyboard-scene/src")

    /** Every key of the built-in keyboards, as a line's fields. */
    private val drawn: List<List<String>> by lazy {
        val theme = (ThemeReader.theme(File(dir, "commonTest/data/material-light.xml").readText()) as Parsed.Ok).value
        val measurer = TextMeasurer { text, _, _, size -> (text.length * size / 2).let { TextMetrics(it, Box(0.0, -size, it, 0.0), -size, size * 0.3) } }
        val (fragments, layouts) = File(dir, "commonMain/layouts").listFiles()!!.filter { it.extension == "xml" }.sortedBy { it.name }.map { it.readText() }.partition { "<fragment" in it }
        val included = fragments.map { (LayoutReader.fragment(it) as Parsed.Ok).value }.associateBy { it.id }
        layouts.flatMap { l ->
            (SceneBuilder(theme, Env(1080.0, 720.0, 2.625), measurer).build((LayoutReader.layout(l) as Parsed.Ok).value, included) as Parsed.Ok).value.keys.map(::fields)
        }
    }

    private fun fields(k: KeyNode) = listOf(
        k.id, k.role ?: NONE, k.kind, k.label ?: NONE, k.a11y, k.alt ?: NONE, k.states.joinToString(BAR) { it.name },
        k.actions.entries.joinToString(BAR) { "${it.key}=${it.value}" }, k.sound, k.shortcut ?: NONE, k.letters?.toString() ?: NONE,
        k.popup?.let { p -> listOf(p.from, p.preset ?: NONE, p.items.joinToString(DOT) { it.first }, p.options.entries.joinToString(DOT) { "${it.key}=${it.value}" }).joinToString(BAR) } ?: NONE,
        k.menu.joinToString(BAR) { listOf(it.label, it.icon ?: NONE, it.action).joinToString(DOT) },
        with(k.bounds) { listOf(left, top, right, bottom) }.joinToString(BAR),
    )

    // one as drawn in some states, half of them with a thing or two another's
    private fun nodeCase(): List<String> {
        val k = pick(drawn).toMutableList()
        k[STATES] = KeyState.entries.filter { random.nextInt(5) == 0 }.joinToString(BAR) { it.name }
        if (random.nextBoolean()) repeat(random.nextInt(1, 4)) {
            val at = random.nextInt(1, STATES + 7)
            if (at != STATES) k[at] = pick(MORE[at].orEmpty() + pick(drawn)[at])
        }
        return k
    }

    private fun list(s: String, by: String = BAR) = s.split(by).filter { it.isNotEmpty() }

    private fun pairs(s: String, by: String = BAR) = list(s, by).associate { it.substringBefore('=') to it.substringAfter('=') }

    private fun orNull(s: String) = s.takeIf { it != NONE }

    private fun node(f: List<String>): KeyNode {
        val states = list(f[STATES]).map(KeyState::valueOf).toSet()
        val bounds = f[13].split(BAR).map(String::toDouble).let { Box(it[0], it[1], it[2], it[3]) }
        val popup = orNull(f[11])?.split(BAR)?.let { p -> Popup(p[0], orNull(p[1]), list(p[2], DOT).map { it to null }, pairs(p[3], DOT)) }
        val menu = list(f[12]).map { m -> m.split(DOT).let { MenuItem(it[0], orNull(it[1]), it[2]) } }
        return key(f[0], bounds, states, emptyList(), f[4], f[3], KeyFields(orNull(f[1]), f[2], orNull(f[5]), pairs(f[7]), f[8], orNull(f[9]), orNull(f[10])?.let { Letters(it.split(' ')) }, popup, menu))
    }

    private class KeyFields(
        val role: String? = null, val kind: String = "letter", val alt: String? = null, val actions: Map<String, String> = emptyMap(), val sound: String = "standard",
        val shortcut: String? = null, val letters: Letters? = null, val popup: Popup? = null, val menu: List<MenuItem> = emptyList(),
    )

    private fun key(id: String, bounds: Box, states: Set<KeyState>, ops: List<Op>, a11y: String, label: String, more: KeyFields = KeyFields()) = KeyNode(
        id, 0, more.kind, more.role, Shape.Rect(bounds), bounds, Shape.Rect(bounds), Point(0.0, 0.0), Point(0.0, 0.0),
        states = states, faces = mapOf(states to ops), a11y = a11y, actions = more.actions, label = orNull(label), alt = more.alt,
        popup = more.popup, menu = more.menu, sound = more.sound, shortcut = more.shortcut, letters = more.letters,
    )

    private fun act(a: SceneAction?): String = when (a) {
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
        is SceneAction.EmojiSearch -> "EmojiSearch ${a.arg == "on"}"
        is SceneAction.Command -> "Command ${a.name}"
        is SceneAction.Placeholder -> "Placeholder ${a.name}"
        is SceneAction.Group -> "Group ${a.letters}"
    }

    private fun behavior(k: KeyNode): List<Any?> {
        val b = SceneBehavior.of(k)
        val popup = when (val p = b.popup) {
            null -> null
            is SceneBehavior.LongPopup.Preset -> "Preset ${p.label} ${p.transformPunctuation}"
            is SceneBehavior.LongPopup.Listed -> "Listed ${p.items.joinToString(" ")} ${p.asIs}"
            is SceneBehavior.LongPopup.Letters -> "Letters ${p.letters}"
            is SceneBehavior.LongPopup.Composed -> "Composed ${p.from}"
        }
        return listOf(
            b.id, b.role, act(b.press), act(b.longPress), b.repeat, act(b.swipe), act(b.doubleTap), b.bubble?.let { "${it.content}$BAR${it.corner}" }, popup,
            b.menu.joinToString(BAR) { "${it.label} ${it.icon} ${act(it.action)}" }, b.sound, b.systemSound, b.bothWays, b.shortcut, b.types,
        )
    }

    // the app's strings made up: not every name has one
    private fun string(name: String) = "<$name>".takeIf { name.length % 4 != 0 }

    private fun a11y(f: List<String>): List<Any?> {
        val taps = f[15].toInt().takeIf { it > 0 }?.let { SceneA11y.Taps(it != 1, it != 2) }
        val n = SceneA11y.node(node(f), orNull(f[14]), taps, ::string)
        return said(n.said) + n.bounds.joinToString(" ") + shown(n)
    }

    private fun said(s: KeySpeech) = listOf(s.text, s.description, s.resourceName, s.state, s.alt, s.id, s.enabled, s.longClick)

    private fun shown(n: KeyA11y) = listOf(n.enabled, n.clickable, n.longClickable, n.clicks, n.longClicks)

    // a key's id, copy, state and words
    private fun told() = listOf("a", "b", "c", "d").shuffled(random).take(random.nextInt(0, 5)).joinToString(" ") { "$it${random.nextInt(0, 2)}${random.nextInt(0, 3)}${random.nextInt(0, 2)}" }

    private fun changes(f: List<String>): List<Any?> {
        val (was, now) = f.map { l -> list(l, " ").map { SceneA11y.Told(it.take(1), it[1].digitToInt(), TOLD[it[2].digitToInt()], it.drop(3)) } }
        val c = SceneA11y.changed(was, now)
        return listOf(c.states.joinToString(" "), c.words.joinToString(" "))
    }

    // keys beside each other, some without words; the room round them, the finger
    private fun popupCase() = listOf(List(random.nextInt(1, 6)) { i ->
        "${i * 40 + random.nextInt(0, 8) / 4.0} ${random.nextInt(0, 80) / 4.0} ${pick(listOf("-", "字", "a"))} ${pick(listOf("-", "b"))} ${random.nextInt(0, 8)}"
    }.joinToString(BAR)) + ints(0..9, 0..9, -5..240, -5..80)

    private fun popup(f: List<String>): List<Any?> {
        val keys = f[0].split(BAR).map { k ->
            val p = k.split(' ')
            val flags = p[4].toInt()
            val (x, y) = p.take(2).map(String::toDouble)
            val bounds = Box(x, y, x + 40, y + 48)
            val states = setOfNotNull(KeyState.Selected.takeIf { flags and 1 == 1 }, KeyState.Disabled.takeIf { flags and 2 == 2 })
            val ops = listOf(if (flags and 4 == 4) Op.Icon("x", bounds, Argb(0)) else Op.Fill(Shape.Rect(bounds), Argb(0)))
            key("k", bounds, states, ops, p[2].takeIf { it != "-" }.orEmpty(), if (p[3] == "-") NONE else p[3])
        }
        val scene = Scene(240.0, 60.0, emptyList(), keys, emptyList())
        val (left, top) = f.slice(1..2).map(String::toInt)
        val nodes = SceneA11y.popupNodes(scene, left, top).joinToString(BAR) {
            listOf(it.key, it.words, it.text, it.bounds.joinToString(" "), it.selected, it.enabled, it.image).joinToString(" ")
        }
        return listOf(nodes, SceneA11y.popupAt(scene, left, top, f[3].toDouble(), f[4].toDouble()), SceneA11y.at(scene, f[3].toDouble(), f[4].toDouble()))
    }

    // a to z in groups, the 14 or 18 keys' as often, a letter lost or twice now and then; some keys in a fragment
    private fun groupsCase(): List<String> {
        val built = pick(listOf(null, NineKeyLetters.G14, NineKeyLetters.G18))
        val groups = built?.tag()?.split(',')?.let { if (random.nextBoolean()) it.shuffled(random) else it } ?: buildList {
            var rest = ('a'..'z').joinToString("").let { if (random.nextBoolean()) it.toList().shuffled(random).joinToString("") else it }
            while (rest.isNotEmpty()) rest = random.nextInt(1, 6).let { n -> rest.also { add(it.take(n)) }.drop(n) }
        }
        val changed = when (random.nextInt(24)) {
            in 0..3 -> groups.drop(1) + pick(listOf("q", "ab", groups[1]))
            // more than a keyboard has
            4 -> List(4) { groups }.flatten()
            else -> groups
        }
        val keys = changed.map { g -> (if (g.length > 2 && random.nextInt(4) == 0) g.take(2) + " " + g.drop(2) else g) + pick(listOf("", "", "", "-", "+")) }
        return listOf(keys.joinToString(",")) + "${random.nextInt(0, keys.size)}" + ints(0..2, 0..1)
    }

    private fun groups(f: List<String>): List<Any?> {
        val keys = f[0].split(',').mapIndexed { i, g ->
            val lean = if (g.endsWith('-')) " lean=\"off\"" else if (g.endsWith('+')) " lean=\"on\"" else ""
            "<key id=\"k$i\" label=\"x\" letters=\"${g.trimEnd('-', '+')}\"$lean/>"
        }
        val at = f[1].toInt()
        val row = { some: List<String> -> "<row>${some.joinToString("")}</row>" }
        val layout = when (val l = LayoutReader.layout("<keyboard $XMLNS id=\"t\" name=\"t\" family=\"grouped\" columns=\"100\">${row(keys.drop(at))}<include src=\"f\"/><include src=\"g\"/></keyboard>")) {
            is Parsed.Ok -> l.value
            is Parsed.Failed -> return listOf("unread")
        }
        val fragments = if (at == 0) emptyMap() else mapOf("f" to (LayoutReader.fragment("<fragment $XMLNS id=\"f\">${row(keys.take(at))}</fragment>") as Parsed.Ok).value)
        val expected = listOf(NineKeyLetters.G14, NineKeyLetters.G18, NineKeyLetters.STANDARD)[f[2].toInt()]
        val taken = when (val t = SceneGroups.taken(layout, expected, f[3] == "1", fragments)) {
            SceneGroups.Taken.BuiltIn -> "BuiltIn"
            is SceneGroups.Taken.Own -> "Own ${t.letters.tag()}"
            is SceneGroups.Taken.Refused -> "Refused " + when {
                "make no keyboard" in t.why -> "NoKeyboard"
                "pinyin's alone" in t.why -> "NotPinyin"
                else -> "Another"
            }
        }
        val lists = listOf(SceneGroups.of(layout, fragments), SceneGroups.written(layout, fragments), SceneGroups.ids(layout, fragments))
        return lists.map { it.joinToString(",") } + listOf(SceneGroups.leaningOf(expected, layout, fragments), SceneGroups.leaningOf(expected, null)).map { it.sorted().joinToString(",") } + taken
    }

    private fun typing(f: List<String>): List<Any?> {
        val field = SceneTyping.field(EditorTraits(isUri = f[1] == "1", isEmail = f[2] == "1", isNumber = f[3] == "1"), f[4] == "1")
        return listOf(field, SceneTyping.scenes(orNull(f[0]), field).joinToString(" "))
    }

    private companion object {
        const val SEED = 20261211
        const val NONE = "∅"
        const val BAR = "¦"
        const val DOT = "§"
        const val STATES = 6
        const val XMLNS = "xmlns=\"https://youmo-ime/layout/1\""
        val TOLD = listOf(null, SceneA11y.SHIFT_ONCE, SceneA11y.CAPS_LOCK)
        val METHODS = listOf(NONE, "", "engine-wubi#x", "engine-unknown", "engine-pinyin#keys", "engine-shuangpin#nine", InputMethodCatalog.T9, InputMethodCatalog.STROKE, InputMethodCatalog.ENGLISH) + InputMethodCatalog.TABLES.keys.sorted()

        // by field: what no built-in key has
        val MORE = mapOf(
            1 to listOf("shift", "lock", "comma"),
            3 to listOf(NONE, "", "x"),
            4 to listOf("", "a11y_key_shift", "a11y_key_lock", "a11y_Key", "a11y_", "字"),
            5 to listOf("", "1"),
            7 to listOf(
                "send=a¦long-press=panel-lock", "send=commit:.com¦preview=on¦swipe-up=keypad:7", "send=code:U+1F600¦preview=on¦repeat=true", "send=launch:x", "preview=off",
                "send=keypad:5¦preview=on¦swipe-up=code:U+FF0C¦swipe-axis=both", "send=sym:Tab¦double-tap=caps:lock¦preview=on¦swipe-up=lang", "long-press=picker:¦swipe-up=layout:Symbol",
            ),
            8 to listOf("delete", "return", "space"),
            9 to listOf(NONE, "shift", "lang", "fn/space", "fn/none", "g14/qw"),
            10 to listOf("pq rs"),
            11 to listOf("none¦∅¦¦", "group¦∅¦¦", "list¦∅¦a§你好¦as-is=true", "list¦∅¦a¦", "preset¦.¦¦transform-punctuation=false", "preset¦∅¦¦", "roots¦∅¦¦"),
            12 to listOf("符号§∅§picker:Symbol¦x§icon§launch:x"),
        )
    }
}
