/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.input.keyboard.CustomChoice
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.input.keyboard.KeyHoldClock
import org.fcitx.fcitx5.android.input.keyboard.OfferedLayouts
import org.fcitx.fcitx5.android.input.keyboard.ScrollColumnTouch
import org.fcitx.fcitx5.android.input.keyboard.ScrollRefresh
import org.fcitx.fcitx5.android.input.layout.CustomLayoutChoices
import org.fcitx.fcitx5.android.input.layout.CustomLayoutFiles
import org.fcitx.fcitx5.android.input.layout.LayoutImport
import org.fcitx.fcitx5.android.input.layout.ThemeLayoutSwitch
import org.fcitx.fcitx5.android.scene.keys.ScrollItem
import org.fcitx.fcitx5.android.scene.keys.ScrollLists.Shown
import org.fcitx.fcitx5.android.scene.layout.LayoutCheck
import org.junit.Test
import java.io.File

/**
 * The Rust board crate's golden files for a scroll column's touches and the rules a user's layout is read, brought in and
 * offered by.
 * contract: read by lib/engine-rs/board/tests/layout_choice_parity.rs, which has the same state and answers.
 */
class LayoutChoiceParityTest : ChoiceParity(SEED) {
    @Test
    fun kotlinLayoutChoicesAsTheGoldenFilesSay() {
        check("scroll-column", { listOf(touchLine()) }, ::touched, cases = 6000)
        check("scroll-refresh", { List(2) { pick(SHOWN) } + List(2) { pick(ITEMS) } }, ::refreshed, cases = 300)
        val layouts = layoutCases()
        check("custom-layouts", layouts.iterator()::next, ::layout, cases = layouts.size)
        check("theme-layout-switch", ::themeCase, ::switched, cases = 3000)
        check("offered-layouts", ::offeredCase, ::offered, cases = 4000)
    }

    private val script = ArrayDeque<String>()

    // a touch at a time, its column scrolling or its list changing now and then
    private fun touchLine(): String {
        if (script.isEmpty()) {
            script += "new ${pick(listOf(0, 8))} ${pick(listOf("ab", "abb", ""))} ${pick(listOf(0, 40, 40, 40))}"
            script += "down ${pick(listOf(0, 1, 2, 10))} ${pick(PLACES)} ${pick(PLACES)} ${pick(listOf(100, 300))}"
            repeat(random.nextInt(9)) {
                script += when (random.nextInt(12)) {
                    in 0..3 -> "move ${pick(MOVES)} ${pick(MOVES)} ${pick(listOf(0, 0, 0, 0, 5, -5))}"
                    in 4..7 -> "wake ${pick(listOf(0, 99, 100, 300, 300))}"
                    8 -> "list ${pick(listOf("ab", "ba", "abb", "a"))}"
                    9 -> "crowded ${pick(listOf(0, 0, 5))}"
                    10 -> "up"
                    else -> "cancel"
                }
            }
        }
        return script.removeFirst()
    }

    private var touch = ScrollColumnTouch<Char>(0)
    private var items = ""
    private var itemSize = 0
    private var scrolled = 0
    private var at = 0f to 0f

    private fun touched(f: List<String>): List<Any?> {
        val op = f[0].split(' ')
        fun n(i: Int) = op[i].toInt()
        var answer: Any? = ""
        when (op[0]) {
            "new" -> {
                touch = ScrollColumnTouch(n(1))
                items = op[2]
                itemSize = n(3)
            }
            "down" -> {
                scrolled = n(1)
                at = op[2].toFloat() to op[3].toFloat()
                val item = ScrollColumnTouch.itemAt(at.second + scrolled, itemSize, items.length)
                touch.down(0, at.first, at.second, scrolled, item, items.getOrNull(item), op[4].toLong())
                answer = item
            }
            "move" -> {
                scrolled += n(3)
                touch.moved(at.first + op[1].toFloat(), at.second + op[2].toFloat(), scrolled)
            }
            "wake" -> answer = touch.wake(op[1].toLong()) { items.getOrNull(it) }.also { if (it >= 0) touch.menuOpened() }
            "list" -> items = op[1]
            "crowded" -> answer = touch.crowded(scrolled + n(1))
            "up" -> touch.up()
            else -> answer = touch.cancel()
        }
        return listOf(answer, touch.live, touch.wakeAt.takeIf { it != KeyHoldClock.NEVER })
    }

    private fun refreshed(f: List<String>): List<Any?> {
        fun shown(s: String) = if (s.isEmpty()) Shown.Syllables else Shown.Category(s)
        fun items(s: String) = s.map { if (it.isUpperCase()) ScrollItem.Command("$it") else ScrollItem.Text("$it") }
        val r = ScrollRefresh.of(shown(f[0]), items(f[2]), shown(f[1]), items(f[3]))
        return listOf(r.anew, r.typing, r.sameItems, r.closesMenu) + listOf(true, false).flatMap { listOf(r.cancelsPress(it), r.toStart(it)) }
    }

    private val boards = File("../keyboard-scene/src/commonMain/layouts").listFiles()!!.filter { it.name.endsWith(".xml") }.sorted()
        .associate { it.name.removeSuffix(".xml") to it.readText() }
    private val sources = LayoutCheck.Sources(boards - "grouped-bottom", boards.filterKeys { it == "grouped-bottom" })

    /** An app board, the layouts there are, then what is replaced in its text and what by. */
    private fun layoutCases(): List<List<String>> = listOf("qwerty", "k14", "k18", "nine", "number", "symbols").flatMap { board ->
        val own = listOf("id=\"$board\"", "id=\"my-$board\" based-on=\"$board\"")
        val installed = listOf("0", "0 my-$board", "100", "100 my-$board")
        // each edit on one board that has the text: a strict check is slow
        val edits = EDITS.filter { it[0] in boards.getValue(board) && (board == "qwerty" || it[0] !in boards.getValue("qwerty")) }
        edits.map { listOf(board, pick(installed)) + own + it } + installed.map { listOf(board, it) + own } +
            listOf(emptyList(), listOf(own[0], "id=\"mine\""), listOf(own[0], "id=\"mine\" based-on=\"k14\"")).map { listOf(board, "0") + it }
    }

    private fun layout(f: List<String>): List<Any?> {
        var text = boards.getValue(f[0])
        for ((from, to) in f.drop(2).chunked(2)) text = text.replaceFirst(from, to)
        val there = f[1].split(' ')
        val installed = List(there[0].toInt()) { LayoutImport.Installed("l$it", "", null) } + there.drop(1).map { LayoutImport.Installed(it, "old", "1") }
        val judged = when (val v = LayoutImport.judge(text, LayoutCheck.check(text, sources, VERSION), installed)) {
            is LayoutImport.Verdict.Refused -> "refused ${v.errors.joinToString { "${it.line} ${it.key}" }} +${v.more}"
            is LayoutImport.Verdict.TooMany -> "too many ${v.max}"
            is LayoutImport.Verdict.Ok -> "ok ${LayoutImport.installed(v.layout).said()} for ${v.replaces?.said()}: ${v.commits.joinToString()} +${v.moreCommits} ${v.report.minApp}"
        }
        val layout = LayoutImport.layout(text) ?: return listOf(judged)
        val read = CustomLayoutChoices.of(layout, sources, VERSION, "1-2")
        val c = read.choice
        return listOf(judged, c.id, c.name, c.family, c.basedOn, c.groups.joinToString(), c.drawn, c.tableExtras, c.stamp, c.pads.joinToString(), read.problems.joinToString { "${it.line} ${it.key}" })
    }

    private fun LayoutImport.Installed.said() = "$id $name $version"

    /** A scheme, what the four chose, the panels' layouts, the packs shown, the one whose board is asked, then those made. */
    private fun themeCase() = listOf(pick(SCHEMES.keys.toList())) + List(4) { pick(KINDS) }.joinToString(" ") + List(4) { pick(listOf("a", "-", "-")) }.joinToString(" ") +
        "${pick(listOf("-", "", "x"))} ${pick(listOf("-", "", "x"))}" + "${pick(PACKS)} ${pick(PACKS)}" + pick(IMS) +
        List(random.nextInt(9)) {
            val board = pick(listOf("qwerty", "k18", "k14", "nine", "number", "symbols"))
            val family = mapOf("qwerty" to "letters", "nine" to "nine", "number" to "number", "symbols" to "symbols")[board] ?: "grouped"
            val choice = choice("l$it").split('|')
            "${pick(listOf("p", "q", "r"))} $board ${(listOf(choice[0], if (random.nextInt(6) > 0) family else choice[1]) + choice.drop(2)).joinToString("|")}"
        }

    private fun switched(f: List<String>): List<Any?> {
        val scheme = SCHEMES.getValue(f[0])
        val made = f.drop(6).map { m -> m.split(' ', limit = 3).let { ThemeLayoutSwitch.Made(it[0], it[1], custom(it[2])) } }
        val chosen = chosen(f[1], f[2], listOf("a").map { CustomChoice(it, "", "letters", "k18") })
        val panels = listOf(ThemeLayoutSwitch.NUMBER, ThemeLayoutSwitch.SYMBOLS).zip(f[3].split(' ')).filter { it.second != "-" }.toMap()
        val (shown, other) = f[4].split(' ').map { p -> p.takeIf { it != "-" } }
        val plan = ThemeLayoutSwitch.plan(chosen, scheme, panels, shown, other, made)
        fun said(m: ThemeLayoutSwitch.Made) = "${m.pack}/${m.choice.id}"
        fun said(m: Map<String, String>) = m.entries.joinToString { "${it.key}=${it.value}" }
        return listOf(ThemeLayoutSwitch.boardOf(f[5], chosen, scheme), said(plan.slots), said(plan.panels), plan.uses.entries.joinToString { "${said(it.key)}:${it.value.joinToString("+")}" }, plan.aside.joinToString { said(it) })
    }

    /** What is stored, a scheme, what the four chose, the slots asked, those ticked, an import's question?, an input method, the layouts. */
    private fun offeredCase(): List<String> {
        val names = listOf("pinyin", "pinyin", "shuangpin", "english", "table", "table", "later", "", " pinyin")
        val stored = stored(listOf("@1", "@1", "@1", "@1", "@1 ", "@2", "")) { pick(names) + List(random.nextInt(4)) { pick(STORED) }.joinToString("") }
        fun slots() = ImKeyboards.SLOTS.indices.filter { random.nextInt(3) > 0 }.joinToString("")
        return listOf(stored, pick(SCHEMES.keys.toList())) + chose().let { (kinds, ids) -> listOf(kinds, if (one() == 0) ids else ids.replace("d", "d_")) } + slots() + slots() + "${one()}" + pick(IMS) + IDS.map(::choice).shuffled(random)
    }

    private fun offered(f: List<String>): List<Any?> {
        val scheme = SCHEMES.getValue(f[1])
        val all = f.drop(8).map(::custom)
        val look = all[0]
        val chosen = chosen(f[2], f[3], all)
        fun slots(s: String) = s.map { ImKeyboards.SLOTS[it.digitToInt()] }
        val offered = OfferedLayouts.read(f[0], chosen)
        val after = offered.afterTicks(chosen, look, scheme, slots(f[4]), slots(f[5]), f[6] == "1")
        return listOf(
            OfferedLayouts.parse(f[0])?.serialize(),
            offered.serialize(),
            offered.of(ImKeyboards.slot(f[7])).joinToString(),
            offered.listed(f[7], chosen, all).joinToString { it.id },
            offered.usedBy(chosen, look.id, look, scheme).joinToString(),
            offered.usedBy(chosen, look.id, null, scheme).joinToString(),
            after.offered.serialize(),
            after.keyboards.entries.joinToString { "${it.key}=${it.value}" },
            after.offered == offered,
            after.offered.withoutAnywhere(look.id).serialize(),
            CustomLayoutFiles.validId(f[0].substringAfterLast(' ')),
        )
    }

    private companion object {
        const val SEED = 20261209
        const val VERSION = "0.7.2"
        val PLACES = listOf("0", "39.5", "40", "79.9", "-1", "80", "119")
        val MOVES = listOf("0", "0", "0.5", "8", "8.1", "-8", "-8.1")
        val SHOWN = listOf("", "", "nine", "nine", "url")
        val ITEMS = listOf("", "ab", "ab", "aB", "ba")
        val KINDS = ImKeyboard.entries.map { it.name } + "FULL" + "FULL" + "KEYS14" + "NINE_KEYS"
        val PACKS = listOf("p", "p", "q", "q", "-")
        val STORED = IDS.map { " $it" } + listOf(" a-b", "  a", " a-", " -", " A", " a--b", " a_b", " ${"x".repeat(32)}", " ${"x".repeat(33)}", "\u3000a", " ")
        val EDITS = listOf(
            listOf("name=\"", "name=\"\u202E"),
            listOf("name=\"26 键\"", "name=\"\u3000\""),
            listOf("name=\"26 键\"", "name=\"&#x200B;\""),
            listOf("<row", "<row><key id=\"x1\" label=\"x\" send=\"commit:&#x202E;\" shortcut=\"my/x1\"/></row><row"),
            listOf("<row", "<row><key id=\"x1\" label=\"x\" send=\"commit:hello\" shortcut=\"my/x1\"/></row><row"),
            listOf("<row", "<row>" + List(7) { "<key id=\"x$it\" label=\"x\" send=\"commit:hey$it\" shortcut=\"my/x$it\"/>" }.joinToString("") + "</row><row"),
            listOf("<row", "<row>" + List(7) { "<key id=\"x$it\" label=\"x\" send=\"commit:&#x202E;$it\" shortcut=\"my/x$it\"/>" }.joinToString("") + "</row><row"),
            listOf("<row", "<rows"),
            listOf("on-split=\"split\">", "on-split=\"split\"><meta version=\"3\" min-app=\"0.7.0\"/>"),
            listOf("on-split=\"split\">", "on-split=\"split\"><meta version=\"3\" min-app=\"9.0.0\"/>"),
            listOf("table-extra=star", "!table-extra=star"),
            listOf("table-extra=star", "table-extra"),
            listOf("table-extra=star", "table-extra=semicolon|star"),
            listOf("table-extra=semicolon", "!table-extra=semicolon"),
            listOf("<", "\uFEFF<"),
            listOf("family=\"number\"", "family=\"number\" pads=\"full\""),
            listOf("letters=\"qw\"", "letters=\"q w\""),
            listOf("letters=\"qw\"", "letters=\"wq\""),
        )
    }
}
