/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.search

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.engine.rs.RustSettingsSearch
import org.fcitx.fcitx5.android.ui.search.SettingsSearch
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import java.io.File

/**
 * The Rust settings crate's golden files for settings search (lib/engine-rs/parity/settings/search-*): the app's own
 * index as [SettingsIndex] builds it, queries made of its titles and other names, and the Kotlin results. Recorded from
 * the live index with `-Pparity.record=true`; otherwise the committed index is searched, so a string changed in the app
 * needs no new recording; the app's [RustSettingsSearch] is held to them too. contract: read by
 * lib/engine-rs/settings/tests/search_parity.rs.
 */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class SettingsSearchParityTest {

    @Test
    fun kotlinFindsWhatTheGoldenFileSays() {
        val dir = File(System.getProperty("parity.dir") ?: "../lib/engine-rs/parity", "settings")
        if (System.getProperty("parity.record") == "true") {
            val entries = SettingsIndex.build(RuntimeEnvironment.getApplication())
                .map { SettingsSearch.Entry(it.title, it.summary, it.path, Unit, it.id, it.kind, it.keywords, it.demoted) }
            dir.mkdirs()
            File(dir, INDEX).writeText(entries.joinToString("") { "${line(it)}\n" })
            File(dir, QUERIES).writeText(queries(entries).joinToString("") { "$it\n" })
            File(dir, RESULTS).writeText(results(dir).joinToString("") { "$it\n" })
        }
        assertEquals(File(dir, RESULTS).readLines(), results(dir))
    }

    @Test
    fun theAppsRustSearchFindsWhatTheGoldenFileSays() {
        val dir = File(System.getProperty("parity.dir") ?: "../lib/engine-rs/parity", "settings")
        assertEquals(File(dir, RESULTS).readLines(), results(dir, rust = true))
    }

    private fun results(dir: File, rust: Boolean = false): List<String> {
        val entries = File(dir, INDEX).readLines().mapIndexed { i, l -> entry(l, i) }
        val find: (String) -> List<SettingsSearch.Found<Int>> =
            if (rust) RustSettingsSearch(entries).let { s -> { s.find(it) } } else SettingsSearch(entries).let { s -> { s.find(it) } }
        return File(dir, QUERIES).readLines().map { q ->
            q + "\t" + find(q).joinToString(";") { f -> f.target.toString() + (f.alias?.let { "=$it" } ?: "") }
        }
    }

    // every title's first one and two characters, each whole title and other name, some full-width and two-word ones
    private fun queries(entries: List<SettingsSearch.Entry<Unit>>): List<String> {
        val titles = entries.map { it.title }.filter { it.isNotBlank() }
        val made = LinkedHashSet<String>()
        for (t in titles) {
            made += t.take(1)
            made += t.take(2)
            made += t
        }
        entries.flatMap { it.keywords }.forEach { made += it }
        titles.filterIndexed { i, _ -> i % 7 == 0 }.forEach { t -> made += t.map { c -> if (c in '!'..'~') c + 0xfee0 else c }.joinToString("") }
        titles.zipWithNext().filterIndexed { i, _ -> i % 11 == 0 }.forEach { (a, b) -> made += "${a.take(2)}\u3000${b.take(1)}" }
        made += listOf("ime", "UP", "1", "  ")
        return made.filter { '\n' !in it && '\t' !in it }
    }

    private fun line(e: SettingsSearch.Entry<Unit>) = listOf(
        e.kind.name, e.id, e.demoted.toString(), e.title, e.summary, e.path.joinToString(SEP), e.keywords.joinToString(SEP),
    ).joinToString("\t") { it.replace("\\", "\\\\").replace("\n", "\\n").replace("\t", "\\t") }

    private fun entry(line: String, at: Int): SettingsSearch.Entry<Int> {
        val f = line.split('\t').map(::unescape)
        fun list(s: String) = if (s.isEmpty()) emptyList() else s.split(SEP)
        return SettingsSearch.Entry(f[3], f[4], list(f[5]), at, f[1], SettingsSearch.Kind.valueOf(f[0]), list(f[6]), f[2].toBooleanStrict())
    }

    private fun unescape(s: String) = buildString {
        var i = 0
        while (i < s.length) {
            val c = s[i++]
            if (c != '\\' || i == s.length) append(c) else when (val n = s[i++]) {
                'n' -> append('\n')
                't' -> append('\t')
                else -> append(n)
            }
        }
    }

    companion object {
        const val INDEX = "search-index.tsv"
        const val QUERIES = "search-queries.txt"
        const val RESULTS = "search.tsv"
        const val SEP = "\u001f"
    }
}
