/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.learn.backup

import org.fcitx.fcitx5.android.engine.learn.Code
import org.fcitx.fcitx5.android.engine.learn.FakeClock
import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.LearnLog
import org.fcitx.fcitx5.android.engine.learn.LearnRecord
import org.fcitx.fcitx5.android.engine.learn.LearnRecords
import org.fcitx.fcitx5.android.engine.learn.LearnState
import org.fcitx.fcitx5.android.engine.learn.corrected
import org.fcitx.fcitx5.android.engine.learn.row
import org.fcitx.fcitx5.android.engine.platform.MemoryFiles
import org.fcitx.fcitx5.android.engine.store.RecordFormat
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.IOException

class LearnBackupTest {

    private val root = MemoryFiles()

    private val head = BackupHead(1_792_461_600_000L, 3, 42L, BackupHead.SAVED, "0.3.1")

    private fun learned(): LearnState {
        val log = LearnLog(null, FakeClock()).apply { open() }
        log.record(listOf(corrected("ni", "拟", "ni")))
        log.record(listOf(row("hao", "好", "hao", prev = "拟")))
        log.pin(Code(Kinds.FULL, "nh"), "你好", "ni hao", on = true)
        log.state.apply(LearnRecord.NoPredictRow("你", "好"))
        return log.state
    }

    @Test
    fun aBackupReadsBackAsWritten() {
        val state = learned()
        val added = listOf(ListedWord("幽默", "you'mo"))
        val blocked = listOf(ListedWord("坏词", "huai'ci"))
        val read = LearnBackup.read(LearnBackup.bytes(head, state, added, blocked))
        assertEquals(head, read.head)
        assertEquals(state.dump(), read.state.dump())
        assertEquals(added, read.added)
        assertEquals(blocked, read.blocked)
        assertTrue(("你" to "好") in read.state.noPredict)
    }

    @Test
    fun theAddressBarsBookReadsBackAndAnOlderBackupHasNone() {
        val book = AddressData("3\t@qq.com\n1\t.org", "2\tzhang@qq.com")
        assertEquals(book, LearnBackup.read(LearnBackup.bytes(head, learned(), emptyList(), emptyList(), book)).addresses)
        assertEquals(AddressData("", ""), LearnBackup.read(LearnBackup.bytes(head, learned(), emptyList(), emptyList(), AddressData("", ""))).addresses)
        assertNull(LearnBackup.read(LearnBackup.bytes(head, learned(), emptyList(), emptyList())).addresses)
        assertNull(LearnBackup.read(logBytes(learned())).addresses)
        // contract: of this file's range, which older builds skip as a later build's (ORIGIN aside), so a
        // newer backup restores on them; mutation cannot see it
        for (type in listOf(LearnBackup.ADDRESS_COUNTS, LearnBackup.ADDRESSES)) {
            assertTrue(type in 70..79 && type != BackupMerge.ORIGIN && type != LearnBackup.END)
        }
    }

    @Test
    fun voicesAlwaysReadsBackAndAnOlderBackupHasNone() {
        val added = listOf(ListedWord("攻势", "gong'shi"), ListedWord("徐婧", "xu'jing"))
        val read = LearnBackup.read(LearnBackup.bytes(head, learned(), added, emptyList(), voiceAlways = listOf("攻势")))
        assertEquals(listOf("攻势"), read.voiceAlways)
        assertEquals(added, read.added)
        assertEquals(emptyList<String>(), LearnBackup.read(LearnBackup.bytes(head, learned(), added, emptyList())).voiceAlways)
        // contract: of this file's range, which older builds skip as a later build's, so a newer backup restores on
        // them with its words, unmarked; mutation cannot see it
        assertTrue(LearnBackup.VOICE_ALWAYS in 70..79 && LearnBackup.VOICE_ALWAYS != BackupMerge.ORIGIN && LearnBackup.VOICE_ALWAYS != LearnBackup.END)
    }

    @Test
    fun itsHeadReadsAloneForTheList() {
        val bytes = LearnBackup.bytes(head, learned(), emptyList(), emptyList())
        assertEquals(head, LearnBackup.head(ByteArrayInputStream(bytes)))
        assertNull(LearnBackup.head(ByteArrayInputStream(logBytes(learned()))))
    }

    // a zip of an earlier build has the log itself
    @Test
    fun aBareLogReadsAsABackupOfNoHead() {
        val state = learned()
        val read = LearnBackup.read(logBytes(state))
        assertNull(read.head)
        assertEquals(state.dump(), read.state.dump())
    }

    // a copy broken off part-way, at any byte, reads as nothing rather than a part
    @Test
    fun aBackupCutShortDoesNotRead() {
        val bytes = LearnBackup.bytes(head, learned(), listOf(ListedWord("幽默", "you'mo")), emptyList())
        for (size in RecordFormat.HEADER_SIZE until bytes.size) {
            assertThrows(IOException::class.java) { LearnBackup.read(bytes.copyOf(size)) }
        }
        assertThrows(IOException::class.java) { LearnBackup.read(bytes.copyOf(bytes.size * 100 / 179)) }
    }

    @Test(expected = IOException::class)
    fun aFileOfAnotherKindDoesNotRead() {
        LearnBackup.read("# youmo-words 1\n你好 ni'hao\n".toByteArray())
    }

    // a later build's rows: kept, written again by whatever backs this one up
    @Test
    fun rowsOfALaterBuildAreKept() {
        val state = learned()
        state.apply(LearnRecord.Unknown(60, byteArrayOf(1, 2, 3)))
        val read = LearnBackup.read(LearnBackup.bytes(head, state, emptyList(), emptyList()))
        assertEquals(listOf(LearnRecord.Unknown(60, byteArrayOf(1, 2, 3))), read.state.kept)
    }

    // a whole phrase used once stays on the phone, out of a backup; used twice it goes in
    @Test
    fun aPhraseUsedOnceIsNotBackedUp() {
        val state = learned()
        state.apply(LearnRecord.PhraseRow("你好呀亲爱的", 1, 3))
        state.apply(LearnRecord.PhraseRow("我到楼下了", 2, 3))
        val read = LearnBackup.read(LearnBackup.bytes(head, state, emptyList(), emptyList()))
        assertEquals(setOf("我到楼下了"), read.state.phrases.keys)
        assertEquals(2, read.state.phrases.getValue("我到楼下了").count)
        // the phone's own record keeps it, or none would reach the 3 uses that offer it
        assertTrue(LearnRecord.PhraseRow("你好呀亲爱的", 1, 3) in state.snapshot(0))
    }

    @Test
    fun theOffsetsARestoreStoredReadBack() {
        val state = BackupMerge.merge(learned(), learned(), 7L, sameInstall = false, minute = 0)
        assertEquals(setOf(7L), BackupMerge.origins(state).keys)
        val read = LearnBackup.read(LearnBackup.bytes(head, state, emptyList(), emptyList()))
        assertEquals(BackupMerge.origins(state), BackupMerge.origins(read.state))
    }

    // a later build's type of the file's own range is not the log's, and not kept
    @Test
    fun aLaterBuildsBackupTypeIsNotKept() {
        val state = learned()
        state.apply(LearnRecord.Unknown(BackupMerge.ORIGIN, byteArrayOf(0, 0, 0, 0, 0, 0, 0, 7, 0, 0, 0, 0)))
        state.apply(LearnRecord.Unknown(75, byteArrayOf(1)))
        val read = LearnBackup.read(LearnBackup.bytes(head, state, emptyList(), emptyList()))
        assertEquals(listOf(BackupMerge.ORIGIN), read.state.kept.map { (it as LearnRecord.Unknown).type })
    }

    // kept rows of the file's range never land in it: END must be the only 74, and last
    @Test
    fun aKeptBackupRowIsNotWritten() {
        val state = learned()
        val added = listOf(ListedWord("幽默", "you'mo"))
        val before = LearnBackup.read(LearnBackup.bytes(head, state, added, emptyList()))
        for (type in listOf<Byte>(70, 71, 72, 74)) state.apply(LearnRecord.Unknown(type, byteArrayOf(1, 2, 3, 4, 5, 6, 7, 8)))
        val bytes = LearnBackup.bytes(head, state, added, emptyList())
        val read = LearnBackup.read(bytes)
        assertEquals(head, read.head)
        assertEquals(before.added, read.added)
        assertEquals(before.blocked, read.blocked)
        assertEquals(before.state.dump(), read.state.dump())
        val types = ArrayList<Byte>().also { t -> LearnBackup.FORMAT.spans(bytes) { start, _ -> t += bytes[start + 4] } }
        assertEquals(1, types.count { it == LearnBackup.END })
        assertEquals(1, types.count { it == LearnBackup.HEAD })
        assertEquals(LearnBackup.END, types.last())
    }

    @Test
    fun aBackupEndsWithItsLength() {
        val bytes = LearnBackup.bytes(head, learned(), emptyList(), emptyList())
        val end = bytes.copyOfRange(bytes.size - LearnBackup.END_SIZE, bytes.size)
        assertEquals(listOf<Byte>(0, 0, 0, 5, LearnBackup.END), end.take(5))
        assertEquals(bytes.size, java.nio.ByteBuffer.wrap(end, 5, 4).int)
    }

    @Test(expected = IOException::class)
    fun aBackupOfNoHeadDoesNotRead() {
        val out = ByteArrayOutputStream()
        out.write(LearnBackup.FORMAT.header())
        LearnLog.writeSnapshot(learned(), 0, out::write)
        out.write(LearnBackup.FORMAT.record(LearnBackup.END) { writeInt(out.size() + LearnBackup.END_SIZE) })
        LearnBackup.read(out.toByteArray())
    }

    // the layout of early drafts before END: head, snapshot, lists, no end
    @Test(expected = IOException::class)
    fun aBackupMadeBeforeTheEndDoesNotRead() {
        val bytes = LearnBackup.bytes(head, learned(), listOf(ListedWord("幽默", "you'mo")), emptyList())
        LearnBackup.read(bytes.copyOf(bytes.size - LearnBackup.END_SIZE))
    }

    @Test(expected = IOException::class)
    fun aRecordAfterTheEndDoesNotRead() {
        val bytes = LearnBackup.bytes(head, learned(), emptyList(), emptyList())
        LearnBackup.read(bytes + LearnBackup.FORMAT.record(LearnBackup.ADDED) { writeUTF("幽默"); writeUTF("you'mo") })
    }

    @Test
    fun anEndOfAnotherLengthDoesNotRead() {
        val bytes = LearnBackup.bytes(head, learned(), emptyList(), emptyList())
        val body = bytes.copyOf(bytes.size - LearnBackup.END_SIZE)
        for (length in listOf(bytes.size - 1, bytes.size + 1, 0, -1)) {
            assertThrows(IOException::class.java) { LearnBackup.read(body + LearnBackup.FORMAT.record(LearnBackup.END) { writeInt(length) }) }
        }
        // an END whose length does not parse is skipped by the reader, and is no end
        assertThrows(IOException::class.java) { LearnBackup.read(body + LearnBackup.FORMAT.record(LearnBackup.END) { writeByte(1) }) }
    }

    // a file of no head is the install its bytes tell: the same file one, another file another
    @Test
    fun aBareLogIsAnInstallOfItsOwn() {
        val a = LearnBackup.read(logBytes(learned())).origin
        assertEquals(a, LearnBackup.read(logBytes(learned())).origin)
        assertTrue(a > 0)
        assertNotEquals(a, LearnBackup.read(logBytes(LearnState())).origin)
    }

    @Test
    fun aLogWrittenOpensAsTheState() {
        val state = learned()
        val file = root.file(LearnLog.FILE)
        file.create().use { LearnBackup.writeLog(it, state) }
        assertEquals(state.dump(), LearnBackup.replay(file.read()).first.dump())
        val log = LearnLog(file, FakeClock()).apply { open() }
        assertEquals(state.dump(), log.state.dump())
        log.close()
    }

    private fun logBytes(state: LearnState): ByteArray {
        val out = ByteArrayOutputStream()
        out.write(LearnRecords.FORMAT.header())
        LearnLog.writeSnapshot(state, state.cut, out::write)
        return out.toByteArray()
    }

    @Test
    fun aWordNoReaderTakesIsLeftOutNotTheBackup() {
        val word = ListedWord("幽默", "you'mo")
        // past writeUTF's limit, and each under it but the two past a record's
        val long = listOf(ListedWord("你".repeat(22_000), "ni"), ListedWord("你".repeat(15_000), "ni'".repeat(15_000)))
        val read = LearnBackup.read(LearnBackup.bytes(head, learned(), long + word, long + word, voiceAlways = long.map { it.text } + "幽默"))
        assertEquals(listOf(word), read.added)
        assertEquals(listOf(word), read.blocked)
        assertEquals(listOf(long[1].text, "幽默"), read.voiceAlways)
    }

    @Test
    fun addressesPastWriteUtfsLimitAreLeftOutNotTheBackup() {
        val long = AddressData("1\t" + "a".repeat(70_000), "1\ta@qq.com")
        val read = LearnBackup.read(LearnBackup.bytes(head, learned(), listOf(ListedWord("幽默", "you'mo")), emptyList(), long))
        assertNull(read.addresses)
        assertEquals(listOf(ListedWord("幽默", "you'mo")), read.added)
    }
}
