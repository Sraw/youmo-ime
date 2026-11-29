/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.guide

import org.fcitx.fcitx5.android.Uat
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class GuideStateTest {

    private val intros = listOf(Intro("0.7.0", listOf(GuidePage("a"))), Intro("0.8.0", listOf(GuidePage("b"))))

    @Test
    fun aNewInstallTakesTheGuideAndHasSeenTheNewestIntro() {
        assertFalse(GuideState.hadData(firstRun = null, engineDir = false, packs = false))
        assertEquals(GuideState("0.8.0", guidePending = true), GuideState.classify(hadData = false, newestIntro = "0.8.0"))
    }

    @Test
    @Uat("GD-15")
    fun clearedDataIsANewInstall() {
        // pm clear leaves no prefs, no engine directory, no packs
        assertFalse(GuideState.hadData(firstRun = null, engineDir = false, packs = false))
        // the engine never started in this process before the judging: first_run still true
        assertFalse(GuideState.hadData(firstRun = true, engineDir = false, packs = false))
    }

    @Test
    fun zeroSixPrefsAreAnUpgradeSeeingEveryIntro() {
        assertTrue(GuideState.hadData(firstRun = false, engineDir = false, packs = false))
        assertTrue(GuideState.hadData(firstRun = null, engineDir = true, packs = false))
        assertEquals(GuideState(""), GuideState.classify(hadData = true, newestIntro = "0.8.0"))
        assertEquals(listOf("b", "a"), GuidePolicy.unseen(intros, "").map { it.id })
    }

    @Test
    fun packsImportedWithFirstRunStillTrueAreAnUpgrade() {
        assertTrue(GuideState.hadData(firstRun = true, engineDir = false, packs = true))
    }

    @Test
    fun anIntroSeenThisVersionDoesNotKnowIsAllSeen() {
        assertEquals(emptyList<GuidePolicy.Shown>(), GuidePolicy.unseen(intros, "0.9.0"))
        val state = GuideState("0.9.0")
        assertFalse(GuidePolicy.mayShowIntro(state, GuidePolicy.Entry.LAUNCHER, intros))
        assertEquals(GuidePolicy.Decision.None(), GuidePolicy.decide(state, true, true, false, intros, GuidePolicy.Entry.LAUNCHER, emptyList()))
    }
}
