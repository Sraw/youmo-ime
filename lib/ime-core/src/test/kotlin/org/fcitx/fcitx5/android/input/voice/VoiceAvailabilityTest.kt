/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.input.voice.VoiceAvailability.Card
import org.fcitx.fcitx5.android.input.voice.VoiceAvailability.Reason
import org.fcitx.fcitx5.android.input.voice.VoiceAvailability.Unusable
import org.fcitx.fcitx5.android.input.voice.VoiceAvailability.Usable
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackManifest
import org.fcitx.fcitx5.android.pack.PackRequirement
import org.fcitx.fcitx5.android.pack.PackStatus
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class VoiceAvailabilityTest {

    private fun pack(engine: String, version: Int = 4) = PackManifest(PackKind.VOICE, version, 1, emptyList(), engine = engine)

    private val basic = pack("xasr")
    private val enhanced = pack("fun", version = 2)
    private val needed = PackRequirement(1..1, mapOf("xasr" to 5, "fun" to 3))

    private class Row(val name: String, val status: PackStatus, val funLoads: Boolean?, val said: VoiceAvailability)

    // what the page and the home row say follows from these: the card's sentence by its reason, the home line by the same
    private val table = listOf(
        Row("no voice pack", PackStatus.Missing, null, Unusable(Reason.MISSING)),
        Row("basic in", PackStatus.Ready(basic), null, Usable(enhanced = false)),
        Row("basic in, the runtime not loading: not the basic one's", PackStatus.Ready(basic), false, Usable(enhanced = false)),
        Row("enhanced in", PackStatus.Ready(enhanced), true, Usable(enhanced = true)),
        Row("enhanced in, the runtime not read yet: as if it loads", PackStatus.Ready(enhanced), null, Usable(enhanced = true)),
        Row("enhanced in, the runtime not loading", PackStatus.Ready(enhanced), false, Unusable(Reason.ENHANCED_UNLOADABLE)),
        Row("needs updating: the version wanted", PackStatus.NeedsUpdate(basic, needed), true, Unusable(Reason.NEEDS_UPDATE, 5)),
        Row("the enhanced one needs updating: its engine's version", PackStatus.NeedsUpdate(enhanced, needed), true, Unusable(Reason.NEEDS_UPDATE, 3)),
        Row("damaged", PackStatus.Damaged(basic), true, Unusable(Reason.DAMAGED)),
        Row("for a newer app: the pack's own version", PackStatus.NeedsNewerApp(pack("xasr", version = 9), needed), true, Unusable(Reason.NEEDS_APP, 9)),
    )

    @Test
    fun eachStatusSaysWhetherVoiceRunsAndWhy() {
        assertRows(table, Row::name) { row ->
            val got = VoiceAvailability.of(row.status, row.funLoads)
            assertEquals(row.said, got)
            assertEquals(row.said is Usable, got.usable)
        }
    }

    @Test
    fun theCardIsTheReasonAndNoneWhileVoiceRuns() {
        assertRows(table, Row::name) { row ->
            val got = VoiceAvailability.of(row.status, row.funLoads)
            val card = got.card(importing = false)
            if (got is Unusable) assertEquals(Card(got.reason, got.version, false), card) else assertNull(card)
        }
    }

    @Test
    fun onlyTheEnhancedPackInWaitsOnItsRuntime() {
        assertTrue(VoiceAvailability.runsEnhanced(PackStatus.Ready(enhanced)))
        assertFalse(VoiceAvailability.runsEnhanced(PackStatus.Ready(basic)))
        assertFalse(VoiceAvailability.runsEnhanced(PackStatus.Damaged(enhanced)))
        assertFalse(VoiceAvailability.runsEnhanced(PackStatus.Missing))
    }

    @Test
    fun onlyNoPackAtAllOffersTheImport() {
        assertTrue(Unusable(Reason.MISSING).card(importing = false)!!.offersImport)
        for (reason in Reason.entries - Reason.MISSING) assertFalse(reason.name, Unusable(reason).card(importing = false)!!.offersImport)
    }

    // a text pack's import counts too: the page cannot tell which, so it says only that one is going on
    @Test
    fun anImportGoingOnChangesTheCardOnlyWhereVoiceCannotRun() {
        val missing = Unusable(Reason.MISSING).card(importing = true)!!
        assertTrue(missing.importing)
        assertFalse(missing.offersImport)
        assertNull(Usable(enhanced = false).card(importing = true))
        assertNull(Usable(enhanced = true).card(importing = true))
    }
}
