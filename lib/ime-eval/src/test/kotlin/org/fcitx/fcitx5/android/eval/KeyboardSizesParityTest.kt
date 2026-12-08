/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.input.keyboard.CodeRowHeight
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.input.keyboard.ImeRoom
import org.fcitx.fcitx5.android.input.keyboard.KeyboardHeightCap
import org.fcitx.fcitx5.android.input.keyboard.KeyboardHeightLevels
import org.fcitx.fcitx5.android.input.keyboard.KeyboardSizes
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyleMigration
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyleState
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyleUnder
import org.fcitx.fcitx5.android.input.keyboard.LevelPick
import org.fcitx.fcitx5.android.input.keys.KeyLists
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcutPages
import org.fcitx.fcitx5.android.input.shortcut.PageRowPlaces
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.engine.Env
import org.fcitx.fcitx5.android.scene.layout.LayoutReader
import org.fcitx.fcitx5.android.scene.theme.KeyboardSizes as ThemeSizes
import org.fcitx.fcitx5.android.scene.theme.Twin
import org.junit.Test

/**
 * The Rust board crate's golden files for the keyboard's sizes, its style and the 按键字符和快捷键 page's tabs.
 * contract: read by lib/engine-rs/board/tests/keyboard_sizes_parity.rs, which has the same answers; a fraction told by its bits.
 */
class KeyboardSizesParityTest : KeyParity(SEED, "panels") {
    @Test
    fun kotlinSizesAsTheGoldenFilesSay() {
        all("code-row-height", ImKeyboards.Layout.entries.flatMap { l -> listOf("0", "1").map { listOf(l.name, it) } }) { (l, floats) ->
            val layout = ImKeyboards.Layout.valueOf(l)
            listOf(CodeRowHeight.keyboardDp(layout, floats == "1"), CodeRowHeight.stripDp(layout))
        }
        all("height-levels", (0..90).flatMap { l -> listOf(listOf("$l", "${l + 1}"), listOf("${l / 2}", "$l")) }, ::level)
        check("level-pick", { listOf(row(), List(1 + random.nextInt(5)) { row() }.joinToString("/")) }, ::nearest, cases = 1000)
        check("keyboard-sizes", ::sizesCase, ::sizes, cases = 4000)
        check("height-cap", ::capCase, ::cap, cases = 3000)
        check("row-units", { listOf(layoutText(), fragmentText()) }, ::rowUnits, cases = 300)
        val styles = listOf("null") + KeyboardStyle.entries
        val unders = listOf("null") + KeyboardStyleUnder.entries
        all("keyboard-style", styles.flatMap { s -> unders.flatMap { u -> listOf("NORMAL", "SPLIT").map { listOf("$s", "$u", it) } } }, ::style)
        all("keyboard-style-default", listOf(0, 1).flatMap { l -> listOf(599, 600, 601).map { listOf("$l", "$it") } }) { (l, w) ->
            listOf(KeyboardStyleState.default(l == "1", w.toInt()) == KeyboardStyle.SPLIT)
        }
        all("keyboard-style-060", KeyboardStyleMigration.Split060.entries.flatMap { s -> (0..3).map { listOf(s.name, "${it / 2}", "${it % 2}") } }) { (s, o, f) ->
            KeyboardStyleMigration.from060(KeyboardStyleMigration.Split060.valueOf(s), o == "1", f == "1").let { m -> listOf(m.portrait, m.landscape).flatMap { listOf(it.style, it.under) } }
        }
        all("shortcut-pages", KeyShortcutPages.all.indices.map { listOf("$it") }) { told(KeyShortcutPages.all[it[0].toInt()]) }
        check("shortcut-layout-page", { listOf(pick(listOf("my", "my", "stroke")), layoutText(), fragmentText(), pick(NAMES)) }, ::layoutPage, cases = 1500)
        check("shortcut-edited", { listOf("${random.nextInt(8)}", slots(), lists()) }, ::edited, cases = 1000)
        check("page-places", ::placesCase, ::places, cases = 1500)
    }

    private fun all(name: String, of: List<List<String>>, run: (List<String>) -> List<Any?>) = check(name, of.iterator()::next, run, cases = of.size)

    private fun level(f: List<String>): List<Any?> {
        val (portrait, landscape) = f.map(String::toInt)
        val rows = listOf(false, true).map { KeyboardHeightLevels.landscapeRowDp(landscape + portrait / 100.0, it).toRawBits() }
        return rows + KeyboardHeightLevels.nearest(portrait, landscape) + KeyboardHeightLevels.isCompact(portrait, landscape)
    }

    private fun row() = List(3) { random.nextInt(-3, 12) }.joinToString(" ")

    private fun nearest(f: List<String>): List<Any?> {
        fun numbers(s: String) = s.split(' ').map(String::toInt)
        return listOf(LevelPick.nearest(numbers(f[0]), f[1].split('/').map(::numbers)))
    }

    private fun setting() = "${random.nextInt(2)} ${random.nextInt(0, 70)} ${random.nextInt(0, 70)}"

    private fun twin() = if (random.nextInt(3) == 0) "null" else List(2) { random.nextInt(0, 700) / pick(listOf(10.0, 10.5)) }.joinToString(" ")

    private fun sizesCase() = List(3) { setting() } + "${random.nextInt(2)}" + List(3) { twin() } +
        listOf("${random.nextInt(300, 3000)}", "${random.nextInt(300, 3000)}", pick(DENSITIES))

    private fun sizes(f: List<String>): List<Any?> {
        fun setting(s: String) = s.split(' ').let { (follow, p, l) -> KeyboardSizes.Setting(follow == "1", p.toInt(), l.toInt()) }
        fun twin(s: String) = if (s == "null") null else s.split(' ').map(String::toDouble).let { (p, l) -> Twin(p, l) }
        val s = KeyboardSizes(setting(f[0]), setting(f[1]), setting(f[2]), f[3] == "1", ThemeSizes(twin(f[4]), twin(f[5]), twin(f[6])))
        val (screen, width) = f.subList(7, 9).map(String::toInt)
        return listOf(false, true).flatMap { turned ->
            val heights = listOf(false, true).map { s.heightPx(screen, turned, f[9].toFloat(), it) } + s.percentHeightPx(screen, width, turned)
            heights + s.sidePaddingDp(turned).toRawBits() + s.bottomPaddingDp(turned).toRawBits()
        } + s.flush + s.compact
    }

    private fun capCase(): List<String> {
        val heights = List(random.nextInt(6)) { pick(listOf(0.0, -1.0, 0.3, 1.0, 1.0, 1.25, 2.0)) }.joinToString(" ")
        return listOf(-40..1500, 200..2500, 0..300, 0..150, 0..60).map { "${it.random(random)}" } + heights + pick(DENSITIES) + "${random.nextInt(2)}"
    }

    private fun cap(f: List<String>): List<Any?> {
        val n = f.take(5).map(String::toInt)
        val rows = KeyboardHeightCap.rowUnits(f[5].split(' ').filter(String::isNotEmpty).map(String::toDouble))
        return listOf(
            rows.toRawBits(), KeyboardHeightCap.keysHeight(n[0], n[1], n[2], n[3], n[4], rows, f[6].toFloat()),
            ImeRoom.available(n[1], n[2], n[3], f[7] == "1"),
        )
    }

    private fun read(layout: String, fragment: String) =
        (LayoutReader.layout(layout) as? Parsed.Ok)?.let { it.value to ((LayoutReader.fragment(fragment) as? Parsed.Ok)?.value?.let { f -> mapOf("bottom" to f) }.orEmpty()) }

    private fun rowUnits(f: List<String>): List<Any?> {
        val (layout, fragments) = read(f[0], f[1]) ?: return listOf("failed")
        return listOf(KeyboardHeightCap.rowUnits(layout, fragments, Env(1080.0, 720.0, 2.625)).toRawBits())
    }

    private fun style(f: List<String>): List<Any?> {
        val state = KeyboardStyleState.of(KeyboardStyle.entries.find { it.name == f[0] }, KeyboardStyleUnder.entries.find { it.name == f[1] }, KeyboardStyle.valueOf(f[2]))
        val after = KeyboardStyle.entries.map(state::set) + state.floatingOff() + state.oneHandedOff()
        return (listOf(state) + after).map { "${it.style} ${it.under}" }
    }

    private fun told(p: KeyShortcutPages.Page) = listOf(
        p.form, p.rows.joinToString("/") { r -> r.joinToString(" ") { "${it.label}=${it.name}" } }, p.leftAligned, p.title, p.layout, p.names.joinToString(" "),
    )

    private fun layoutPage(f: List<String>): List<Any?> {
        val (layout, fragments) = read(f[1], f[2]) ?: return listOf("failed")
        val page = KeyShortcutPages.of(f[0], "名", layout, fragments)
        val pages = KeyShortcutPages.all(listOf(page, page.copy(form = "layout:other")))
        return told(page) + pages.map { it.form }.joinToString(" ") + listOf(page, KeyShortcutPages.Full).map { KeyShortcutPages.sharedWith(it, f[3], pages)?.form }
    }

    private var keys = 0

    private fun keyText(): String {
        fun some(name: String, from: List<String>) = if (random.nextInt(4) == 0) "" else " $name=\"${pick(from)}\""
        val variant = if (random.nextInt(4) > 0) "" else "<variant when=\"composing\" text-size=\"9\"${some("label", LABELS)}${some("shortcut", NAMES)}/>"
        val letters = if (random.nextInt(3) > 0) " send=\"a\"" else " letters=\"${pick(listOf("we", "ew", "q", "io"))}\""
        return "<key id=\"k${keys++}\"${some("label", LABELS)}${some("shortcut", NAMES)}$letters>$variant</key>"
    }

    private fun rowText() = "<row${pick(listOf("", "", " height=\"0.5\"", " height=\"1.25\"", " when=\"composing\""))}>${pick(listOf("", "", "<defaults label=\"r\"/>"))}${List(1 + random.nextInt(4)) { keyText() }.joinToString("")}</row>"

    private fun layoutText(): String {
        keys = 0
        val rows = List(random.nextInt(4)) { rowText() }.joinToString("") + pick(listOf("", "<include src=\"bottom\"/>", "<include src=\"none\"/>"))
        val defaults = pick(listOf("<defaults label=\"d\"/>", "<defaults width=\"fill\"/>", "<defaults width=\"fill\"/>"))
        return "<keyboard xmlns=\"https://youmo-ime/layout/1\" id=\"my\" name=\"x\" family=\"letters\" columns=\"10\">$defaults$rows</keyboard>"
    }

    private fun fragmentText() = "<fragment xmlns=\"https://youmo-ime/layout/1\" id=\"bottom\">${pick(listOf("", "<defaults label=\"f\"/>"))}${rowText()}${rowText()}</fragment>"

    private fun slots() = "@2\tfirst-up\n" + List(random.nextInt(9)) { "${pick(NAMED)}.${pick(listOf("up", "down"))}\t${pick(listOf("none", "copy", "first"))}" }.joinToString("\n")

    private fun lists() = "@3\n" + List(random.nextInt(9)) { "${pick(NAMED)}\toff" }.joinToString("\n")

    private fun edited(f: List<String>): List<Any?> =
        listOf(KeyShortcutPages.edited(KeyShortcutPages.all[f[0].toInt()], SwipeSlots.parse(f[1]), KeyLists.parse(f[2]) ?: KeyLists.Empty))

    // the page's keys in its order, now and then one missing, over another or a gap before it
    private fun placesCase(): List<String> {
        val page = random.nextInt(KeyShortcutPages.all.size)
        if (random.nextInt(12) == 0) return listOf("6", pick(listOf("", "num/0 1.0 1.0", "num/0 1.0 2.0")))
        val places = KeyShortcutPages.all[page].rows.flatMap { row ->
            var at = pick(listOf(0.0, 0.5, 3.0))
            row.mapNotNull { key ->
                at += pick(STEPS)
                val (from, to) = at to at + pick(listOf(1.0, 1.0, 1.5, 0.1))
                at = to
                if (random.nextInt(60) == 0) null else "${key.name} $from $to"
            }
        }
        return listOf("$page", places.joinToString("\n"))
    }

    private fun places(f: List<String>): List<Any?> {
        val places = f[1].lines().filter(String::isNotEmpty).map { it.split(' ') }.associate { (name, from, to) -> name to from.toDouble()..to.toDouble() }
        val placed = PageRowPlaces.of(KeyShortcutPages.all[f[0].toInt()], places)
        return listOf(placed.span.toRawBits()) + placed.rows.map { row ->
            row?.let { r -> r.joinToString(" ") { "${it.start.toRawBits()}:${it.endInclusive.toRawBits()}" } + "|" + PageRowPlaces.slots(r).joinToString(" ") { "${it.key}:${it.weight.toRawBits()}" } }
        }
    }

    private companion object {
        const val SEED = 20261211
        val DENSITIES = listOf("1.0", "2.0", "2.625", "2.8125", "3.0", "3.5")
        val STEPS = List(20) { 0.0 } + listOf(0.3, -0.00001, -0.3)
        val LABELS = listOf("q", "Q", "WE", "we", "HP&#10;a ia", " ", "哈", "{group:we}", "{group:l;}", "{case:q}", "{punct:,}", "{punct:.}", "{punct:?}", "{punct:!}", "{punct:;}", "{ime-name}", "ﬁ")
        val NAMES = listOf("full/q", "full/a", "g18/we", "g18/l", "g14/we", "g18/io", "my/x", "my/哈", "stroke/1", "zy9/1", "num/0", "t9/0", "space", "fn/comma", "my/a/b")
        val NAMED = KeyShortcutPages.all.flatMap { it.names.map { n -> n.removeSuffix(".up").removeSuffix(".down") } } + List(40) { "fn/comma" } + List(40) { "fn/space" } + List(20) { "zy9/tone-1" }
    }
}
