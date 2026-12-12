/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.host.QuickPhraseEntry
import org.fcitx.fcitx5.android.host.QuickPhraseFiles
import org.fcitx.fcitx5.android.host.QuickPhraseStore
import org.fcitx.fcitx5.android.input.clipboard.ClipboardChunks
import org.fcitx.fcitx5.android.input.clipboard.ClipboardExcerpt
import org.fcitx.fcitx5.android.input.clipboard.ClipboardPage
import org.fcitx.fcitx5.android.input.clipboard.ClipboardPages
import org.fcitx.fcitx5.android.input.clipboard.ClipboardSearch
import org.fcitx.fcitx5.android.input.clipboard.SwipePick
import org.junit.Test

/**
 * The Rust crates' golden files for the clipboard panel (its pages, 切词, its search) and the user's quick phrases.
 * contract: read by lib/engine-rs/board/tests/clipboard_parity.rs and host/tests/quickphrase_store.rs, which have the same
 * state and answers.
 */
class ClipboardParityTest : KeyParity(SEED, "panels") {
    @Test
    fun kotlinClipboardAsTheGoldenFilesSay() {
        val flags = (0..255).map { listOf(it.toString(2).padStart(8, '0')) }
        check("clipboard-pages", flags.iterator()::next, ::pages, cases = flags.size)
        check("clipboard-searched", { List(2) { List(random.nextInt(5)) { pick(listOf("a", "b", "*a", "*c", "d")) }.joinToString(" ") } + "${random.nextInt(4)}" }, ::searched, cases = 300)
        check("clipboard-excerpt", { listOf(List(random.nextInt(9)) { pick(LINES) }.joinToString(""), "${random.nextInt(2)}", "${random.nextInt(1, 5)}", "${random.nextInt(1, 7)}") }, ::excerpt, cases = 1500)
        // the random lines have no character past the BMP: these are cut inside one
        check("clipboard-excerpt-astral", ASTRAL.iterator()::next, ::excerpt, cases = ASTRAL.size)
        check("clipboard-scripts", listOf("han", "latin").map(::listOf).iterator()::next, ::scripts, cases = 2)
        check("clipboard-chunks", ::chunksCase, ::chunks, cases = 8000)
        check("clipboard-search", ::searchCase, ::search, cases = 4000)
        check("swipe-pick", ::pickCase, ::swept, cases = 2000)
        check("swipe-start", { List(8) { "${random.nextInt(-6, 7)}" } }, ::swiped, cases = 2000)
        check("quick-phrase-store", ::storeCase, ::store, cases = 4000)
    }

    private fun pages(f: List<String>): List<Any?> {
        val b = f[0].map { it == '1' }
        val page = ClipboardPage.entries[f[0][0].digitToInt()]
        val limit = f[0].substring(6).toInt(2)
        return listOf(
            ClipboardPages.opening(page, 2, limit.toLong(), b[1], ClipboardPage.entries[f[0][3].digitToInt()].takeIf { b[2] }),
            ClipboardPages.shows(page, b[1], b[2]), ClipboardPages.favoritesEmpty(b[1], limit), ClipboardPages.returnsAfterPaste(b[1], b[2]),
            ClipboardPages.unfavorited(b[1], b[2]),
        ) + ClipboardPages.actions(page, b[3], b[4], b[5]).let { listOf(it.joinToString(" "), it.filter(ClipboardPages.A11Y_ACTIONS::contains).joinToString(" ")) }
    }

    private fun searched(f: List<String>): List<Any?> {
        val (recent, favorites) = f.take(2).map { it.split(' ').filter(String::isNotEmpty) }
        val n = f[2].toInt()
        return listOf(ClipboardPages.searched(ClipboardPage.entries[n / 2], n % 2 == 1, recent, favorites, masked = { it.startsWith('*') }) { it }.joinToString(" "))
    }

    private fun excerpt(f: List<String>): List<Any?> = listOf(ClipboardExcerpt.of(f[0], f[1] == "1", f[2].toInt(), f[3].toInt()))

    // where the code points 切词 takes as 汉字, and as a Latin word's letters, start and stop; none past these planes
    private fun scripts(f: List<String>): List<Any?> {
        val has: (Int) -> Boolean = if (f[0] == "han") { c -> Character.UnicodeScript.of(c) == Character.UnicodeScript.HAN } else { c ->
            Character.isLetter(c) && Character.UnicodeScript.of(c) == Character.UnicodeScript.LATIN
        }
        val edges = (0 until 0x33000).filter { has(it) != (it > 0 && has(it - 1)) }
        return listOf(edges.joinToString(" ") { it.toString(16) })
    }

    // the model's boundaries: now and then wrong ones, which are not followed
    private fun chunksCase(): List<String> {
        val text = List(random.nextInt(9)) { pick(PIECES) }.joinToString("")
        val words = ClipboardChunks.hanRuns(text).filter { random.nextInt(3) > 0 }.joinToString("/") { run ->
            val inner = (1 until run.length).filter { random.nextBoolean() }
            run + " " + (listOf(random.nextInt(12) / 11) + inner + (run.length - random.nextInt(12) / 11)).joinToString(" ")
        }
        return listOf(text, words, "${random.nextInt(12)}", List(random.nextInt(6)) { random.nextInt(20) }.joinToString(" "))
    }

    private fun chunks(f: List<String>): List<Any?> {
        val words = f[1].split('/').filter(String::isNotEmpty).map { it.split(' ') }.associate { w -> w[0] to w.drop(1).map(String::toInt).toIntArray() }
        val all = ClipboardChunks.chunks(f[0], words)
        val picked = f[3].split(' ').filter(String::isNotEmpty).mapNotNull { all.getOrNull(it.toInt()) }
        return listOf(
            ClipboardChunks.hanRuns(f[0]).joinToString("/"), all.joinToString(" ") { "${it.from}-${it.to}" },
            ClipboardChunks.cut(f[0], f[2].toInt()).length, ClipboardChunks.join(f[0], all, picked),
        )
    }

    private val matcher = ClipboardSearch.of(
        READINGS.mapValues { (_, readings) -> readings.split(' ').map { s -> (0 until Syllables.count).first { Syllables.spelling(it) == s } }.toIntArray() }.mapKeys { it.key.codePointAt(0) },
    )

    private fun searchCase(): List<String> {
        val texts = List(1 + random.nextInt(3)) { List(random.nextInt(8)) { pick(SEARCHED) }.joinToString("") }
        return listOf(texts.joinToString("|"), List(random.nextInt(1, 4)) { pick(TYPED) }.joinToString(""), "${random.nextInt(1, 3)}", "${random.nextInt(4)}", "${random.nextInt(9)}")
    }

    private fun search(f: List<String>): List<Any?> {
        val texts = f[0].split('|')
        val hits = matcher.search(texts.withIndex().toList(), f[1], limit = f[2].toInt()) { it.value }
        return listOf(
            ClipboardSearch.letters(f[1]),
            hits.joinToString(" ") { (e, m) -> "${e.index}:${m.first}-${m.last + 1}" },
            hits.joinToString("|") { (e, m) -> ClipboardSearch.excerpt(e.value, m, f[3].toInt(), f[4].toInt()).let { (shown, at) -> "$shown ${at.first}-${at.last + 1}" } },
        )
    }

    private fun pickCase(): List<String> {
        val count = random.nextInt(1, 12)
        val before = (0 until count).shuffled(random).take(random.nextInt(count + 1))
        return listOf("$count", before.joinToString(" "), "${random.nextInt(count)}", "${random.nextInt(-2, count + 2)}")
    }

    private fun swept(f: List<String>): List<Any?> {
        val before = f[1].split(' ').filter(String::isNotEmpty).map(String::toInt)
        return listOf(SwipePick((0 until f[0].toInt()).toList(), before, f[2].toInt()).to(f[3].toInt()).joinToString(" "))
    }

    private fun swiped(f: List<String>): List<Any?> {
        val n = f.map(String::toInt)
        val slop = n[2].coerceAtLeast(0)
        val (low, high) = n[3].toFloat() - 3 to n[4].toFloat() + 3
        return listOf(SwipePick.startsSwipe(n[0].toFloat(), n[1].toFloat(), slop.toFloat()), SwipePick.scrollDirection(n[5].toFloat(), low, high, n[6], n[7], slop.toFloat()))
    }

    // each time told once: two the same go by a map's order
    private var clock = 100

    private fun line() = if (random.nextInt(5) == 0) "【目录】${pick(FOLDERS)}" else "${pick(KEYS)} ${pick(CONTENTS)}"

    private fun file() = List(random.nextInt(8)) { line() }.joinToString("") { "$it\n" }

    private fun entry() = "${pick(KEYS)} ${pick(CONTENTS)} ${pick(FOLDERS + "" + "")}"

    private fun storeCase(): List<String> {
        val op = when (random.nextInt(12)) {
            in 0..2 -> "put"
            in 3..4 -> "restore"
            5 -> "remove"
            6 -> "used"
            7 -> "add"
            8 -> "rename"
            9 -> "delete"
            else -> "import"
        }
        val used = List(random.nextInt(5)) { "${clock++}\t${pick(KEYS)}\t${pick(CONTENTS)}\n" }.joinToString("")
        val old = if (random.nextInt(4) == 0) "" else entry()
        val text = when (op) {
            "import" -> file()
            "restore" -> "${random.nextInt(9)} ${if (random.nextBoolean()) clock++ else ""}"
            "rename" -> "${pick(FOLDERS)} ${pick(FOLDERS)}"
            "add", "delete" -> pick(FOLDERS)
            else -> "${clock++}"
        }
        // one there put back as it is or moved, too
        val (mine, filed) = file() to "${pick(KEYS)} ${pick(CONTENTS)}"
        return if (op == "put" && random.nextBoolean()) listOf(op, "$mine$filed\n", used, "$filed ", "$filed ${pick(FOLDERS)}", text) else listOf(op, mine, used, old, entry(), text)
    }

    private fun entryOf(s: String): QuickPhraseEntry {
        val (joined, content, folder) = s.split(' ')
        val (key, note) = QuickPhraseFiles.split(joined)
        return QuickPhraseEntry(key, content, note, folder)
    }

    private fun store(f: List<String>): List<Any?> {
        val store = QuickPhraseStore(QuickPhraseFiles.readMine(f[1].toByteArray()), QuickPhraseFiles.parseUsed(f[2]))
        val old = f[3].takeIf(String::isNotEmpty)?.let(::entryOf)
        val new = entryOf(f[4])
        val (first, second) = (f[5] + " ").split(' ')
        val (out, said) = when (f[0]) {
            "put" -> store.put(old, new, first.toLong()) to ""
            "restore" -> store.restore(QuickPhraseStore.Removed(new, first.toInt(), second.toLongOrNull())) to ""
            "remove" -> store.remove(new)?.let { (left, r) -> left to "${QuickPhraseFiles.joined(r.entry)} ${r.entry.folder} ${r.index} ${r.usedAt}" } ?: (null to "")
            "used" -> store.used(new, first.toLong()) to ""
            "add" -> store.addFolder(first) to ""
            "rename" -> store.renameFolder(first, second) to ""
            "delete" -> store.deleteFolder(first)?.let { (left, n) -> left to "$n" } ?: (null to "")
            else -> store.import(f[5].toByteArray()).let { (all, i) -> all to "${i.added} ${i.duplicates} ${i.tooLong} ${i.badKey} ${i.keyless} ${i.overLimit}" }
        }
        return listOf(out != null, said, out?.mineText(), out?.usedText())
    }

    private companion object {
        const val SEED = 20261212
        val LINES = listOf("\n", "\n", "a", "bcd", "efghij", "你好", "\r\n")
        val ASTRAL = listOf(
            listOf("ab😀c", "0", "4", "3"), listOf("ab😀c", "0", "4", "4"), listOf("ab😀c", "1", "4", "3"),
            listOf("😀\n😀😀", "0", "2", "1"), listOf("x😀", "0", "1", "2"), listOf("😀😀😀", "0", "1", "3"),
        )
        val PIECES = listOf(
            "你好世界", "我们", "𬭚", "〇々", " ", "\n", "\u00A0", "\u3000", "\u0085", "hello", "don't", "n'\u0301t", "3.\u03014", "l’été", "cafe\u0301", "e", "well-known", "-", "'", "3.14", "1,000", "12:30", ".", ",", ":", "٣", "Ωmega", "ｗ", "ﬁ", "カナ", "ё",
            "\u200B", "\u200D", "\uFEFF", "b\u200D", "\u0301", "👨\u200D👩\u200D👧", "🇨🇳", "1\uFE0F\u20E3", "👍🏽", "，", "。", "(", ")", "@", "/", "?", "#", "_", "+", "%",
            "http://", "HTTPS://a.cn/b/c?d=e/f#g/h", "www.", "WWW.x.com", "ftp://u@h/(x)", "ed2k://|file|", "thunder://QUFodA==", "ssh", "git://", "https://zh.wikipedia.org/wiki/Foo_(bar)", "(see http://a.cn).", "http://x.y...", "http://a.cn/~b~", "x@.cn", "://",
            "me@qq.com", "a.b+c@d-e.com.cn", "x@y", "@z.com", "a@b.c@d.e", "q@w.e.", "_", "com",
        )
        val READINGS = mapOf("公" to "gong", "园" to "yuan", "行" to "xing hang heng", "略" to "lve", "虐" to "nve", "長" to "chang zhang", "安" to "an", "西" to "xi", "先" to "xian", "𬭚" to "chun", "嗯" to "n ng", "Ａ" to "A a")
        val SEARCHED = READINGS.keys.toList() + listOf("a", "X", "gon", "G", " ", "1", "，", "\n", "\u2028", "\u0085", "😀", "园", "公", "西安", "K")
        val TYPED = listOf("g", "gong", "gy", "yuan", "y", "x", "xi", "an", "xian", "h", "hang", "lue", "lve", "nu", "n", "ng", "A", "a", "c", "chun", "K", "İ", "1", " ", "gyuan", "zh")
        val KEYS = listOf("wz", "WZ", "#a｜百度", "｜地址", "gh", "家", "a\u00A0b", "｜", "wz｜注", "x".repeat(31))
        val CONTENTS = listOf("www.baidu.com", "x", "\\\\n", "y", "\"\"", "长".repeat(8))
        val FOLDERS = listOf("网址", "工作", "ab", "x")
    }
}
