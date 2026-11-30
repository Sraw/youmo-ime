/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.guide

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class GuideStateTest {

    private val intros = listOf(Intro("0.7.0", listOf(GuidePage("a"))), Intro("0.8.0", listOf(GuidePage("b"))))

    @Test
    @Uat("GD-15")
    fun whatHadData() = assertRows(
        "a new install: no prefs, no engine directory, no packs" to {
            assertFalse(GuideState.hadData(firstRun = null, engineDir = false, packs = false))
        },
        // pm clear leaves no prefs, no engine directory, no packs
        "cleared data is a new install; the engine never started before the judging: first_run still true" to {
            assertFalse(GuideState.hadData(firstRun = true, engineDir = false, packs = false))
        },
        "0.6's prefs are an upgrade" to { assertTrue(GuideState.hadData(firstRun = false, engineDir = false, packs = false)) },
        "the engine's directory is an upgrade" to { assertTrue(GuideState.hadData(firstRun = null, engineDir = true, packs = false)) },
        "packs imported with first_run still true are an upgrade" to {
            assertTrue(GuideState.hadData(firstRun = true, engineDir = false, packs = true))
        },
    )

    @Test
    fun aNewInstallTakesTheGuideAndHasSeenTheNewestIntro() {
        assertEquals(GuideState("0.8.0", guidePending = true), GuideState.classify(hadData = false, newestIntro = "0.8.0"))
    }

    @Test
    fun anUpgradeSeesEveryIntro() {
        assertEquals(GuideState(""), GuideState.classify(hadData = true, newestIntro = "0.8.0"))
        assertEquals(listOf("b", "a"), GuidePolicy.unseen(intros, "").map { it.id })
    }

    @Test
    fun anIntroSeenThisVersionDoesNotKnowIsAllSeen() {
        assertEquals(emptyList<GuidePolicy.Shown>(), GuidePolicy.unseen(intros, "0.9.0"))
        val state = GuideState("0.9.0")
        assertFalse(GuidePolicy.mayShowIntro(state, GuidePolicy.Entry.LAUNCHER, intros))
        assertEquals(GuidePolicy.Decision.None(), GuidePolicy.decide(state, true, true, false, intros, GuidePolicy.Entry.LAUNCHER, emptyList()))
    }
}
