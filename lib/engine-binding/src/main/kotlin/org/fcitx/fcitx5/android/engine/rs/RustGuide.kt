/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.rs.ffi.RsGuideDecision
import org.fcitx.fcitx5.android.engine.rs.ffi.RsGuideEntry
import org.fcitx.fcitx5.android.engine.rs.ffi.RsGuideOpening
import org.fcitx.fcitx5.android.engine.rs.ffi.RsGuidePage
import org.fcitx.fcitx5.android.engine.rs.ffi.RsGuideState
import org.fcitx.fcitx5.android.engine.rs.ffi.RsIntro
import org.fcitx.fcitx5.android.engine.rs.ffi.RsPackStatus
import org.fcitx.fcitx5.android.engine.rs.ffi.guideClassify
import org.fcitx.fcitx5.android.engine.rs.ffi.guideDecide
import org.fcitx.fcitx5.android.engine.rs.ffi.guideHadData
import org.fcitx.fcitx5.android.engine.rs.ffi.guideLandOn
import org.fcitx.fcitx5.android.engine.rs.ffi.guideMayShowIntro
import org.fcitx.fcitx5.android.engine.rs.ffi.guidePackRestates
import org.fcitx.fcitx5.android.engine.rs.ffi.guidePackWarns
import org.fcitx.fcitx5.android.engine.rs.ffi.guideShownTo
import org.fcitx.fcitx5.android.guide.GuideFeature
import org.fcitx.fcitx5.android.guide.GuideOpening
import org.fcitx.fcitx5.android.guide.GuidePackPage
import org.fcitx.fcitx5.android.guide.GuidePage
import org.fcitx.fcitx5.android.guide.GuidePolicy
import org.fcitx.fcitx5.android.guide.GuideState
import org.fcitx.fcitx5.android.guide.Intro
import org.fcitx.fcitx5.android.guide.Uses
import org.fcitx.fcitx5.android.pack.ImportResult
import org.fcitx.fcitx5.android.pack.PackStatus

/**
 * The guide on `youmo-settings`' and `youmo-pack`'s, as every platform decides it; ime-core's [GuidePolicy], [GuideState],
 * [GuidePage.shownTo] and [GuidePackPage] stay as their oracle in tests. Each throws a [LinkageError] where the library
 * does not load. Values in, values out: nothing calls back, so Robolectric runs it too.
 */
object RustGuide {
    fun hadData(firstRun: Boolean?, engineDir: Boolean, packs: Boolean): Boolean = guideHadData(firstRun, engineDir, packs)

    fun classify(hadData: Boolean, newestIntro: String): GuideState = guideClassify(hadData, newestIntro).let {
        GuideState(it.introSeen, it.introNever, it.guidePending, it.guideStep)
    }

    fun decide(
        state: GuideState,
        enabled: Boolean,
        selected: Boolean,
        skippedThisProcess: Boolean,
        intros: List<Intro>,
        entry: GuidePolicy.Entry,
        guide: List<GuidePage>,
    ): GuidePolicy.Decision = when (
        val d = guideDecide(state.toRs(), enabled, selected, skippedThisProcess, intros.map { it.toRs() }, entry.toRs(), guide.map { it.toRs() })
    ) {
        is RsGuideDecision.Full -> GuidePolicy.Decision.Full(d.startAt)
        is RsGuideDecision.Intro -> GuidePolicy.Decision.Intro(d.pages.map { GuidePolicy.Shown(it.id, it.version) }, d.system, d.newest)
        is RsGuideDecision.SystemOnly -> GuidePolicy.Decision.SystemOnly(d.seen)
        is RsGuideDecision.Home -> GuidePolicy.Decision.None(d.seen, d.bySkip)
    }

    fun mayShowIntro(state: GuideState, entry: GuidePolicy.Entry, intros: List<Intro>): Boolean =
        guideMayShowIntro(state.toRs(), entry.toRs(), intros.map { it.toRs() })

    fun landOn(page: String, shown: List<String>, guide: List<GuidePage>): Int = guideLandOn(page, shown, guide.map { it.toRs() }).toInt()

    /** Each of [pages] or its stand-in for [uses], as [GuidePage.shownTo]; who a feature is for the app says ([GuideFeature.availableTo]). */
    fun shownTo(pages: List<GuidePage>, uses: Uses): List<GuidePage> =
        guideShownTo(pages.map { it.toRs() }, GuideFeature.entries.filter { it.availableTo(uses) }.map { it.name }).map { it.toKotlin() }

    fun shownTo(intro: Intro, uses: Uses): Intro = intro.copy(pages = shownTo(intro.pages, uses))

    /** [GuidePackPage.warns]'s. */
    fun warns(status: PackStatus): Boolean = guidePackWarns(status.toRs())

    /** [GuidePackPage.restates]'s: only a pack imported can go unsaid. */
    fun restates(result: ImportResult, status: PackStatus): Boolean =
        result is ImportResult.Imported && guidePackRestates(result.manifest.toRs(), result.replaced?.toRs(), status.toRs())
}

/** [GuideOpening] on `youmo-settings`'; throws a [LinkageError] where the library does not load. */
class RustGuideOpening(entry: GuidePolicy.Entry = GuidePolicy.Entry.LAUNCHER, decide: Boolean? = null) {
    private val opening = RsGuideOpening(entry.toRs(), decide)

    fun resumed(): GuidePolicy.Entry? = opening.resumed()?.toKotlin()

    fun restarted() = opening.restarted()

    fun userLeft(): String = opening.userLeft()

    fun paused(changingConfigurations: Boolean): String? = opening.paused(changingConfigurations)

    fun opened() = opening.opened()

    fun notOpened() = opening.notOpened()

    fun newIntent(entry: GuidePolicy.Entry) = opening.newIntent(entry.toRs())

    fun saved(reading: Boolean): Boolean = opening.saved(reading)

    fun answered(started: Boolean, changingConfigurations: Boolean): Boolean = opening.answered(started, changingConfigurations)
}

private fun GuidePolicy.Entry.toRs() = when (this) {
    GuidePolicy.Entry.LAUNCHER -> RsGuideEntry.LAUNCHER
    GuidePolicy.Entry.PACK_GATE -> RsGuideEntry.PACK_GATE
    GuidePolicy.Entry.KEYBOARD_ROUTE -> RsGuideEntry.KEYBOARD_ROUTE
}

private fun RsGuideEntry.toKotlin() = when (this) {
    RsGuideEntry.LAUNCHER -> GuidePolicy.Entry.LAUNCHER
    RsGuideEntry.PACK_GATE -> GuidePolicy.Entry.PACK_GATE
    RsGuideEntry.KEYBOARD_ROUTE -> GuidePolicy.Entry.KEYBOARD_ROUTE
}

private fun GuideState.toRs() = RsGuideState(introSeen, introNever, guidePending, guideStep)

private fun GuidePage.toRs(): RsGuidePage {
    val chain = generateSequence(this) { it.orElse }.toList()
    return RsGuidePage(chain.map { it.id }, chain.map { it.feature.name })
}

private fun RsGuidePage.toKotlin(): GuidePage =
    ids.zip(features).foldRight(null as GuidePage?) { (id, feature), orElse -> GuidePage(id, GuideFeature.valueOf(feature), orElse) } ?: error("a page has an id")

private fun Intro.toRs() = RsIntro(version, pages.map { it.toRs() })

private fun PackStatus.toRs(): RsPackStatus = when (this) {
    PackStatus.Missing -> RsPackStatus.Missing
    is PackStatus.Ready -> RsPackStatus.Ready(manifest.toRs())
    is PackStatus.NeedsUpdate -> RsPackStatus.NeedsUpdate(manifest.toRs())
    is PackStatus.NeedsNewerApp -> RsPackStatus.NeedsNewerApp(manifest.toRs())
    is PackStatus.Damaged -> RsPackStatus.Damaged(manifest.toRs())
}
