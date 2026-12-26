/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.theme

import org.fcitx.fcitx5.android.scene.KeyState
import org.fcitx.fcitx5.android.scene.engine.Env
import org.fcitx.fcitx5.android.scene.engine.ExpandedKey
import org.fcitx.fcitx5.android.scene.engine.FixedMeasurer
import org.fcitx.fcitx5.android.scene.engine.SceneBuilder
import org.fcitx.fcitx5.android.scene.layout.Fragment
import org.fcitx.fcitx5.android.scene.layout.Layout
import org.fcitx.fcitx5.android.scene.rules.SplitKeyboard

/**
 * Whether a theme leaves a key that typing needs blank, asked of the engine itself ([SceneBuilder.blanks]) so it is what
 * the keyboard would draw. The app's import asks it (ThemePackCheck); the theme maker's save asks scene's `blank_keys`.
 * An image that shows nothing still passes: only its header is read at import.
 */
object BlankKeys {

    val REQUIRED_ROLES = setOf("shift", "backspace", "space", "enter")

    /** [id] the app's file's it is drawn as (`emoticon`, whose `<keyboard id>` is `emoji`), [base] a layout's `based-on`. */
    class Board(val layout: Layout, val fragments: Map<String, Fragment> = emptyMap(), val id: String = layout.id, val base: String? = null)

    data class Blank(val board: String, val key: String, val scenes: Set<String>, val states: Set<KeyState>) {
        override fun toString() = if (board == "*") "too many scenes together to check" else "$board/$key" + scenes.sorted().joinToString("") { " @$it" } + states.joinToString("") { ":" + it.xml }
    }

    // any other scene a theme names (im=…, field=…) is typed
    private val FORMS = listOf("compact", "landscape", "floating", "split", "one-handed", "dark", "flat")

    val TOO_MANY = Blank("*", "*", emptySet(), emptySet())

    /** Bumped when what is found changes: a pack checked under another rule is checked again (the app's stamp). */
    const val RULE = 5

    // a theme past it is refused (TOO_MANY), never let through half asked
    private const val MAX_SCENE_SETS = 512

    // scene sets a board is asked in × state sets × the selectors each is asked of: refused past it too
    private const val MAX_WORK = 1_000_000L

    private const val DECIDING = 3

    /**
     * Exact, not sampled: the styles that win a key's face and hide its words and icon win them too in the scenes and
     * states those three name together, so the sets tried are the unions of at most three styles' sets that can be at once.
     * Stricter than the keyboard: a required key is tried in every state the styles name, even one its role never enters.
     */
    fun find(theme: Theme, boards: List<Board>, limit: Int = 1): List<Blank> {
        val deciding = theme.styles.filter { "fill" in it.values || "hidden" in it.values || "sticker" in it.values }
            .flatMap { it.selectors }.filter { it.widget == "key" }
        val sceneSets = unions(deciding.map { it.scenes }.toSet(), ::possible) ?: return listOf(TOO_MANY)
        val stateSets = unions(deciding.map { sel -> sel.states.mapNotNullTo(HashSet()) { KeyState.of(it) } - KeyState.Pressed }.toSet())
            ?: return listOf(TOO_MANY)
        // each board with the scenes it is asked in: a board's own @keyboard= is always on, so a set of none and the set
        // of its own are asked once
        val seen = HashSet<Pair<String, Set<String>>>()
        val asked = sceneSets.flatMap { scenes ->
            val named = scenes.firstOrNull { it.startsWith(KEYBOARD) }?.removePrefix(KEYBOARD)
            val rest = scenes.filterTo(HashSet()) { !it.startsWith(KEYBOARD) }
            boards.filter { b -> (named == null || named == b.layout.id || named == b.base) && seen.add(b.id to rest) }
                .map { Triple(it, scenes, rest) }
        }
        val selectors = theme.styles.sumOf { s -> s.selectors.count { it.widget == "key" } }
        if (asked.size.toLong() * stateSets.size * selectors > MAX_WORK * boards.size) return listOf(TOO_MANY)
        // the versions share their styles (only colours differ): one is asked
        val cascades = Cascades(theme)
        val out = ArrayList<Blank>()
        // by [Board.id]: emoticon.xml's <keyboard id> is emoji's
        val expanded = HashMap<String, HashMap<List<Any>, List<ExpandedKey>>>()
        for ((b, scenes, rest) in asked) {
            val builder = SceneBuilder(theme, env(rest, b.layout.id, b.base), FixedMeasurer, cascades = cascades)
            for ((key, states) in builder.blanks(b.layout, b.fragments, REQUIRED_ROLES, stateSets, expanded.getOrPut(b.id) { HashMap() })) {
                out += Blank(b.id, key.key.id, scenes, states)
                if (out.size >= limit) return out
            }
        }
        return out
    }

    // null past MAX_SCENE_SETS, found as they are made (a theme of many scenes stops here, not after making them all)
    private fun <T> unions(sets: Set<Set<T>>, possible: (Set<T>) -> Boolean = { true }): List<Set<T>>? {
        val each = sets.filter { it.isNotEmpty() && possible(it) }
        val out = linkedSetOf(emptySet<T>())
        var last: List<Set<T>> = listOf(emptySet())
        repeat(DECIDING) {
            val next = ArrayList<Set<T>>()
            for (u in last) {
                for (s in each) {
                    val v = u + s
                    if (possible(v) && out.add(v)) {
                        next += v
                        if (out.size > MAX_SCENE_SETS) return null
                    }
                }
            }
            last = next
        }
        return out.toList()
    }

    // one value of each typed scene; floating, split and one-handed apart (a floating keyboard is never split)
    private fun possible(scenes: Set<String>): Boolean {
        val typed = scenes.filter { '=' in it }
        if (typed.map { it.substringBefore('=') }.toSet().size < typed.size) return false
        return scenes.count { it == "floating" || it == "split" || it == "one-handed" } <= 1
    }

    private const val KEYBOARD = "keyboard="

    private fun env(scenes: Set<String>, board: String, base: String?) = Env(
        width = WIDTH,
        height = HEIGHT,
        density = DENSITY,
        landscape = "landscape" in scenes,
        compact = "compact" in scenes,
        floating = if ("floating" in scenes) 1.0 else null,
        split = "split" in scenes,
        oneHanded = if ("one-handed" in scenes) SplitKeyboard.Dock.LEFT else SplitKeyboard.Dock.FULL,
        dark = "dark" in scenes,
        flat = "flat" in scenes,
        typed = scenes.filterTo(HashSet()) { it !in FORMS },
        board = board,
        base = base,
    )

    // the sizes do not change what is styled, only that the keys are laid out
    private const val WIDTH = 1080.0
    private const val HEIGHT = 700.0
    private const val DENSITY = 2.75
}
