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
import org.robolectric.annotation.Config
import java.io.File

/**
 * The settings crate's golden files for settings search (lib/engine-rs/parity/settings/search-*), over an index the app's
 * [SettingsIndex] once built: what it finds over it through the binding is what
 * lib/engine-rs/settings/tests/search_parity.rs does.
 */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class SettingsSearchParityTest {

    @Test
    fun theAppsRustSearchFindsWhatTheGoldenFileSays() {
        val dir = File(System.getProperty("parity.dir") ?: "../lib/engine-rs/parity", "settings")
        assertEquals(File(dir, RESULTS).readLines(), results(dir))
    }

    private fun results(dir: File): List<String> {
        val entries = File(dir, INDEX).readLines().mapIndexed { i, l -> entry(l, i) }
        val search = RustSettingsSearch(entries)
        return File(dir, QUERIES).readLines().map { q ->
            q + "\t" + search.find(q).joinToString(";") { f -> f.entry.target.toString() + (f.alias?.let { "=$it" } ?: "") }
        }
    }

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
