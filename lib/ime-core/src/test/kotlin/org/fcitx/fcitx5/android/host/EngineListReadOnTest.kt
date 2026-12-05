/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.runtime.EngineEvent
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Choice
import org.fcitx.fcitx5.android.engine.session.Offer
import org.fcitx.fcitx5.android.engine.session.Snapshot
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test

/**
 * The host keeps the engine's list as fetched and acts by index; an engine that re-orders what it handed out when
 * asked to read on (as PinyinSession once did) must not make a tap take another word, nor a long press act on one.
 */
class EngineListReadOnTest {

    /** W0..W99; reading past [STABLE] puts 相反 at [INSERT_AT], everything after moving one on. Pages of 7. */
    private class ReorderingEngine : EngineHost {
        val list = MutableList(100) { "W$it" }
        var read = 0
        var inserted = false
        var from = 0
        val committed = ArrayList<String>()
        val acted = ArrayList<Pair<Int, String>>()
        val fetches = ArrayList<Pair<Int, Int>>()

        private fun readUntil(n: Int) {
            if (n > read) read = n
            if (read > STABLE && !inserted) {
                list.add(INSERT_AT, ALONE)
                inserted = true
            }
        }

        private fun shown(): Snapshot {
            readUntil(from + PAGE)
            return Snapshot("", "xftq", list.subList(from, from + PAGE).toList(), 0, from > 0, true, handled = true, predicting = false, total = -1, first = from, actionable = true)
        }

        override fun event(im: String, event: Int, arg: Int, learning: Boolean, payload: Action?): Snapshot = when (event) {
            EngineEvent.CHAR -> shown()
            EngineEvent.PAGE_DOWN -> {
                from += PAGE
                shown()
            }
            EngineEvent.PICK -> {
                committed += list[arg]
                Snapshot(list[arg], "", emptyList(), 0, false, false, handled = true, predicting = false)
            }
            EngineEvent.PIN, EngineEvent.BLOCK, EngineEvent.FORGET -> {
                acted += event to list[arg]
                shown()
            }
            else -> Snapshot("", "", emptyList(), 0, false, false, handled = false, predicting = false)
        }

        override fun candidates(im: String, from: Int, count: Int): List<Choice> {
            fetches += from to count
            readUntil(from + count)
            return list.drop(from).take(count).map { Choice(it) }
        }

        override fun offers(im: String, index: Int) = setOf(Offer.PIN, Offer.BLOCK, Offer.FORGET)
        override fun settings(settings: EngineSettings) = Unit
    }

    private class Rig {
        val engine = ReorderingEngine()
        val core = HostCore(engine, VirtualHostClock(), testProfile("D"), firstRun = true).also {
            it.activate(1)
            it.setCapabilities(Capability.PREEDIT or Capability.COMMIT_STRING_WITH_CURSOR)
            it.focus(true)
        }
        val log = mutableListOf<HostEvent>().also { l -> core.events += HostEvents { l += it } }

        fun type() = core.sendKey(Key(KeySyms.fromUnicode('x'.code)))

        fun bar() = log.filterIsInstance<HostEvent.Candidates>().last().candidates.map { it.text }

        fun page() = log.filterIsInstance<HostEvent.Paged>().last().candidates.map { it.text }

        // GridExpandedCandidateWindow's first load: CandidatesPagingSource → getCandidates(offset, 3 × 48)
        fun expand(offset: Int = 5) = core.candidates(offset, 144).map { it.text }
    }

    // each a Rig; the word the host shows at the index is what a tap there commits
    private fun tap(index: Int, shown: String, shows: Rig.() -> Unit) = with(Rig()) {
        shows()
        core.select(index, shown)
        assertEquals(listOf(shown), engine.committed)
    }

    @Test
    fun aTapCommitsTheWordItShowsHoweverFarTheListWasRead() = assertRows(
        "control: the bar's own first 16 read to 39, under STABLE; a tap commits what it shows" to {
            tap(6, "W6") {
                type()
                assertEquals("W6", bar()[6])
            }
        },
        "a tap on the grid: the grid shows the host's copy, W6 at index 6 (offset 5, position 1), 相反 nowhere before 39" to {
            tap(6, "W6") {
                type()
                val grid = expand()
                assertEquals("W6", grid[1])
                assertFalse(grid.take(34).contains(ALONE))
            }
        },
        "a tap on the bar after the grid read further: the grid closed again, no key typed, the bar still shows W7 at 7" to {
            tap(7, "W7") {
                type()
                expand()
                assertEquals("W7", bar()[7])
            }
        },
        "the hardware keyboard's page 2 drawn as W7..W13: its hasNext read on to 46 and the engine moved them on by one" to {
            tap(0, "W7") {
                core.setCandidatePagingMode(1)
                type()
                core.offsetCandidatePage(1)
                assertEquals("W7", page()[0])
            }
        },
    )

    // the offers were asked of index 6: once it holds another word, the act is not done on either
    @Test
    fun aLongPressActIsNotDoneOnAnotherWord() = assertRows(
        "HostCore.triggerCandidateAction: the menu's act for an input method the engines' learning menu does not serve" to {
            with(Rig()) {
                type()
                expand()
                core.candidateActions(6)
                core.triggerCandidateAction(6, EngineEvent.PIN, "W6")
                assertEquals(emptyList<Pair<Int, String>>(), engine.acted)
            }
        },
        "actOnCandidate: the learning menu's act (LearningOps → KotlinHost.learning → actOnCandidate)" to {
            with(Rig()) {
                type()
                expand()
                core.actOnCandidate(6, EngineEvent.BLOCK, "W6")
                assertEquals(emptyList<Pair<Int, String>>(), engine.acted)
            }
        },
    )

    @Test
    fun aLongPressActWhileTheIndexHoldsTheWordIsDone() {
        with(Rig()) {
            type()
            core.candidateActions(6)
            core.triggerCandidateAction(6, EngineEvent.PIN, "W6")
            assertEquals(listOf(EngineEvent.PIN to "W6"), engine.acted)
        }
    }

    @Test
    fun aTapLandingAfterANewSnapshotIsRefused() {
        // control: the list replaced by a key, a tap drawn from the old one is checked against the new and dropped
        with(Rig()) {
            type()
            // the next key reads another list (V0..V99), handed over as a new snapshot
            engine.list.replaceAll { it.replace('W', 'V') }
            type()
            assertFalse(core.select(1, "W1"))
            assertEquals(emptyList<String>(), engine.committed)
        }
    }

    private companion object {
        const val PAGE = 7
        const val STABLE = 39
        const val INSERT_AT = 6
        const val ALONE = "相反"
    }
}
