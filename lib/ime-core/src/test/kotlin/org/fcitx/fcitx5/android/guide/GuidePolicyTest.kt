/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.guide

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.SHUANGPIN
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.WUBI
import org.fcitx.fcitx5.android.guide.GuidePolicy.Decision
import org.fcitx.fcitx5.android.guide.GuidePolicy.Entry
import org.fcitx.fcitx5.android.guide.GuidePolicy.Shown
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class GuidePolicyTest {

    private val guide = listOf(
        GuidePage("stroke_filter", GuideFeature.STROKE_FILTER),
        GuidePage("chaizi", GuideFeature.PINYIN_CHAIZI, orElse = GuidePage("chaizi_sp", GuideFeature.SHUANGPIN_CHAIZI)),
        GuidePage("swipe_keys"),
    )
    private val v070 = Intro("0.7.0", listOf(GuidePage("long_phrase"), GuidePage("voice_fun"), GuidePage("sp_chaizi", GuideFeature.SHUANGPIN_CHAIZI)))
    private val intros = listOf(v070)

    private val fresh = GuideState.classify(hadData = false, newestIntro = "0.7.0")
    private val upgraded = GuideState.classify(hadData = true, newestIntro = "0.7.0")
    private val done = GuideState("0.7.0")

    private fun decide(
        state: GuideState,
        entry: Entry = Entry.LAUNCHER,
        enabled: Boolean = true,
        selected: Boolean = true,
        skipped: Boolean = false,
        shown: List<Intro> = intros,
    ) = GuidePolicy.decide(state, enabled, selected, skipped, shown, entry, guide)

    @Test
    @Uat("GD-10", "GD-11")
    fun eachEntry() = assertRows(
        "the pack gate goes to the guide's pack page, though skipped in this process" to {
            assertEquals(Decision.Full("pack"), decide(fresh, Entry.PACK_GATE))
            assertEquals(Decision.Full("pack"), decide(fresh, Entry.PACK_GATE, skipped = true))
            assertEquals(Decision.Full("pack"), decide(fresh.copy(guideStep = "f:swipe_keys"), Entry.PACK_GATE, enabled = false))
        },
        "the pack gate with the guide done opens the packs page alone" to {
            assertEquals(Decision.None(), decide(done, Entry.PACK_GATE))
            assertEquals(Decision.None(), decide(upgraded, Entry.PACK_GATE, enabled = false))
        },
        "a keyboard route shows nothing, guide or intros waiting" to {
            assertEquals(Decision.None(), decide(fresh, Entry.KEYBOARD_ROUTE))
            assertEquals(Decision.None(), decide(upgraded, Entry.KEYBOARD_ROUTE))
            assertEquals(Decision.None(), decide(done, Entry.KEYBOARD_ROUTE, enabled = false))
            // nothing was due: no skip to say in the log
            assertEquals(Decision.None(), decide(fresh, Entry.KEYBOARD_ROUTE, skipped = true))
        },
        "the launcher: the guide, where it was left" to {
            assertEquals(Decision.Full("welcome"), decide(fresh, enabled = false, selected = false))
            assertEquals(Decision.Full("pack"), decide(fresh.copy(guideStep = "pack")))
        },
        "the launcher: intros not seen" to {
            assertEquals(Decision.Intro(listOf(Shown("long_phrase"), Shown("voice_fun"), Shown("sp_chaizi")), false, "0.7.0"), decide(upgraded))
        },
        "the launcher: the two steps first, then the intros" to {
            assertEquals(true, (decide(upgraded, selected = false) as Decision.Intro).system)
        },
        "the launcher: the two steps alone, as before" to {
            assertEquals(Decision.SystemOnly(), decide(done, enabled = false))
            assertEquals(Decision.SystemOnly(), decide(done, selected = false))
        },
        "the launcher: nothing" to {
            assertEquals(Decision.None(), decide(done))
            assertEquals(Decision.None(bySkip = true), decide(done, enabled = false, skipped = true))
        },
        "the launcher before the first start judged (intro_seen null): nothing shown, nothing written" to {
            assertEquals(Decision.None(), decide(GuideState(introSeen = null)))
            assertEquals(Decision.SystemOnly(), decide(GuideState(introSeen = null), enabled = false))
            assertFalse(GuidePolicy.mayShowIntro(GuideState(introSeen = null), Entry.LAUNCHER, intros))
        },
    )

    @Test
    @Uat("GD-10")
    fun leftByBackOnTheFirstPageFromThePackGateItIsNotShownAgain() {
        assertEquals(Decision.Full("pack"), decide(fresh, Entry.PACK_GATE))
        // the entry used once: the next resume is the launcher's, and back skipped it in this process
        assertEquals(Decision.None(bySkip = true), decide(fresh, Entry.LAUNCHER, enabled = false, skipped = true))
    }

    @Test
    fun anIntroLeftOnItsSystemStepsIsNotShownAgainThisProcessNorSeen() {
        assertEquals(Decision.None(bySkip = true), decide(upgraded, enabled = false, skipped = true))
        assertEquals(Decision.None(bySkip = true), decide(upgraded, skipped = true))
        // a new process decides again
        assertTrue((decide(upgraded, enabled = false) as Decision.Intro).system)
    }

    @Test
    fun skippingTheGuideOrItsIntroSeesUpToTheNewest() {
        // the guide's end writes the newest intro, so no intro follows a finished guide
        assertEquals(Decision.None(), decide(fresh.copy(guidePending = false)))
        assertEquals("0.7.0", fresh.introSeen)
        // a guide left unfinished at an upgrade carries on, and its end is the new newest
        val v080 = Intro("0.8.0", listOf(GuidePage("x")))
        assertEquals(Decision.Full("welcome"), decide(fresh, shown = intros + v080))
        assertEquals("0.8.0", GuideState.classify(false, (intros + v080).last().version).introSeen)
    }

    @Test
    @Uat("GD-06", "GD-07")
    fun goingOnWhereItWasLeft() = assertRows(
        "the page left on, or the first system step not done, whichever is first" to {
            assertEquals("ims", GuidePolicy.startAt("ims", enabled = true, selected = true, guide))
            assertEquals("select", GuidePolicy.startAt("ims", enabled = true, selected = false, guide))
            assertEquals("enable", GuidePolicy.startAt("select", enabled = false, selected = false, guide))
            assertEquals("welcome", GuidePolicy.startAt("welcome", enabled = false, selected = false, guide))
            assertEquals("welcome", GuidePolicy.startAt("", enabled = false, selected = false, guide))
        },
        "the input method turned off meanwhile: back to the enable page" to {
            assertEquals("enable", GuidePolicy.startAt("f:chaizi", enabled = false, selected = true, guide))
            assertEquals(Decision.Full("enable"), decide(fresh.copy(guideStep = "f:swipe_keys"), enabled = false))
        },
        "a page this version does not know: the first step not done, else the first feature page" to {
            assertEquals("select", GuidePolicy.startAt("gone", enabled = true, selected = false, guide))
            assertEquals("f:stroke_filter", GuidePolicy.startAt("gone", enabled = true, selected = true, guide))
            assertEquals("ims", GuidePolicy.startAt("gone", enabled = true, selected = true, emptyList()))
        },
        "a stand-in page is known" to {
            assertEquals("f:chaizi_sp", GuidePolicy.startAt("f:chaizi_sp", enabled = true, selected = true, guide))
        },
    )

    @Test
    fun aFeaturePageNoLongerShownLandsOnTheNext() {
        val shown = GuidePolicy.SETUP + listOf("f:stroke_filter", "f:swipe_keys")
        assertEquals(shown.indexOf("f:swipe_keys"), GuidePolicy.landOn("f:chaizi", shown, guide))
        assertEquals(shown.indexOf("ims"), GuidePolicy.landOn("ims", shown, guide))
        assertEquals(shown.lastIndex - 1, GuidePolicy.landOn("f:swipe_keys", shown.dropLast(1), guide))
        assertEquals(GuidePolicy.SETUP + listOf("f:stroke_filter", "f:chaizi", "f:chaizi_sp", "f:swipe_keys"), GuidePolicy.pages(guide))
    }

    @Test
    @Uat("GD-13")
    fun neverAgain() {
        val never = upgraded.copy(introNever = true)
        assertEquals(Decision.None(), decide(never))
        assertEquals(Decision.SystemOnly(), decide(never, enabled = false))
        assertFalse(GuidePolicy.mayShowIntro(never, Entry.LAUNCHER, intros))
        assertTrue(GuidePolicy.mayShowIntro(upgraded, Entry.LAUNCHER, intros))
        assertFalse(GuidePolicy.mayShowIntro(upgraded, Entry.KEYBOARD_ROUTE, intros))
        assertFalse(GuidePolicy.mayShowIntro(fresh, Entry.LAUNCHER, intros))
    }

    @Test
    fun severalVersionsNewestFirstAtMostSixNamedOnlyWhenSeveral() {
        val v080 = Intro("0.8.0", listOf(GuidePage("a"), GuidePage("b"), GuidePage("c"), GuidePage("d")))
        val v090 = Intro("0.9.0", listOf(GuidePage("e"), GuidePage("f")))
        val all = listOf(v070, v080, v090)
        assertEquals(
            listOf(Shown("e", "0.9.0"), Shown("f", "0.9.0"), Shown("a", "0.8.0"), Shown("b", "0.8.0"), Shown("c", "0.8.0"), Shown("d", "0.8.0")),
            GuidePolicy.unseen(all, ""),
        )
        assertEquals(listOf(Shown("e", "0.9.0"), Shown("f", "0.9.0"), Shown("a", "0.8.0"), Shown("b", "0.8.0"), Shown("c", "0.8.0"), Shown("d", "0.8.0")), GuidePolicy.unseen(all, "0.7.0"))
        assertEquals(listOf(Shown("e"), Shown("f")), GuidePolicy.unseen(all, "0.8.0"))
        assertEquals(emptyList<Shown>(), GuidePolicy.unseen(all, "0.9.0"))
        assertEquals("the oldest dropped first", listOf(Shown("e"), Shown("f")), GuidePolicy.unseen(all, "0.7.0", cap = 2))
        assertEquals("0.9.0", (decide(upgraded, shown = all) as Decision.Intro).newest)
    }

    @Test
    fun noPageLeftForTheUserShowsNothingAndIsSeen() {
        val forWubi = intros.map { it.shownTo(Uses(listOf(WUBI))) }
        assertEquals(listOf("long_phrase", "voice_fun"), (decide(upgraded, shown = forWubi) as Decision.Intro).pages.map { it.id })
        val onlySp = listOf(Intro("0.7.0", listOf(GuidePage("sp_chaizi", GuideFeature.SHUANGPIN_CHAIZI))))
        val none = onlySp.map { it.shownTo(Uses(listOf(WUBI))) }
        assertEquals(Decision.None(seen = "0.7.0"), decide(upgraded, shown = none))
        assertEquals(Decision.SystemOnly(seen = "0.7.0"), decide(upgraded, shown = none, enabled = false))
        assertEquals(listOf("sp_chaizi"), (decide(upgraded, shown = onlySp.map { it.shownTo(Uses(listOf(SHUANGPIN))) }) as Decision.Intro).pages.map { it.id })
        // seen already: nothing to write
        assertEquals(Decision.None(), decide(done, shown = none))
    }
}
