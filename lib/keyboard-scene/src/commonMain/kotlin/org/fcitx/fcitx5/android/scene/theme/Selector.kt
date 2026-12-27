/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.theme

/**
 * One selector of a `<style select>`: `[@scene…] widget[qualifiers] [part]`, weighed as CSS weighs it. `*`/role weighs
 * two classes, so it outranks a kind as theme 3.0's did (KeyStyleResolver). A `\` makes the next character the name's:
 * `zhuyin/\,` is the comma key, `number/\*` the star key (a lone `*` after the slash is every key of the board).
 */
data class Selector(
    val scenes: Set<String>,
    val widget: String,
    val board: String? = null,
    val key: String? = null,
    val starRole: String? = null,
    val classes: Set<String> = emptySet(),
    val roles: Set<String> = emptySet(),
    val states: Set<String> = emptySet(),
    val part: String? = null,
) {
    // once: a cascade weighs it for every target it matches
    val specificity: Int = run {
        val a = if (key != null) 1 else 0
        val b = classes.size + roles.size + states.size + scenes.size + (if (starRole != null) 2 else 0) +
            (if (board != null && key == null) 1 else 0)
        val c = 1 + (if (part != null) 1 else 0)
        (a * WEIGHT + b) * WEIGHT + c
    }

    /** The bar's button `toolbar/<icon name>` selects: spelled as a key, so apps before 0.8.1 take it for a board they lack. */
    val tool: String? get() = key.takeIf { widget == "key" && board == TOOLBAR }

    fun matches(target: Target, scene: Set<String>): Boolean = scene.containsAll(scenes) && selects(target)

    fun selects(target: Target): Boolean =
        widget == target.widget && part == target.part &&
            (board == null || board == target.board || board == target.base) && (key == null || key == target.key) &&
            !(target.slot && board != null && key == null) &&
            (starRole == null || starRole == target.role) && target.classes.containsAll(classes) &&
            roles.all { it == target.role } && target.states.containsAll(states)

    data class Target(
        val widget: String,
        val board: String? = null,
        val key: String? = null,
        val role: String? = null,
        val classes: Set<String> = emptySet(),
        val states: Set<String> = emptySet(),
        val part: String? = null,
        val slot: Boolean = false,
        val base: String? = null,
    )

    companion object {
        private const val WEIGHT = 100

        const val TOOLBAR = "toolbar"
    }
}
