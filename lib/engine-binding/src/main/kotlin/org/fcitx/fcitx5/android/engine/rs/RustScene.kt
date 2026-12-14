/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.core.CoreLog
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.rs.ffi.RsNineKeys
import org.fcitx.fcitx5.android.input.editing.EditorTraits
import org.fcitx.fcitx5.android.input.scene.KeyA11y
import org.fcitx.fcitx5.android.input.scene.KeySpeech
import org.fcitx.fcitx5.android.input.scene.PopupA11y
import org.fcitx.fcitx5.android.input.scene.SceneA11y
import org.fcitx.fcitx5.android.input.scene.SceneAction
import org.fcitx.fcitx5.android.input.scene.SceneBehavior
import org.fcitx.fcitx5.android.input.scene.SceneBehavior.LongPopup
import org.fcitx.fcitx5.android.input.scene.SceneGroups
import org.fcitx.fcitx5.android.input.scene.SceneTyping
import org.fcitx.fcitx5.android.scene.KeyNode
import org.fcitx.fcitx5.android.scene.Op
import org.fcitx.fcitx5.android.scene.Scene
import org.fcitx.fcitx5.android.scene.keys.KeyId
import org.fcitx.fcitx5.android.scene.layout.Fragment
import org.fcitx.fcitx5.android.scene.layout.Include
import org.fcitx.fcitx5.android.scene.layout.Key
import org.fcitx.fcitx5.android.scene.layout.Layout
import org.fcitx.fcitx5.android.scene.layout.Row
import org.fcitx.fcitx5.android.scene.theme.SoundKey

// What a drawn key does and says, a layout's groups and a theme's scenes by the board crate's `scene_behavior`, `a11y_tree`,
// `scene_groups` and `scene_typing` through scene_door.rs, as ime-core's of each name; on any thread.

private fun Packed.pairs(values: Collection<Pair<String, String>>) = apply {
    number(values.size)
    values.forEach { text(it.first).text(it.second) }
}

// scene_door.rs's `In::key`: what its rules read of a drawn key
private fun Packed.key(k: KeyNode) = apply {
    text(k.id).number(k.copy).text(k.kind).text(k.role).text(k.label).text(k.alt).text(k.a11y)
    number(k.states.sumOf { 1 shl it.ordinal })
    k.bounds.let { number(it.left).number(it.top).number(it.right).number(it.bottom) }
    flag(k.faces[k.states]?.any { it is Op.Icon } == true)
    pairs(k.actions.toList())
    text(k.letters?.toString())
    val p = k.popup
    text(p?.from)
    if (p != null) text(p.preset).texts(p.items.map { it.first }).pairs(p.options.toList())
    number(k.menu.size)
    k.menu.forEach { text(it.label).text(it.icon).text(it.action) }
    text(k.sound).text(k.shortcut)
}

private fun Packed.keys(keys: List<KeyNode>) = apply {
    number(keys.size)
    keys.forEach { key(it) }
}

/** What a drawn key does, as [SceneBehavior.of]; [swiped] what its swipe types ([SceneBehavior.typed]), null for none. A key does nothing where the library did not load, and none is drawn. */
class RustSceneBehavior private constructor(private val node: KeyNode, val does: SceneBehavior, val swiped: String?) {
    /** Whether [node], of a scene made since, does the same: asked at each finger down, nothing crosses. */
    fun of(node: KeyNode): Boolean {
        val n = this.node
        return n === node || n.id == node.id && n.role == node.role && n.kind == node.kind && n.label == node.label && n.shortcut == node.shortcut &&
            n.sound == node.sound && n.letters == node.letters && n.actions == node.actions && n.popup == node.popup && n.menu == node.menu
    }

    companion object {
        fun read(node: KeyNode): RustSceneBehavior {
            val read = KeyPolicyDoor.ask(120) { key(node) }
                ?: return RustSceneBehavior(node, SceneBehavior(node.id, node.role, null, null, false, null, null, null, null, emptyList(), SoundKey.LETTER, SoundKey.LETTER, false, node.shortcut), null)
            return read.run {
                val a = node.actions
                // a function key's long press and swipe are not read
                val function = node.shortcut?.let(KeyId::of)?.isFunction == true
                val (press, longPress) = action(a["send"]) to action(a["long-press"].takeIf { !function })
                val (swipe, doubleTap) = action(a["swipe-up"].takeIf { !function }) to action(a["double-tap"])
                val (repeat, bothWays) = flag() to flag()
                val swiped = text()
                val (content, corner) = text() to text()
                val (sound, system) = SoundKey.entries[number()] to SoundKey.entries[number()]
                val menu = List(number()) { i -> node.menu[i].let { SceneBehavior.MenuChoice(it.label, it.icon, action(it.action)) } }
                val does = SceneBehavior(
                    node.id, node.role, press, longPress, repeat, swipe, doubleTap, content?.let { SceneBehavior.Bubble(it, corner) }, popup(), menu,
                    sound, system, bothWays, node.shortcut,
                )
                RustSceneBehavior(node, does, swiped)
            }
        }

        // a theme author's only clue to an action misspelt
        private fun Packed.Reader.action(written: String?): SceneAction? =
            action().also { if (it == null && written != null) CoreLog.e("scene action: \"$written\" is none the app has") }

        private fun Packed.Reader.action(): SceneAction? = when (number()) {
            0 -> null
            1 -> SceneAction.Key(text()!!)
            2 -> SceneAction.Sym(text()!!)
            3 -> SceneAction.Layout(text()!!)
            4 -> SceneAction.Picker(text())
            5 -> SceneAction.Commit(text()!!)
            6 -> SceneAction.Code(number())
            7 -> SceneAction.Keypad(number())
            8 -> SceneAction.Caps(flag())
            9 -> SceneAction.Shortcut(text()!!)
            10 -> SceneAction.EmojiSearch(if (flag()) "on" else "off")
            11 -> SceneAction.Command(text()!!)
            12 -> SceneAction.Placeholder(text()!!)
            else -> SceneAction.Group(text()!!)
        }

        private fun Packed.Reader.popup(): LongPopup? = when (number()) {
            0 -> null
            1 -> LongPopup.Preset(text()!!, flag())
            2 -> flag().let { asIs -> LongPopup.Listed(all { text()!! }, asIs) }
            3 -> LongPopup.Letters(text()!!)
            else -> LongPopup.Composed(text()!!)
        }
    }
}

/** [SceneA11y], asked by a screen reader alone. */
object RustSceneA11y {
    // the app strings the keys' words are made of, as [string] has them
    private fun strings(keys: List<KeyNode>, string: (String) -> String?): List<Pair<String, String>> =
        KeyPolicyDoor.ask(121) { text(null).keys(keys) }?.all { text()!! }.orEmpty().mapNotNull { name -> string(name)?.let { name to it } }

    /** [SceneA11y.node]; a key says its label where the library did not load. */
    fun node(key: KeyNode, board: String?, taps: SceneA11y.Taps?, string: (String) -> String?): KeyA11y {
        val read = KeyPolicyDoor.ask(122) {
            text(board).pairs(strings(listOf(key), string)).flag(taps != null)
            if (taps != null) flag(taps.enabled).flag(taps.longClickable)
            key(key)
        }
        val label = key.label.orEmpty()
        return read?.run {
            val said = KeySpeech(text()!!, text()!!, text(), text(), text(), key.id, flag(), text())
            KeyA11y(said, bounds(), flag(), flag(), flag())
        } ?: KeyA11y(KeySpeech(label, label, null, null, null, key.id, false), IntArray(4), enabled = false, clickable = false, longClickable = false)
    }

    /** [SceneA11y.of]'s description. */
    fun description(key: KeyNode, string: (String) -> String?): String = node(key, null, null, string).said.description

    /** [SceneA11y.popupNodes]. */
    fun popupNodes(scene: Scene, left: Int, top: Int): List<PopupA11y> = KeyPolicyDoor.ask(124) { number(left).number(top).keys(scene.keys) }
        ?.all { PopupA11y(number(), text()!!, text()!!, bounds(), flag(), flag(), flag()) }.orEmpty()

    /** [SceneA11y.popupAt]. */
    fun popupAt(scene: Scene, left: Int, top: Int, x: Double, y: Double): Int =
        KeyPolicyDoor.ask(125) { number(x).number(y).number(left).number(top).keys(scene.keys) }?.number() ?: -1

    private fun Packed.Reader.bounds() = IntArray(4) { number() }
}

/** What a screen reader was told of the keys of one keyboard, only those that changed sent to Rust; main thread only. Nothing is told where the library did not load. */
class RustToldKeys {
    // [name]: the app string it says, [plain] without one
    private class Told(val key: KeyNode, val state: String?, val name: String?, val plain: String, string: (String) -> String?) {
        val description = name?.let(string) ?: plain

        // all that a11y_tree.rs's `state` and `named` read
        fun says(k: KeyNode) = key === k || key.role == k.role && key.states == k.states && key.label == k.label &&
            key.a11y == k.a11y && key.actions["long-press"] == k.actions["long-press"]
    }

    private var told: List<Told> = emptyList()

    /** No screen reader is on. */
    fun forget() {
        told = emptyList()
    }

    /** [SceneA11y.changed] to [keys] from those told last, or from [before] where a screen reader came on since. */
    fun changed(before: List<KeyNode>, keys: List<KeyNode>, string: (String) -> String?): SceneA11y.Changes {
        if (told.isEmpty()) told = tell(before, before.map { null }, string)
        val was = keys.mapIndexed { i, k ->
            told.getOrNull(i)?.takeIf { it.key.id == k.id && it.key.copy == k.copy } ?: told.firstOrNull { it.key.id == k.id && it.key.copy == k.copy }
        }
        val now = tell(keys, was, string)
        told = now
        fun those(change: (Told, Told) -> Boolean) = now.indices.filter { i -> was[i]?.let { change(it, now[i]) } == true }
        return SceneA11y.Changes(those { w, n -> w.state != n.state }, those { w, n -> w.description != n.description })
    }

    // a string is asked for each time: the keyboard's own words may change under a key
    private fun tell(keys: List<KeyNode>, was: List<Told?>, string: (String) -> String?): List<Told> {
        val same = keys.mapIndexed { i, k -> was[i]?.takeIf { it.says(k) } }
        val read = KeyPolicyDoor.ask(123) { keys(keys.filterIndexed { i, _ -> same[i] == null }) } ?: return emptyList()
        return keys.mapIndexed { i, k ->
            same[i]?.let { Told(k, it.state, it.name, it.plain, string) } ?: Told(k, read.text(), read.text(), read.text()!!, string)
        }
    }
}

/** The letter groups of a [layout] read, as [SceneGroups]. A layout's are the built-in ones where the library did not load. */
class RustSceneGroups(layout: Layout, fragments: Map<String, Fragment>) {
    private val keys: List<Key> = layout.parts.flatMap { part ->
        when (part) {
            is Row -> listOf(part)
            is Include -> fragments[part.src]?.rows.orEmpty()
        }
    }.flatMap { row -> row.cells.filterIsInstance<Key>() }.filter { it.letters != null }

    /** [SceneGroups.ids]. */
    val ids: List<String> get() = keys.map { it.id }

    /** [SceneGroups.written]. */
    val written: List<String> get() = keys.map { it.letters!!.rows.joinToString(" ") }

    private fun Packed.groups() = apply {
        number(keys.size)
        keys.forEach { text(it.id).text(it.letters!!.group).text(it.letters!!.rows.joinToString(" ")).flag(it.leans) }
    }

    /** [SceneGroups.taken]. */
    fun taken(expected: NineKeyLetters, own: Boolean): SceneGroups.Taken = when (val told = KeyPolicyDoor.ask(126) { groups().nineKeys(expected).flag(own) }?.number()) {
        null, 0 -> SceneGroups.Taken.BuiltIn
        1 -> written.let { SceneGroups.Taken.Own(NineKeyLetters.custom(it), it) }
        else -> SceneGroups.Taken.Refused("the layout's groups ${keys.joinToString(",") { it.letters!!.group }} ${REFUSED[told - 2]}; ${expected.tag()} kept")
    }

    companion object {
        // scene_groups.rs's `Refused`, logged
        private val REFUSED = listOf("make no keyboard", "are another keyboard's", "are its own, pinyin's alone")

        private fun Packed.nineKeys(letters: NineKeyLetters) = apply {
            when (val k = rsNineKeys(letters)) {
                is RsNineKeys.Named -> text(k.name)
                is RsNineKeys.Nine -> text(null).flag(false).texts(k.groups)
                is RsNineKeys.Custom -> text(null).flag(true).texts(k.groups)
            }
        }

        /** [SceneGroups.leaningOf]; [layout] null: none read. */
        fun leaning(letters: NineKeyLetters, layout: RustSceneGroups?): Set<String> = KeyPolicyDoor.ask(127) {
            flag(layout != null)
            layout?.run { groups() }
            nineKeys(letters)
        }?.all { text()!! }.orEmpty().toSet()
    }
}

/** [SceneTyping]; a theme's scenes are none where the library did not load. */
object RustSceneTyping {
    /** [SceneTyping.scenes]. */
    fun scenes(uniqueName: String?, field: String?): Set<String> = KeyPolicyDoor.ask(128) { text(uniqueName).text(field) }?.all { text()!! }.orEmpty().toSet()

    /** [SceneTyping.field]. */
    fun field(traits: EditorTraits, password: Boolean): String? =
        KeyPolicyDoor.ask(129) { flag(traits.isUri).flag(traits.isEmail).flag(traits.isNumber).flag(password) }?.text()
}
