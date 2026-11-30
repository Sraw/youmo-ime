/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.guide

/** What opening the app shows: the full guide, the version intros, the system's two steps, or nothing. */
object GuidePolicy {

    /** How the app was opened. */
    enum class Entry {
        /** The launcher's icon, or anything carrying no route the keyboard sends. */
        LAUNCHER,

        /** The keyboard's 需要导入文字包. */
        PACK_GATE,

        /** Another settings page the keyboard opens (快速输入, 输入法列表, 按键 …). */
        KEYBOARD_ROUTE,
    }

    /** A page to show; [version] only where pages of several versions are shown together. */
    data class Shown(val id: String, val version: String? = null)

    sealed interface Decision {
        /** The full guide from page [startAt]. */
        data class Full(val startAt: String) : Decision

        /** The intro [pages], after the two system steps if [system]; `intro_seen` becomes [newest] once the first is on screen. */
        data class Intro(val pages: List<Shown>, val system: Boolean, val newest: String) : Decision

        /** The two system steps alone; [seen]: `intro_seen` to write now (intros left with no page for this user). */
        data class SystemOnly(val seen: String? = null) : Decision

        /** [bySkip]: something was due but skipped in this process, which the log says. */
        data class None(val seen: String? = null, val bySkip: Boolean = false) : Decision
    }

    const val WELCOME = "welcome"
    const val ENABLE = "enable"
    const val SELECT = "select"
    const val PACK = "pack"
    const val IMS = "ims"
    const val FEATURE = "f:"

    val SETUP = listOf(WELCOME, ENABLE, SELECT, PACK, IMS)

    const val CAP = 6

    /** Every page the full guide may show, in order: the setup's, then each feature page and what stands in for it. */
    fun pages(guide: List<GuidePage>): List<String> = SETUP + guide.flatMap { it.ids }.map { FEATURE + it }

    /**
     * [intros] old to new, already [Intro.shownTo] this user; [guide] the full guide's feature pages. Read once for the
     * opening it came with: [entry] is LAUNCHER for every later resume.
     */
    fun decide(
        state: GuideState,
        enabled: Boolean,
        selected: Boolean,
        skippedThisProcess: Boolean,
        intros: List<Intro>,
        entry: Entry,
        guide: List<GuidePage>,
    ): Decision {
        val system = (!enabled || !selected) && !skippedThisProcess
        return when (entry) {
            Entry.KEYBOARD_ROUTE -> Decision.None()
            Entry.PACK_GATE -> if (state.guidePending) Decision.Full(PACK) else Decision.None()
            Entry.LAUNCHER -> when {
                state.guidePending -> if (skippedThisProcess) Decision.None(bySkip = true) else Decision.Full(startAt(state.guideStep, enabled, selected, guide))
                else -> {
                    val seen = state.introSeen?.takeIf { !state.introNever }
                    val pages = seen?.let { unseen(intros, it) }.orEmpty()
                    val newest = intros.lastOrNull()?.version
                    when {
                        // left before its first feature page (back on the system steps): not again this process, not seen
                        pages.isNotEmpty() && skippedThisProcess -> Decision.None(bySkip = true)
                        pages.isNotEmpty() && newest != null -> Decision.Intro(pages, system, newest)
                        else -> {
                            // none left for this user: seen, so not judged again at each opening
                            val mark = newest?.takeIf { seen != null && laterThan(intros, seen).isNotEmpty() }
                            if (system) Decision.SystemOnly(mark) else Decision.None(mark, bySkip = skippedThisProcess && (!enabled || !selected))
                        }
                    }
                }
            }
        }
    }

    /** Whether opening the app may show an intro, so the input methods in use are worth reading first. */
    fun mayShowIntro(state: GuideState, entry: Entry, intros: List<Intro>): Boolean =
        entry == Entry.LAUNCHER && !state.guidePending && !state.introNever && state.introSeen?.let { laterThan(intros, it).isNotEmpty() } == true

    // an id this version does not know (a downgrade, a newer backup) is taken as all seen
    private fun laterThan(intros: List<Intro>, seen: String): List<Intro> {
        if (seen.isEmpty()) return intros
        val at = intros.indexOfFirst { it.version == seen }
        return if (at < 0) emptyList() else intros.drop(at + 1)
    }

    /** The pages of the intros after [seen], newest version first, at most [cap]; versions named only when several are. */
    fun unseen(intros: List<Intro>, seen: String, cap: Int = CAP): List<Shown> {
        val pages = laterThan(intros, seen).asReversed().flatMap { intro -> intro.pages.map { intro.version to it.id } }.take(cap)
        val several = pages.map { it.first }.distinct().size > 1
        return pages.map { (version, id) -> Shown(id, version.takeIf { several }) }
    }

    /**
     * Where the full guide goes on: the page it was left on or the first system step not done, whichever comes first;
     * a page this version does not know, the first step not done, else the first feature page.
     */
    fun startAt(step: String, enabled: Boolean, selected: Boolean, guide: List<GuidePage>): String {
        val all = pages(guide)
        val undone = when {
            !enabled -> ENABLE
            !selected -> SELECT
            else -> null
        }
        val left = step.ifEmpty { WELCOME }
        if (left !in all) return undone ?: all.getOrElse(SETUP.size) { IMS }
        return if (undone != null && all.indexOf(undone) < all.indexOf(left)) undone else left
    }

    /** Where [page] lands among the [shown] pages (a feature page may have dropped out): it, else the next one shown. */
    fun landOn(page: String, shown: List<String>, guide: List<GuidePage>): Int {
        if (page in shown) return shown.indexOf(page)
        val all = pages(guide)
        val at = all.indexOf(page)
        return shown.indexOfFirst { all.indexOf(it) > at }.takeIf { it >= 0 } ?: shown.lastIndex
    }
}
