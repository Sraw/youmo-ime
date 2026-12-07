/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.guide.GuideFeature
import org.fcitx.fcitx5.android.guide.GuideOpening
import org.fcitx.fcitx5.android.guide.GuidePackPage
import org.fcitx.fcitx5.android.guide.GuidePage
import org.fcitx.fcitx5.android.guide.GuidePolicy
import org.fcitx.fcitx5.android.guide.GuideState
import org.fcitx.fcitx5.android.guide.Intro
import org.fcitx.fcitx5.android.guide.Uses
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.pack.ImportResult
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackManifest
import org.fcitx.fcitx5.android.pack.PackRequirement
import org.fcitx.fcitx5.android.pack.PackStatus
import org.fcitx.fcitx5.android.pack.Refusal
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

class RustGuideTest {

    private val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity", "settings")

    private val intros = listOf(
        Intro("0.5", listOf(GuidePage("a"))),
        Intro("0.6", listOf(GuidePage("b"), GuidePage("c"))),
        Intro("0.7", "defgh".map { GuidePage(it.toString()) }),
    )
    private val guide = listOf(GuidePage("p1"), GuidePage("p2", GuideFeature.STROKE_FILTER, GuidePage("p3")), GuidePage("p4"))

    // the corpus guide_parity.rs and ime-eval's GuidePolicyParityTest hold Rust and Kotlin to, through this wrapper
    @Test
    fun decidesTheCorpusAsKotlinDid() {
        val made = File(dir, "guide-in.txt").readLines().map { line ->
            val f = line.split(' ')
            val state = GuideState(f[0].takeUnless { it == "-" }, f[1].toBoolean(), f[2].toBoolean(), f[3].takeUnless { it == "-" }.orEmpty())
            val entry = GuidePolicy.Entry.valueOf(f[7])
            val shown = if (f[9] == "-") emptyList() else f[9].split(',')
            val decision = RustGuide.decide(state, f[4].toBoolean(), f[5].toBoolean(), f[6].toBoolean(), intros, entry, guide)
            "$decision\t${RustGuide.landOn(f[8], shown, guide)}\t${RustGuide.mayShowIntro(state, entry, intros)}"
        }
        assertEquals(File(dir, "guide.tsv").readLines(), made)
    }

    @Test
    fun aFirstStartIsJudgedAsKotlinDoes() {
        for (firstRun in listOf(null, true, false)) for (engine in listOf(true, false)) for (packs in listOf(true, false)) {
            assertEquals(GuideState.hadData(firstRun, engine, packs), RustGuide.hadData(firstRun, engine, packs))
        }
        for (had in listOf(true, false)) assertEquals(GuideState.classify(had, "0.7"), RustGuide.classify(had, "0.7"))
    }

    @Test
    fun showsEachPageOrItsStandInAsKotlinDoes() {
        val pages = GuideFeature.entries.map { GuidePage("x$it", it, GuidePage("y$it", GuideFeature.STROKE_FILTER, GuidePage("z$it"))) } +
            GuidePage("lone", GuideFeature.SHUANGPIN_CHAIZI)
        val ims = InputMethodCatalog.LISTED.map { it.name }
        for (im in ims) for (keyboard in ImKeyboard.entries) {
            val uses = Uses(listOf(im), ImKeyboards.Chosen(pinyin = keyboard))
            assertEquals("$im $keyboard", GuidePage.shownTo(pages, uses), RustGuide.shownTo(pages, uses))
        }
        val uses = Uses(ims.take(2))
        assertEquals(intros.last().shownTo(uses), RustGuide.shownTo(intros.last(), uses))
    }

    @Test
    fun anOpeningGoesAsKotlinsDoes() {
        val kotlin = GuideOpening(GuidePolicy.Entry.PACK_GATE)
        val rust = RustGuideOpening(GuidePolicy.Entry.PACK_GATE)
        fun same(step: String, k: Any?, r: Any?) = assertEquals(step, k, r)
        same("resumed", kotlin.resumed(), rust.resumed())
        same("again", kotlin.resumed(), rust.resumed())
        kotlin.opened(); rust.opened()
        same("left", kotlin.userLeft(), rust.userLeft())
        same("answered opening", kotlin.answered(true, false), rust.answered(true, false))
        kotlin.notOpened(); rust.notOpened()
        same("left away", kotlin.userLeft(), rust.userLeft())
        same("saved", kotlin.saved(false), rust.saved(false))
        kotlin.restarted(); rust.restarted()
        same("resumed after", kotlin.resumed(), rust.resumed())
        same("paused", kotlin.paused(false), rust.paused(false))
        same("rotated", kotlin.paused(true), rust.paused(true))
        kotlin.newIntent(GuidePolicy.Entry.KEYBOARD_ROUTE); rust.newIntent(GuidePolicy.Entry.KEYBOARD_ROUTE)
        same("new intent", kotlin.resumed(), rust.resumed())
        same("restored", GuideOpening(decide = false).resumed(), RustGuideOpening(decide = false).resumed())
    }

    @Test
    fun thePackPageSaysWhatKotlinsDoes() {
        fun pack(kind: PackKind = PackKind.TEXT, version: Int = 1, sha: Char = '0', engine: String = kind.engine) =
            PackManifest(kind, version, 1, listOf(PackManifest.Entry("${kind.id}/a", 1, sha.toString().repeat(64))), engine = engine)
        val v1 = pack()
        val statuses = listOf(
            PackStatus.Missing, PackStatus.Ready(v1), PackStatus.Damaged(v1),
            PackStatus.NeedsUpdate(v1, PackRequirement.of(PackKind.TEXT, 1, 2)), PackStatus.NeedsNewerApp(v1, PackRequirement.of(PackKind.TEXT, 1, 2)),
        )
        val results = listOf(
            ImportResult.Imported(v1, null), ImportResult.Imported(pack(version = 2), v1), ImportResult.Imported(v1, pack(version = 3)),
            ImportResult.Imported(v1, pack(engine = "other")), ImportResult.Imported(pack(PackKind.VOICE), null),
            ImportResult.Imported(pack(sha = '1'), null), ImportResult.KeptNewer(v1, pack(version = 3)), ImportResult.AlreadyThere(v1),
            ImportResult.Refused(Refusal.BadFile("a")),
        )
        for (s in statuses + PackStatus.Ready(pack(version = 2))) {
            assertEquals(GuidePackPage.warns(s), RustGuide.warns(s))
            for (r in results) assertEquals("$r $s", GuidePackPage.restates(r, s), RustGuide.restates(r, s))
        }
    }
}
