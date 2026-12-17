/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.guide.GuideFeature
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
import org.fcitx.fcitx5.android.pack.PackStatus
import org.fcitx.fcitx5.android.pack.Refusal
import org.fcitx.fcitx5.android.pack.packRequirement
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import java.io.File

class RustGuideTest {
    @get:Rule
    val t = Told()

    private val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity", "settings")

    private val intros = listOf(
        Intro("0.5", listOf(GuidePage("a"))),
        Intro("0.6", listOf(GuidePage("b"), GuidePage("c"))),
        Intro("0.7", "defgh".map { GuidePage(it.toString()) }),
    )
    private val guide = listOf(GuidePage("p1"), GuidePage("p2", GuideFeature.STROKE_FILTER, GuidePage("p3")), GuidePage("p4"))

    // guide_parity.rs' corpus, through this wrapper
    @Test
    fun decidesTheCorpus() {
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
    fun aFirstStartIsJudged() {
        for (firstRun in listOf(null, true, false)) for (engine in listOf(true, false)) for (packs in listOf(true, false)) {
            t += RustGuide.hadData(firstRun, engine, packs)
        }
        for (had in listOf(true, false)) t += RustGuide.classify(had, "0.7")
    }

    @Test
    fun showsEachPageOrItsStandIn() {
        val pages = GuideFeature.entries.map { GuidePage("x$it", it, GuidePage("y$it", GuideFeature.STROKE_FILTER, GuidePage("z$it"))) } +
            GuidePage("lone", GuideFeature.SHUANGPIN_CHAIZI)
        val ims = InputMethodCatalog.LISTED.map { it.name }
        for (im in ims) for (keyboard in ImKeyboard.entries) {
            val uses = Uses(listOf(im), ImKeyboards.Chosen(pinyin = keyboard))
            t += RustGuide.shownTo(pages, uses)
        }
        val uses = Uses(ims.take(2))
        t += RustGuide.shownTo(intros.last(), uses)
    }

    @Test
    fun anOpeningsSteps() {
        val rust = RustGuideOpening(GuidePolicy.Entry.PACK_GATE)
        t += "resumed ${rust.resumed()}"
        t += "again ${rust.resumed()}"
        rust.opened()
        t += "left ${rust.userLeft()}"
        t += "answered opening ${rust.answered(true, false)}"
        rust.notOpened()
        t += "left away ${rust.userLeft()}"
        t += "saved ${rust.saved(false)}"
        rust.restarted()
        t += "resumed after ${rust.resumed()}"
        t += "paused ${rust.paused(false)}"
        t += "rotated ${rust.paused(true)}"
        rust.newIntent(GuidePolicy.Entry.KEYBOARD_ROUTE)
        t += "new intent ${rust.resumed()}"
        t += "restored ${RustGuideOpening(decide = false).resumed()}"
    }

    @Test
    fun whatThePackPageSays() {
        fun pack(kind: PackKind = PackKind.TEXT, version: Int = 1, sha: Char = '0', engine: String = kind.engine) =
            PackManifest(kind, version, 1, listOf(PackManifest.Entry("${kind.id}/a", 1, sha.toString().repeat(64))), engine = engine)
        val v1 = pack()
        val statuses = listOf(
            PackStatus.Missing, PackStatus.Ready(v1), PackStatus.Damaged(v1),
            PackStatus.NeedsUpdate(v1, packRequirement(PackKind.TEXT, 1, 2)), PackStatus.NeedsNewerApp(v1, packRequirement(PackKind.TEXT, 1, 2)),
        )
        val results = listOf(
            ImportResult.Imported(v1, null), ImportResult.Imported(pack(version = 2), v1), ImportResult.Imported(v1, pack(version = 3)),
            ImportResult.Imported(v1, pack(engine = "other")), ImportResult.Imported(pack(PackKind.VOICE), null),
            ImportResult.Imported(pack(sha = '1'), null), ImportResult.KeptNewer(v1, pack(version = 3)), ImportResult.AlreadyThere(v1),
            ImportResult.Refused(Refusal.BadFile("a")),
        )
        for (s in statuses + PackStatus.Ready(pack(version = 2))) {
            t += RustGuide.warns(s)
            for (r in results) t += RustGuide.restates(r, s)
        }
    }
}
