/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.learn

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Demote
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.DemoteRow
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Unknown
import org.fcitx.fcitx5.android.engine.platform.MemoryFiles
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayOutputStream

/** 往后排 in the record ([Demote], [DemoteRow]): set and lifted, by a pick too, the same replayed and folded; an older build keeps it as it is. */
class DemoteLogTest {
    private val dir = MemoryFiles()
    private val clock = FakeClock()
    private val shi = Code(Kinds.FULL, "shi")
    private val shi2 = Words.of("是", "shi")

    private fun open(files: MemoryFiles = dir) = LearnLog(files.file(LearnLog.FILE), clock, compactAt = 1L shl 30, foldDaily = false).also { it.open() }

    private fun LearnLog.commit(vararg rows: Row) = checkNotNull(record(rows.toList()))

    @Test
    fun aWordIsDemotedAndBack() {
        val log = open()
        log.demote(shi, "是", "shi", on = true)
        log.demote(shi, "时", "shi", on = true)
        assertEquals(mapOf(shi to setOf(shi2, Words.of("时", "shi"))), log.state.demoted)
        log.demote(shi, "是", "shi", on = false)
        log.demote(shi, "时", "shi", on = false)
        assertTrue(log.state.demoted.isEmpty())
        assertTrue(log.state.isEmpty())
    }

    // only a pick of it, under its own keys and reading: not a sentence holding it, nor another reading or code
    @Test
    fun aPickOfItWhereItWasDemotedLiftsIt() {
        val log = open()
        log.demote(shi, "是", "shi", on = true)
        log.commit(row("shide", "是的", "shi de"), row("shi", "是", "shi", flags = Row.WORD))
        log.commit(row("shi", "是", "si"))
        log.commit(row("shi", "是", "shi", kind = Kinds.nineKeys("abc")))
        log.commit(row("shi", "是", "shi", flags = Row.WHOLE))
        assertEquals(setOf(shi2), log.state.demoted[shi])
        log.commit(row("shi", "是", "shi"))
        assertTrue(log.state.demoted.isEmpty())
    }

    // a table's demotion has no reading: a pick of the text lifts it
    @Test
    fun aDemotionWithNoReadingIsLiftedByTheText() {
        val log = open()
        val wq = Code(Kinds.table("engine-wbx"), "wq")
        log.demote(wq, "你", "", on = true)
        log.commit(row("wq", "你", kind = Kinds.table("engine-wbx")))
        assertTrue(log.state.demoted.isEmpty())
    }

    // undone, two lifted at once come back in the order they were lifted, as the Rust engine's do: 取消往后排 takes the
    // first that matches
    @Test
    fun theLiftedComeBackInTheirOrder() {
        val bare = Words.of("是", "")
        fun liftedAndUndone(order: List<Words>) {
            val log = open(MemoryFiles())
            for (w in order) log.demote(shi, w.text, w.reading, on = true)
            val c = log.commit(row("shi", "是", "shi"))
            assertTrue(log.state.demoted.isEmpty())
            assertTrue(log.undoRecent(c.seq, c))
            assertEquals(order, log.state.demoted[shi]?.toList())
        }
        assertRows(
            "demoted as read, then bare" to { liftedAndUndone(listOf(shi2, bare)) },
            "bare first: not by reading, nor by hash" to { liftedAndUndone(listOf(bare, shi2)) },
        )
    }

    @Test
    fun theLiftingCommitTakenBackDemotesItAgain() {
        val log = open()
        log.demote(shi, "是", "shi", on = true)
        val c = log.commit(row("shi", "是", "shi"))
        assertTrue(log.state.demoted.isEmpty())
        assertTrue(log.undoRecent(c.seq, c))
        assertEquals(setOf(shi2), log.state.demoted[shi])
        // read again from the file: the same
        log.close()
        assertEquals(setOf(shi2), open().state.demoted[shi])
    }

    @Test
    fun aDemotedWordPinnedIsDemotedNoMore() {
        val log = open()
        log.demote(shi, "是", "shi", on = true)
        log.demote(shi, "时", "shi", on = true)
        log.pin(shi, "是", "shi", on = true)
        assertEquals(setOf(Words.of("时", "shi")), log.state.demoted[shi])
        assertEquals(shi2, log.state.pins[shi])
    }

    @Test
    fun aFoldKeepsTheDemotionsAsTheTailHadThem() {
        val log = open()
        log.demote(shi, "是", "shi", on = true)
        log.demote(Code(Kinds.shuangpin("Ziranma"), "ui"), "是", "shi", on = true)
        log.demote(shi, "时", "shi", on = true)
        log.commit(row("shi", "时", "shi"))
        val live = log.state.dump()
        log.close()
        clock.days(2)
        val out = ByteArrayOutputStream()
        assertTrue(LearnLog.fold(dir.file(LearnLog.FILE).read(), LearnClock.cut(clock), out))
        val folded = LearnLog.replay(out.toByteArray())
        assertEquals(live, folded.dump())
        assertEquals(2, folded.snapshot(0).count { it is DemoteRow })
    }

    // contract: the record format of both types, which a newer build's reader decodes the same
    @Test
    fun theRecordsReadBackAsWritten() {
        val records = listOf(Demote(29_874_002, 3, shi, "是", "shi", true), Demote(29_874_003, 3, shi, "是", "shi", false), DemoteRow(shi, "是", "shi"))
        for (r in records) assertEquals(r, LearnRecords.decode(LearnRecords.encode(r)))
    }

    // contract: what an older build does with them, which reads neither type: kept as it is and written back the
    // same. A record's frame (RecordFormat.record): length (4), type (1), the fields, CRC (4)
    @Test
    @Uat("PR-74")
    fun anOlderBuildKeepsThemAsTheyAre() {
        for (r in listOf(Demote(29_874_002, 3, shi, "是", "shi", true), DemoteRow(shi, "是", "shi"))) {
            val bytes = LearnRecords.encode(r)
            val unread: Byte = if (r is Demote) UNREAD_EVENT else UNREAD_ROW
            val asOlder = LearnRecords.FORMAT.record(unread) { write(bytes, LENGTH + TYPE, bytes.size - LENGTH - TYPE - CRC) }
            val kept = LearnRecords.decode(asOlder)
            assertTrue(kept is Unknown)
            assertEquals(asOlder.toList(), LearnRecords.encode(kept!!).toList())
        }
    }

    private companion object {
        // types no build reads: as an older build sees 18 and 50
        const val UNREAD_EVENT: Byte = 27
        const val UNREAD_ROW: Byte = 64
        const val LENGTH = 4
        const val TYPE = 1
        const val CRC = 4
    }
}
