/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.guide.GuideFeature
import org.fcitx.fcitx5.android.guide.GuidePage
import org.fcitx.fcitx5.android.guide.GuidePolicy
import org.fcitx.fcitx5.android.guide.GuideState
import org.fcitx.fcitx5.android.guide.Intro
import org.junit.Rule
import org.junit.Test
import java.io.File
import kotlin.random.Random

/**
 * The Rust settings crate's golden file for what opening the app shows (lib/engine-rs/parity/settings/guide-*): made-up
 * states, entries and system steps over three versions' intros, each [GuidePolicy.decide] and [GuidePolicy.landOn].
 * `-Pparity.record=true` writes them anew. contract: read by lib/engine-rs/settings/tests/guide_parity.rs.
 */
class GuidePolicyParityTest {
    @get:Rule
    val golden = SameLines()

    @Test
    fun kotlinDecidesAsTheGoldenFileSays() {
        val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity", "settings")
        val made = cases(Random(SEED))
        if (System.getProperty("parity.record") == "true") {
            dir.mkdirs()
            File(dir, INPUT).writeText(made.joinToString("") { "$it\n" })
            File(dir, OUTPUT).writeText(made.joinToString("") { "${run(it)}\n" })
        }
        golden.check(INPUT, File(dir, INPUT).readLines(), made)
        golden.check(OUTPUT, File(dir, OUTPUT).readLines(), File(dir, INPUT).readLines().map(::run))
    }

    /** `seen never pending step enabled selected skipped entry landOn shown,…`; `-` for none. */
    private fun cases(random: Random): List<String> = List(COUNT) {
        fun <T> pick(list: List<T>) = list[random.nextInt(list.size)]
        val all = GuidePolicy.pages(GUIDE) + "gone"
        val shown = all.filter { random.nextBoolean() }
        listOf(
            pick(listOf("-", "", "0.5", "0.6", "0.7", "9.9")), random.nextBoolean(), random.nextInt(3) == 0, pick(all + "-"),
            random.nextInt(4) > 0, random.nextInt(4) > 0, random.nextInt(5) == 0, pick(GuidePolicy.Entry.entries).name,
            pick(all), shown.joinToString(",").ifEmpty { "-" },
        ).joinToString(" ")
    }

    private fun run(line: String): String {
        val f = line.split(' ')
        val state = GuideState(f[0].takeIf { it != "-" }, f[1].toBooleanStrict(), f[2].toBooleanStrict(), f[3].takeIf { it != "-" }.orEmpty())
        val decision = GuidePolicy.decide(
            state, f[4].toBooleanStrict(), f[5].toBooleanStrict(), f[6].toBooleanStrict(), INTROS, GuidePolicy.Entry.valueOf(f[7]), GUIDE,
        )
        val shown = f[9].takeIf { it != "-" }?.split(',').orEmpty()
        return "$decision\t${GuidePolicy.landOn(f[8], shown, GUIDE)}\t${GuidePolicy.mayShowIntro(state, GuidePolicy.Entry.valueOf(f[7]), INTROS)}"
    }

    companion object {
        const val SEED = 20261207
        const val COUNT = 600
        const val INPUT = "guide-in.txt"
        const val OUTPUT = "guide.tsv"
        private fun page(id: String) = GuidePage(id)
        val INTROS = listOf(Intro("0.5", listOf(page("a"))), Intro("0.6", listOf(page("b"), page("c"))), Intro("0.7", "defgh".map { page("$it") }))
        val GUIDE = listOf(page("p1"), GuidePage("p2", GuideFeature.STROKE_FILTER, page("p3")), page("p4"))
    }
}
