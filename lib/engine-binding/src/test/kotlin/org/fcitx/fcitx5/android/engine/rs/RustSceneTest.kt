/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import java.io.File
import kotlin.random.Random
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.input.editing.EditorTraits
import org.fcitx.fcitx5.android.input.scene.SceneA11y
import org.fcitx.fcitx5.android.input.scene.SceneGroups
import org.fcitx.fcitx5.android.scene.Box
import org.fcitx.fcitx5.android.scene.KeyNode
import org.fcitx.fcitx5.android.scene.KeyState
import org.fcitx.fcitx5.android.scene.Op
import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.Point
import org.fcitx.fcitx5.android.scene.Scene
import org.fcitx.fcitx5.android.scene.Shape
import org.fcitx.fcitx5.android.scene.layout.LayoutReader
import org.fcitx.fcitx5.android.scene.layout.Letters
import org.fcitx.fcitx5.android.scene.layout.MenuItem
import org.fcitx.fcitx5.android.scene.layout.Popup
import org.fcitx.fcitx5.android.scene.theme.Argb
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

/** scene_door.rs's doors; the rules themselves are held by the golden files of their crates' own tests. */
class RustSceneTest {
    @get:Rule
    val t = Told()

    private val random = Random(19)

    private fun one() = random.nextBoolean()

    private fun <T> few(of: List<T>): T? = if (one()) null else of.random(random)

    private fun action() = ACTIONS.random(random)

    private fun key(i: Int): KeyNode {
        val bounds = Box(i * 10.5, random.nextInt(3) * 20.25, i * 10.5 + 9.75, 80.0)
        val states = KeyState.entries.filterTo(LinkedHashSet()) { random.nextInt(4) == 0 }
        val actions = listOf("send", "long-press", "swipe-up", "double-tap").filter { one() }.associateWith { action() } +
            listOf("repeat" to "true", "swipe-axis" to "both", "preview" to "true", "preview" to "false", "long-press" to "panel-lock").filter { random.nextInt(4) == 0 }
        val popup = few(listOf("none", "list", "preset", "group", "t9"))?.let {
            Popup(it, few(listOf("a", ".")), List(random.nextInt(3)) { n -> "i$n" to null }, listOf("as-is" to "true", "transform-punctuation" to "false").filter { one() }.toMap())
        }
        val ops = if (one()) listOf(Op.Icon("x", bounds, Argb(0))) else emptyList()
        return KeyNode(
            listOf("q", "return", "k$i").random(random), random.nextInt(2), KINDS.random(random), few(listOf("shift", "lock", "space", "backspace", "return")), Shape.Rect(bounds), bounds, Shape.Rect(bounds),
            Point(0.0, 0.0), Point(0.0, 0.0), states, mapOf<Set<KeyState>, List<Op>>(states to ops), listOf("", "a11y_key_shift", "a11y_none", "a11y_key_panel_lock", "退格", "a11y_X").random(random), actions,
            few(listOf("q", "Q", "，", "")), few(listOf("1", "")), null, popup, List(random.nextInt(3)) { MenuItem("m$it", few(listOf("icon")), action()) },
            listOf("standard", "space", "delete", "return").random(random), few(listOf("full/q", "comma", "return", "pinyin9/2")), few(listOf(Letters.of("q w"), Letters.of("abc"))),
        )
    }

    private fun string(name: String): String? = name.takeIf { it != "a11y_none" && it != SceneA11y.LOCKED }?.let { "<$it>" }

    @Test
    fun whatAKeyDoes() = repeat(RUNS * 5) {
        val key = key(it % 8)
        val read = RustSceneBehavior.read(key)
        t += read.does
        t += read.swiped
        // one kept for another scene's key does what that one does
        val other = key(it % 8)
        if (read.of(other)) assertDoesAs(other, read)
        assertTrue(read.of(key))
        // and what the kept one does not tell apart changes nothing
        val drawnElse = other.but(
            id = key.id, kind = key.kind, role = key.role, actions = key.actions, label = key.label, popup = key.popup, menu = key.menu, sound = key.sound, shortcut = key.shortcut,
            letters = key.letters,
        )
        assertTrue(read.of(drawnElse))
        assertDoesAs(drawnElse, read)
    }

    private fun assertDoesAs(other: KeyNode, kept: RustSceneBehavior) {
        val read = RustSceneBehavior.read(other)
        assertEquals(read.does, kept.does)
        assertEquals(read.swiped, kept.swiped)
    }

    @Test
    fun aKeyKeptIsOfAllItDoes() = repeat(RUNS) {
        val a = key(0)
        val b = key(0)
        // one fact at a time from another key
        val with = listOf(
            a.but(id = b.id), a.but(kind = b.kind), a.but(role = b.role), a.but(actions = b.actions), a.but(label = b.label), a.but(popup = b.popup), a.but(menu = b.menu), a.but(sound = b.sound),
            a.but(shortcut = b.shortcut), a.but(letters = b.letters),
        )
        val read = RustSceneBehavior.read(a)
        for (w in with) if (read.of(w)) assertDoesAs(w, read)
    }

    private fun KeyNode.but(
        id: String = this.id, kind: String = this.kind, role: String? = this.role, actions: Map<String, String> = this.actions, label: String? = this.label, popup: Popup? = this.popup,
        menu: List<MenuItem> = this.menu, sound: String = this.sound, shortcut: String? = this.shortcut, letters: Letters? = this.letters, a11y: String = this.a11y,
    ) = KeyNode(id, copy, kind, role, shape, bounds, hit, anchor, up, states, faces, a11y, actions, label, alt, altRaw, popup, menu, sound, shortcut, letters)

    @Test
    fun whatAScreenReaderHears() = repeat(RUNS) {
        val keys = List(8, ::key)
        val (board, taps) = few(listOf("number", "symbols")) to few(listOf(SceneA11y.Taps(true, false), SceneA11y.Taps(false, true), SceneA11y.Taps(true, true)))
        for (k in keys) {
            val rust = RustSceneA11y.node(k, board, taps, ::string)
            t += rust.said
            t += rust.bounds
            t += listOf(rust.enabled, rust.clickable, rust.longClickable)
            t += RustSceneA11y.description(k, ::string)
        }
        // ids of their own
        fun named(keys: List<KeyNode>) = keys.mapIndexed { i, k -> k.but(id = "k$i") }
        val reader = RustToldKeys()
        var was = named(keys)
        repeat(4) { step ->
            // some keys as they were, some new, a key fewer or moved at times
            val now = named(was.map { if (one()) it else key(0) }).let { if (one()) it else it.drop(1) }
            if (step == 2) reader.forget()
            val changed = reader.changed(was, now, ::string)
            t += changed.states to changed.words
            was = now
        }
    }

    @Test
    fun aStringChangedUnderAKeyIsToldAgain() {
        val key = key(0).but(a11y = "a11y_key_space")
        val reader = RustToldKeys()
        reader.changed(listOf(key), listOf(key)) { "空格" }
        assertEquals(listOf(0), reader.changed(listOf(key), listOf(key)) { "空格，拼音" }.words)
    }

    @Test
    fun aPopupsNodes() = repeat(RUNS) {
        val scene = Scene(90.0, 80.0, emptyList(), List(8, ::key), emptyList(), Box(0.0, 0.0, 90.0, 80.0))
        val (left, top) = random.nextInt(9) to random.nextInt(9)
        val rust = RustSceneA11y.popupNodes(scene, left, top)
        t += rust.map { listOf(it.key, it.words, it.text, it.bounds.toList(), it.selected, it.enabled, it.image) }
        val (x, y) = random.nextDouble(100.0) to random.nextDouble(90.0)
        t += RustSceneA11y.popupAt(scene, left, top, x, y)
    }

    @Test
    fun aLayoutsGroups() {
        val dir = File(System.getProperty("scene.src"), "commonMain/layouts")
        val texts = dir.listFiles()!!.sorted().associate { it.nameWithoutExtension to it.readText() }
        val fragments = texts.mapNotNull { (id, t) -> (LayoutReader.fragment(t) as? Parsed.Ok)?.let { id to it.value } }.toMap()
        // also a layout of other groups, of none that fit, and of one that does not lean
        val others = texts.getValue("k14").let { t -> listOf(t.replaceFirst("letters=\"qw\"", "letters=\"q\""), t.replaceFirst("letters=\"qw\"", "letters=\"qw\" lean=\"off\"")) }
        var own = 0
        for (layout in (texts.values + others).mapNotNull { (LayoutReader.layout(it) as? Parsed.Ok)?.value }) {
            val groups = RustSceneGroups(layout, fragments)
            t += groups.ids to groups.written
            for (expected in listOf(NineKeyLetters.STANDARD, NineKeyLetters.G14, NineKeyLetters.G18, NineKeyLetters.NINE_SP)) {
                for (typist in SceneGroups.Typist.entries) {
                    val rust = groups.taken(expected, typist)
                    t += rust::class.simpleName
                    if (rust is SceneGroups.Taken.Own) {
                        own++
                        t += rust.letters to rust.written
                    }
                }
                t += RustSceneGroups.leaning(expected, groups)
                t += RustSceneGroups.leaning(expected, null)
            }
        }
        assertTrue("no layout's own groups", own > 0)
    }

    @Test
    fun aThemesScenes() {
        for (im in listOf(null, "", "engine-pinyin", "engine-t9", "engine-shuangpin", "engine-wubi", "engine-wubi#14", "engine-stroke", "engine-english", "keyboard-us", "rime")) for (f in listOf(null, "url")) {
            t += RustSceneTyping.scenes(im, f)
        }
        for (b in 0..15) EditorTraits(isUri = b and 1 != 0, isEmail = b and 2 != 0, isNumber = b and 4 != 0).let { t += RustSceneTyping.field(it, b and 8 != 0) }
    }

    private companion object {
        const val RUNS = 400
        val KINDS = listOf("letter", "function", "space", "enter", "symbol")
        val ACTIONS = listOf(
            "a", "，", "sym:KP_1", "layout:number", "layout:", "picker:", "picker:emoji", "commit:ab", "commit:", "code:U+00e9", "code:U+D800", "code:x", "keypad:3", "keypad:12", "caps", "caps:lock", "caps:x",
            "shortcut:copy", "emoji-search:on", "emoji-search:off", "emoji-search:x", "lang", "action:go", "what:ever", "",
        )
    }
}
