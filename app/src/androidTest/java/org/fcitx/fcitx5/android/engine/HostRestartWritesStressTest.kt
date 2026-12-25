/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine

import android.util.Log
import androidx.test.platform.app.InstrumentationRegistry
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.fcitx.fcitx5.android.core.HostApi
import org.fcitx.fcitx5.android.core.RustEngineSetup
import org.fcitx.fcitx5.android.daemon.HostDaemon
import org.fcitx.fcitx5.android.debug.RustEngineProbe
import org.fcitx.fcitx5.android.engine.learn.control.BackupOp
import org.fcitx.fcitx5.android.engine.learn.control.BackupResult
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.fcitx.fcitx5.android.unbindThisInputMethod
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.util.zip.CRC32

/**
 * G8: the host restarted [SWITCHES] times, as the developer page's 重启 Fcitx 实例 does, each a Rust engine closed and
 * another made, with the user's data written in between (words added and blocked, a pick learned, a pin, a candidate
 * sent back, English words, word lists imported, the automatic backup saved again, backups copied and restored) and
 * the writes slowed ([RustEngineProbe.slowWrites]), so a restart lands while a backup or compaction is still being
 * written. After each: what the new engine reads of the user's data is what the old one read (a CRC of it); every word
 * added is there; no compaction left half done. At the end what the engine reads of the user's data is put back as it
 * was before the test, held to the same text, so a suite's later tests type on it, and the backups directory's automatic
 * backups and 退回恢复前 file as they were (the test deletes the automatic ones and restores). Needs the text pack
 * (uat.py packs); this app's keyboard, if chosen, is changed for another (unbindThisInputMethod).
 *
 *     adb shell am instrument -w -e class org.fcitx.fcitx5.android.engine.HostRestartWritesStressTest \
 *         [-e switches 200] [-e slowMs 1500] <package>.test/androidx.test.runner.AndroidJUnitRunner
 */
class HostRestartWritesStressTest {

    private val args = InstrumentationRegistry.getArguments()
    private val switches = args.getString("switches")?.toInt() ?: SWITCHES
    private val slowMs = args.getString("slowMs")?.toLong() ?: SLOW_MS
    private val files = InstrumentationRegistry.getInstrumentation().targetContext.filesDir

    private val added = LinkedHashSet<String>()
    private var found: Found? = null

    /** The user's data before the test: a backup of the learning (also in [copy]), and what is not in one, the lists and English words. */
    private class Found(val bytes: ByteArray, val copy: File, val state: String, val batches: Set<Int>, val english: Set<String>, val backups: File)

    private val backupsDir = File(files, "engine/backups")

    // the automatic backups and 退回恢复前's file, which the test deletes and overwrites; the others are the test's own copies
    private fun ownedByTheUser(f: File) = f.name.startsWith(AUTO) || f.name == BEFORE_RESTORE

    private fun <T> host(block: suspend HostApi.() -> T): T =
        runBlocking { withTimeout(HOST_WAIT_MS) { HostDaemon.connect(TAG).runOnReady(block) } }

    @After
    fun release() {
        RustEngineProbe.slowWrites(0)
        try {
            found?.let {
                assertEquals("the user's data put back (as it was: ${it.copy})", it.state, host { putBack(it) })
                putBackBackups(it.backups)
            }
        } finally {
            HostDaemon.disconnect(TAG)
        }
    }

    @Test
    fun restartsWithWritesPendingKeepEveryonesData() {
        unbindThisInputMethod()
        host {
            start()
            val bytes = (learning(BackupOp.Copy) as BackupResult).bytes!!
            val copy = File(InstrumentationRegistry.getInstrumentation().targetContext.cacheDir, "g8-before.backup").apply { writeBytes(bytes) }
            val backups = File(copy.parentFile, "g8-backups").apply { deleteRecursively(); mkdirs() }
            backupsDir.listFiles()?.filter(::ownedByTheUser)?.forEach { it.copyTo(File(backups, it.name)) }
            found = Found(bytes, copy, state(), importBatches().map { it.id }.toSet(), englishWords().map { it.text }.toSet(), backups)
        }
        RustEngineProbe.slowWrites(slowMs)
        var compactionsAtSwitch = 0
        repeat(switches) { round ->
            host { write(round) }
            val before = host { state() }
            // a backup or compaction still being written (slowed) by the engine in use, which the switch lands on
            val pending = (RustEngineSetup.current?.busy ?: 0L) > 0
            if (pending) compactionsAtSwitch++
            val engineBefore = RustEngineSetup.current
            restart()
            val after = host { start(); state() }
            assertTrue("round $round: another engine made", RustEngineSetup.current !== engineBefore)
            assertEquals("round $round: the user's data as the engine before read it\n$before\n---\n$after", crc(before), crc(after))
            val words = host { userWords().map { it.text }.toSet() }
            assertTrue("round $round: every word added is there: ${added - words}", words.containsAll(added))
            assertEquals("round $round: no compaction left half done", emptyList<String>(), leftovers())
            Log.i(TAG, "g8\t$round\tcrc ${crc(after)}\tpending $pending\tlog ${File(files, "engine/$LEARN_LOG").length()}\twords ${words.size}")
        }
        Log.i(TAG, "g8\tdone\t$switches switches\t$compactionsAtSwitch with writes pending at the switch")
        assertTrue("some switch landed on a backup or compaction being written: $compactionsAtSwitch", compactionsAtSwitch > 0)
    }

    // the restart returns false while the host is still starting: asked again till it restarts. False too when it did
    // restart and the new host is still starting: told by the count of restarts, as RustEngineSetup.remake tells it
    private fun restart() {
        repeat(RESTART_TRIES) {
            val before = HostDaemon.restarts.value
            if (HostDaemon.restartFcitx() || HostDaemon.restarts.value != before) return
            Thread.sleep(RESTART_PAUSE_MS)
        }
        error("the host did not restart in $RESTART_TRIES tries")
    }

    private suspend fun HostApi.start() {
        activate(UID, PKG)
        focus(true)
        activateIme(InputMethodCatalog.PINYIN)
    }

    private suspend fun HostApi.type(keys: String): List<String> {
        reset(drop = true)
        keys.forEach { sendKey(it) }
        return getCandidates(0, PROBE_PAGE).map { it.text }
    }

    // a round's writes: some every round, the big ones (imports past a compaction, a backup restored) every few
    private suspend fun HostApi.write(round: Int) {
        // the automatic backups deleted: the pick below saves one again, slowed, so the switch may land on it
        if (round % BACKUP_EVERY == 0) {
            (learning(BackupOp.Kept) as? BackupResult)?.backups?.filter { it.own && it.name.startsWith(AUTO) }
                ?.forEach { learning(BackupOp.Delete(it.name)) }
        }
        val word = WORD_CHARS[round % WORD_CHARS.size].let { (a, pa) -> WORD_CHARS[(round / WORD_CHARS.size + 3) % WORD_CHARS.size].let { (b, pb) -> "$a$b" to "$pa'$pb" } }
        if (addUserWord(word.first, word.second)) added += word.first
        val probe = PROBES[round % PROBES.size]
        type(probe).getOrNull(1)?.let { select(1, it) }
        type(probe).let { shown ->
            if (round % 2 == 0) shown.getOrNull(2)?.let { learning(LearningOp.Pin(2, it)) }
            else shown.getOrNull(0)?.let { learning(LearningOp.Demote(0, it)) }
        }
        reset(drop = true)
        if (round % BLOCK_EVERY == 0) blockUserWord("拟好", "ni'hao")
        addEnglishWord("youmo${'a' + round % LETTERS}")
        if (round % IMPORT_EVERY == IMPORT_EVERY - 1) {
            // the last list dropped as a new one comes: the record grows past a compaction every few lists, which folds the dropped away
            importBatches().lastOrNull { it.id !in found!!.batches }?.let { dropImport(it.id) }
            importUserWords(listLines(round), "g8-$round.txt")
        }
        if (round % RESTORE_EVERY == RESTORE_EVERY - 1) {
            val copy = learning(BackupOp.Copy) as? BackupResult
            copy?.bytes?.let { learning(BackupOp.Restore(it)) }
        }
    }

    // the lists and English words are not in a backup: the test's own dropped and forgotten apart, then the backup into an empty learning
    private suspend fun HostApi.putBack(f: Found): String {
        start()
        importBatches().filter { it.id !in f.batches }.forEach { dropImport(it.id) }
        learning(LearningOp.ForgetEnglish(englishWords().map { it.text }.filter { it !in f.english }))
        learning(LearningOp.ClearLearned(all = true))
        val restored = learning(BackupOp.Restore(f.bytes)) as BackupResult
        check(restored.ok) { "the learning not restored (${restored.error}): it is in ${f.copy}" }
        return state()
    }

    // what the engine reads of the user's data, in an order of its own
    private suspend fun HostApi.state(): String = buildString {
        userWords().sortedWith(compareBy<UserWord>({ it.kind }, { it.text }, { it.pinyin }))
            .forEach { appendLine("${it.kind}\t${it.text}\t${it.pinyin}\t${it.count}\t${it.neverCorrected}\t${it.lastUsed}") }
        importBatches().forEach { appendLine("batch\t${it.id}\t${it.file}\t${it.count}\t${it.left}") }
        englishWords().sortedBy { it.text }.forEach { appendLine("english\t${it.text}\t${it.count}\t${it.kind}") }
        LearningOp.Listed.entries.forEach { what ->
            (learning(LearningOp.ListItems(what)) as? LearningResult.Listed)?.items?.forEach { appendLine("$what\t$it") }
        }
        PROBES.forEach { appendLine("probe\t$it\t${type(it).joinToString(" ")}") }
        reset(drop = true)
    }

    private fun crc(state: String) = CRC32().apply { update(state.toByteArray()) }.value

    // the engine lists the directory each time it is asked: files put back are its backups again
    private fun putBackBackups(saved: File) {
        backupsDir.listFiles()?.filter(::ownedByTheUser)?.forEach { it.delete() }
        saved.listFiles()?.forEach { it.copyTo(File(backupsDir, it.name)) }
        assertEquals("the automatic backups put back (as they were: $saved)", saved.list()!!.sorted(), backupsDir.list()!!.filter { File(backupsDir, it).let(::ownedByTheUser) }.sorted())
    }

    private fun leftovers() = File(files, "engine").walkTopDown().filter { it.name.endsWith(COMPACTING) }.map { it.path }.toList()

    // distinct words a list, past the size a compaction starts at once a few are in
    private fun listLines(round: Int): Sequence<String> = sequence {
        for (i in 0 until LIST_WORDS) {
            val a = WORD_CHARS[(i + round) % WORD_CHARS.size]
            val b = WORD_CHARS[(i / WORD_CHARS.size + round) % WORD_CHARS.size]
            val c = WORD_CHARS[(i / (WORD_CHARS.size * WORD_CHARS.size)) % WORD_CHARS.size]
            // new words each list: the same ones again are known and write nothing
            val d = WORD_CHARS[(round / IMPORT_EVERY) % WORD_CHARS.size]
            val e = WORD_CHARS[(round / IMPORT_EVERY / WORD_CHARS.size) % WORD_CHARS.size]
            yield("${d.first}${e.first}${a.first}${b.first}${c.first} ${d.second}'${e.second}'${a.second}'${b.second}'${c.second}")
        }
    }

    private companion object {
        const val TAG = "HostRestartWritesStress"
        const val SWITCHES = 200
        const val SLOW_MS = 1500L
        const val HOST_WAIT_MS = 60_000L
        const val RESTART_TRIES = 50
        const val RESTART_PAUSE_MS = 200L
        const val UID = 0
        const val PKG = "org.fcitx.fcitx5.android.test"
        const val PROBE_PAGE = 8
        const val BLOCK_EVERY = 7
        const val LETTERS = 26
        const val IMPORT_EVERY = 5
        const val RESTORE_EVERY = 25
        const val BACKUP_EVERY = 3
        const val AUTO = "auto-"
        const val BEFORE_RESTORE = "before-restore.fxlb"
        const val LIST_WORDS = 8000
        const val COMPACTING = ".compacting"
        const val LEARN_LOG = "learn.log"
        val PROBES = listOf("nihao", "shijie", "women", "jintian", "zhongguo")
        val WORD_CHARS = listOf(
            "春" to "chun", "夏" to "xia", "秋" to "qiu", "冬" to "dong", "山" to "shan", "水" to "shui", "风" to "feng",
            "云" to "yun", "花" to "hua", "月" to "yue", "星" to "xing", "河" to "he", "林" to "lin", "石" to "shi",
            "海" to "hai", "雪" to "xue", "雨" to "yu", "光" to "guang", "桥" to "qiao", "灯" to "deng",
        )
    }
}
