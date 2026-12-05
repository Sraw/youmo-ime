/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import com.sun.jna.Library
import com.sun.jna.Native
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.data.CharLevels
import org.fcitx.fcitx5.android.engine.data.DataFormatException
import org.fcitx.fcitx5.android.engine.glide.Glide
import org.fcitx.fcitx5.android.engine.glide.GlideLayout
import org.fcitx.fcitx5.android.engine.glide.GlideReading
import org.fcitx.fcitx5.android.engine.handwriting.InkReading
import org.fcitx.fcitx5.android.engine.learn.Code
import org.fcitx.fcitx5.android.engine.learn.HabitRanker
import org.fcitx.fcitx5.android.engine.learn.backup.BackupHead
import org.fcitx.fcitx5.android.engine.learn.backup.BackupInfo
import org.fcitx.fcitx5.android.engine.learn.control.BackupOp
import org.fcitx.fcitx5.android.engine.learn.control.BackupResult
import org.fcitx.fcitx5.android.engine.learn.control.BlockScope
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.learn.control.ListedItem
import org.fcitx.fcitx5.android.engine.learn.control.MenuItem
import org.fcitx.fcitx5.android.engine.learn.control.Why
import org.fcitx.fcitx5.android.engine.learn.control.WordKind
import org.fcitx.fcitx5.android.engine.phrase.CommonWords
import org.fcitx.fcitx5.android.engine.phrase.CustomPhrases
import org.fcitx.fcitx5.android.engine.pinyin.Fuzzy
import org.fcitx.fcitx5.android.engine.pinyin.Near
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.Touch
import org.fcitx.fcitx5.android.engine.pinyin.ZhuyinKeys
import org.fcitx.fcitx5.android.engine.platform.Blobs
import org.fcitx.fcitx5.android.engine.platform.Clock
import org.fcitx.fcitx5.android.engine.reading.CandidateCard
import org.fcitx.fcitx5.android.engine.reading.CardReading
import org.fcitx.fcitx5.android.engine.reading.CharCard
import org.fcitx.fcitx5.android.engine.reading.ReadingStyle
import org.fcitx.fcitx5.android.engine.reading.WordCard
import org.fcitx.fcitx5.android.engine.runtime.EngineEvent
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.Engines
import org.fcitx.fcitx5.android.engine.runtime.ImportLayer
import org.fcitx.fcitx5.android.engine.runtime.ModelLevel
import org.fcitx.fcitx5.android.engine.runtime.TableSettings
import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Offer
import org.fcitx.fcitx5.android.engine.session.OfferedWord
import org.fcitx.fcitx5.android.engine.session.WordOffer
import org.fcitx.fcitx5.android.engine.store.RecordStore
import org.fcitx.fcitx5.android.engine.store.Unsaved
import org.fcitx.fcitx5.android.engine.stroke.StrokeShape
import org.fcitx.fcitx5.android.engine.table.KeyLabels
import org.fcitx.fcitx5.android.engine.table.TableRoots
import org.fcitx.fcitx5.android.engine.user.RareGrid
import org.fcitx.fcitx5.android.input.voice.VoiceEdits
import org.fcitx.fcitx5.android.input.voice.VoiceHomophones
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.io.FileNotFoundException
import java.io.IOException
import java.lang.reflect.Proxy
import java.nio.ByteBuffer
import java.nio.file.Files
import java.util.concurrent.Executor

/** [RustEngines]: each conversion both ways, what the binding throws as Kotlin's engine throws it, and the doors over the real binding. */
class RustEnginesTest {

    // ---- conversions

    @Test
    fun aSnapshotComesOverWhole() {
        val rs = RsSnapshot(
            commit = "你", preedit = "ni hao", candidates = listOf("你好", "拟好"), page = 1, hasPreviousPage = true,
            hasNextPage = true, handled = true, predicting = true, hints = listOf("h"), total = 9, first = 7, actionable = true,
            labels = "12", syllables = listOf("ni"), syllablesId = 3, syllablesSaid = listOf("hao"), deleteBefore = 2, cursor = 4,
            lookingUp = true, readings = listOf(listOf("ni3")), picked = true, wordOffer = RsWordOffer(5, listOf(RsOfferedWord("词", "ci"))),
            spacePicks = 1, spaceMarks = true, spacePicksIn = 300, remembered = RsOfferedWord("记", "ji"), preeditMarks = listOf(Range(1, 2)),
        )
        val s = snapshotOf(rs)
        assertEquals("你", s.commit)
        assertEquals(listOf("你好", "拟好"), s.candidates)
        assertEquals(listOf(listOf("ni3")), s.readings)
        assertEquals(WordOffer(5, listOf(OfferedWord("词", "ci"))), s.wordOffer)
        assertEquals(OfferedWord("记", "ji"), s.remembered)
        assertEquals(listOf(1..2), s.preeditMarks)
        assertEquals(listOf(1, 9, 7, 3, 2, 4, 1), listOf(s.page, s.total, s.first, s.syllablesId, s.deleteBefore, s.cursor, s.spacePicks))
        assertEquals(300L, s.spacePicksIn)
        assertTrue(s.hasPreviousPage && s.hasNextPage && s.handled && s.predicting && s.actionable && s.lookingUp && s.picked && s.spaceMarks)
        assertEquals(listOf("h"), s.hints)
        assertEquals("12", s.labels)
        assertEquals(listOf("ni") to listOf("hao"), s.syllables to s.syllablesSaid)
    }

    @Test
    fun everyActionCrossesAsItsVariant() {
        val touch = Touch(0.1f, 0.2f, 30f, 40f, listOf(Near('w', 1f, 0f, 1f, 1f, true)))
        val rsTouch = RsTouch(0.1f, 0.2f, 30f, 40f, listOf(RsNear('w'.code.toUShort(), 1f, 0f, 1f, 1f, true)))
        val layout = GlideLayout(listOf('a' to (0.5f to 1.5f), ';' to (9.5f to 1.5f)))
        val glide = Glide(floatArrayOf(1f, 2f, 3f, 4f), layout, shift = true)
        val path = RsGlidePath(listOf(1f, 2f, 3f, 4f), listOf(RsGlideKey('a'.code.toUShort(), 0.5f, 1.5f), RsGlideKey(';'.code.toUShort(), 9.5f, 1.5f)), true, false)
        val cases = listOf<Pair<Action, RsAction>>(
            Action.Key('q', glided = true, at = 0.25f, touch = touch, capsLock = true) to RsAction.Key('q'.code.toUShort(), true, 0.25f, rsTouch, true),
            Action.Backspace to RsAction.Backspace,
            Action.Select(1) to RsAction.Select(1),
            Action.Pick(2) to RsAction.Pick(2),
            Action.Forget(3) to RsAction.Forget(3),
            Action.Pin(4) to RsAction.Pin(4),
            Action.Unpin(5) to RsAction.Unpin(5),
            Action.Demote(6, on = false) to RsAction.Demote(6, false),
            Action.Shown("好") to RsAction.Shown("好"),
            Action.Block(7) to RsAction.Block(7),
            Action.NextPage to RsAction.NextPage,
            Action.PreviousPage to RsAction.PreviousPage,
            Action.Syllable(8, 9) to RsAction.Syllable(8, 9),
            Action.Letter('x', again = true, glided = false) to RsAction.Letter('x'.code.toUShort(), true, false),
            Action.NineKey('2', upper = true, touch = touch) to RsAction.NineKey('2'.code.toUShort(), true, rsTouch),
            Action.CommitRaw to RsAction.CommitRaw,
            Action.Ink(3, InkReading(listOf("一"), doubleArrayOf(0.5))) to RsAction.Ink(3, RsInkReading(listOf("一"), listOf(0.5))),
            Action.Glide(glide, listOf(GlideReading("ni", "你", 1.5f, "ni"))) to RsAction.Glide(path, listOf(RsGlideReading("ni", "你", 1.5f, "ni"))),
            Action.Stroke('h') to RsAction.Stroke('h'.code.toUShort()),
            Action.Cursor(2) to RsAction.Cursor(2),
            Action.Step.END to RsAction.Step(Int.MAX_VALUE),
            Action.LookUp to RsAction.LookUp,
            Action.Reset to RsAction.Reset,
            Action.Remember(1, 2, "前") to RsAction.Remember(1, 2, "前"),
            Action.Unremember("词", "ci") to RsAction.Unremember("词", "ci"),
            Action.OfferShown(4) to RsAction.OfferShown(4),
            Action.DropPredictions to RsAction.DropPredictions,
            Action.Context("前", cleared = true, host = true, started = true, after = "后", selected = true, offers = false, said = true) to
                RsAction.Context(RsContext("前", true, true, true, "后", true, false, true)),
        )
        for ((kotlin, rust) in cases) assertEquals("$kotlin", rust, rsAction(kotlin))
        // what the Kotlin side reads back: the glide sent, by identity, and the readings
        assertSame(glide, glideOf(RsAction.Glide(path, null), glide)!!.glide)
        val read = glideOf(RsAction.Glide(null, listOf(RsGlideReading("hao", "好", 2f, "hao"))), glide)!!
        assertNull(read.glide)
        assertEquals("好", read.readings!!.single().word)
        assertNull(glideOf(null, glide))
        assertEquals(touch, touchOf(rsTouch))
        assertArrayEquals(doubleArrayOf(0.5), inkReadingOf(RsInkReading(listOf("一"), listOf(0.5))).scores, 0.0)
    }

    @Test
    fun theNineKeysByNameOrByGroupsWithTheirRows() {
        assertEquals(RsNineKeys.Named("standard"), rsNineKeys(NineKeyLetters.STANDARD))
        assertEquals(RsNineKeys.Named("g14"), rsNineKeys(NineKeyLetters.G14))
        assertEquals(RsNineKeys.Named("g18"), rsNineKeys(NineKeyLetters.G18))
        assertEquals(RsNineKeys.Named("ninesp"), rsNineKeys(NineKeyLetters.NINE_SP))
        assertEquals(RsNineKeys.Named("zhuyin"), rsNineKeys(ZhuyinKeys.NINE))
        assertEquals(RsNineKeys.Named("dachen"), rsNineKeys(ZhuyinKeys.DACHEN))
        val regrouped = NineKeyLetters.of(listOf("ab", "cdef"))
        assertEquals(RsNineKeys.Nine(listOf("ab", "cdef", "ghi", "jkl", "mno", "pqrs", "tuv", "wxyz")), rsNineKeys(regrouped))
        val own = listOf("qwe", "rt yu", "iop", "asd", "fgh", "jkl", "zxc", "vbnm")
        assertEquals(RsNineKeys.Custom(own), rsNineKeys(NineKeyLetters.custom(own)))
        // the 14 keys' groups drawn in rows of a layout's own: G14 by its codes, the rows kept
        val g14Rows = listOf("q w", "er", "ty", "ui", "op", "as", "df", "gh", "jk", "l", "zx", "cv", "bn", "m")
        val rowed = NineKeyLetters.custom(g14Rows)
        assertEquals(NineKeyLetters.G14, rowed)
        assertEquals(RsNineKeys.Custom(g14Rows), rsNineKeys(rowed))
    }

    @Test
    fun settingsByKotlinNamesAndATablesLabelsByKey() {
        val s = EngineSettings(
            shuangpin = EngineSettings.XIAOHE, fuzzy = setOf(Fuzzy.Z_ZH), modelLevel = ModelLevel.MEDIUM, pageSize = 5,
            tables = mapOf("wubi" to TableSettings(autoSelect = true, keyLabels = KeyLabels.ROOTS)), ownKeys = listOf("ab"),
            candidateReading = ReadingStyle.ZHUYIN, strokeSingles = 3, wubi98 = true,
        )
        val rs = rsSettings(s)
        assertEquals(listOf("Z_ZH"), rs.fuzzy)
        assertEquals("MEDIUM", rs.modelLevel)
        assertEquals("ZHUYIN", rs.candidateReading)
        assertEquals(RsTableSettings(true, null, null, "Roots", null), rs.tables["wubi"])
        assertEquals(listOf(EngineSettings.XIAOHE, 5, 3, true, listOf("ab")), listOf(rs.shuangpin, rs.pageSize, rs.strokeSingles, rs.wubi98, rs.ownKeys))
    }

    @Test
    fun offersAreBits() {
        assertEquals(emptySet<Offer>(), offersOf(0u))
        assertEquals(setOf(Offer.FORGET, Offer.BLOCK, Offer.UNDEMOTE), offersOf((1 or 8 or 128).toUInt()))
        assertEquals(Offer.entries.toSet(), offersOf(Offer.entries.sumOf { it.bit }.toUInt()))
    }

    @Test
    fun everyLearningOpCrosses() {
        val word = UserWord("你好", "ni'hao", UserWord.Kind.ADDED, 2f, true, 3, 4, 5, true, "wubi")
        val rsWord = RsUserWord("你好", "ni'hao", RsUserWordKind.ADDED, 2f, true, 3, 4, 5, true, "wubi")
        val item = ListedItem(Code("wb", "wq"), "前", "你", "ni", blocked = true, demoted = true)
        val rsItem = RsListedItem(RsCode("wb", "wq"), "前", "你", "ni", true, true)
        val bytes = byteArrayOf(1, 2)
        val cases = listOf<Pair<LearningOp, RsLearningOp>>(
            LearningOp.Menu(1, "a") to RsLearningOp.OnCandidate(RsOnCandidate(RsCandidateAct.MENU, 1, "a")),
            LearningOp.Delete(1, "a") to RsLearningOp.OnCandidate(RsOnCandidate(RsCandidateAct.DELETE, 1, "a")),
            LearningOp.Block(1, "a") to RsLearningOp.OnCandidate(RsOnCandidate(RsCandidateAct.BLOCK, 1, "a")),
            LearningOp.Pin(1, "a") to RsLearningOp.OnCandidate(RsOnCandidate(RsCandidateAct.PIN, 1, "a")),
            LearningOp.Unpin(1, "a") to RsLearningOp.OnCandidate(RsOnCandidate(RsCandidateAct.UNPIN, 1, "a")),
            LearningOp.Demote(1, "a") to RsLearningOp.OnCandidate(RsOnCandidate(RsCandidateAct.DEMOTE, 1, "a")),
            LearningOp.Demote(1, "a", on = false) to RsLearningOp.OnCandidate(RsOnCandidate(RsCandidateAct.UNDEMOTE, 1, "a")),
            LearningOp.NoPredict(1, "a") to RsLearningOp.OnCandidate(RsOnCandidate(RsCandidateAct.NO_PREDICT, 1, "a")),
            LearningOp.Report(1, "a") to RsLearningOp.OnCandidate(RsOnCandidate(RsCandidateAct.REPORT, 1, "a")),
            LearningOp.OnPage(LearningOp.Pin(2, "b")) to RsLearningOp.OnPage(RsOnCandidate(RsCandidateAct.PIN, 2, "b")),
            LearningOp.Undo(9) to RsLearningOp.Undo(9),
            LearningOp.UseHabits(false) to RsLearningOp.UseHabits(false),
            LearningOp.ClearRecent(LearningOp.Span.TEN_MINUTES) to RsLearningOp.ClearRecent(RsSpan.TEN_MINUTES),
            LearningOp.ClearRecent(LearningOp.Span.HOUR) to RsLearningOp.ClearRecent(RsSpan.HOUR),
            LearningOp.ClearRecent(LearningOp.Span.TODAY) to RsLearningOp.ClearRecent(RsSpan.TODAY),
            LearningOp.ClearLearned(true) to RsLearningOp.ClearLearned(true),
            LearningOp.Overview to RsLearningOp.Overview,
            LearningOp.Saving to RsLearningOp.Saving,
            LearningOp.ListItems(LearningOp.Listed.PINS) to RsLearningOp.ListItems(RsListed.PINS),
            LearningOp.ListItems(LearningOp.Listed.NO_PREDICT) to RsLearningOp.ListItems(RsListed.NO_PREDICT),
            LearningOp.ListItems(LearningOp.Listed.TABLE_BLOCKS) to RsLearningOp.ListItems(RsListed.TABLE_BLOCKS),
            LearningOp.ListItems(LearningOp.Listed.DEMOTED) to RsLearningOp.ListItems(RsListed.DEMOTED),
            LearningOp.RemoveWords(listOf(word)) to RsLearningOp.RemoveWords(listOf(rsWord)),
            LearningOp.RestoreCorrection(listOf("x")) to RsLearningOp.RestoreCorrection(listOf("x")),
            LearningOp.VoiceAlways("x", true) to RsLearningOp.VoiceAlways("x", true),
            LearningOp.RemoveItems(listOf(item)) to RsLearningOp.RemoveItems(listOf(rsItem)),
            LearningOp.ResetTableOrder("wubi") to RsLearningOp.ResetTableOrder("wubi"),
            BackupOp.Kept to RsLearningOp.Backup(RsBackupOp.Kept),
            BackupOp.Delete("n") to RsLearningOp.Backup(RsBackupOp.Delete("n")),
            BackupOp.RestoreKept("n") to RsLearningOp.Backup(RsBackupOp.RestoreKept("n")),
            BackupOp.Revert to RsLearningOp.Backup(RsBackupOp.Revert),
            BackupOp.Copy to RsLearningOp.Backup(RsBackupOp.Copy),
            BackupOp.SetAuto(true) to RsLearningOp.Backup(RsBackupOp.SetAuto(true)),
        )
        for ((kotlin, rust) in cases) assertEquals("$kotlin", rust, rsLearningOp(kotlin))
        // byte arrays compare by identity in the generated records
        assertSame(bytes, ((rsLearningOp(BackupOp.Peek(bytes)) as RsLearningOp.Backup).op as RsBackupOp.Peek).bytes)
        assertSame(bytes, ((rsLearningOp(BackupOp.Restore(bytes)) as RsLearningOp.Backup).op as RsBackupOp.Restore).bytes)
        assertEquals(word, userWordOf(rsWord))
        assertEquals(item, listedItemOf(rsItem))
    }

    @Test
    fun everyLearningResultComesBack() {
        val head = RsBackupHead(1, 2, 3, 4, "0.7.1")
        val why = RsWhy("PINNED", 3, RsCode("wb", "a"), "整", true, true, true)
        val cases = listOf<Pair<RsLearningResult, LearningResult>>(
            RsLearningResult.Unavailable to LearningResult.Unavailable,
            RsLearningResult.Done(7) to LearningResult.Done(7),
            RsLearningResult.Menu(RsMenu("词", "IMPORTED", listOf("PIN", "WHY"), why, "UNDER_CODE")) to
                LearningResult.Menu("词", WordKind.IMPORTED, listOf(MenuItem.PIN, MenuItem.WHY), Why(HabitRanker.Tier.PINNED, 3, Code("wb", "a"), "整", true, true, true), BlockScope.UNDER_CODE),
            RsLearningResult.Text("t") to LearningResult.Text("t"),
            RsLearningResult.Failed to LearningResult.Failed,
            RsLearningResult.Cleared(LearningResult.ALL) to LearningResult.Cleared(LearningResult.ALL),
            RsLearningResult.Overview(RsOverview(1, 2, 3, 4, 5, true, false, 6)) to LearningResult.Overview(1, 2, 3, 4, 5, true, false, 6),
            RsLearningResult.Saving(true, false) to LearningResult.Saving(true, false),
            RsLearningResult.Listed(listOf(RsListedItem(null, "", "你", "", false, false))) to LearningResult.Listed(listOf(ListedItem(null, "", "你"))),
            RsLearningResult.Backup(RsBackupResult(true, listOf(RsBackupInfo("b", head, true, 9)), true, head, true, byteArrayOf(5), "e")) to
                BackupResult(true, listOf(BackupInfo("b", BackupHead(1, 2, 3, 4, "0.7.1"), true, 9)), true, BackupHead(1, 2, 3, 4, "0.7.1"), true, byteArrayOf(5), "e"),
        )
        for ((rust, kotlin) in cases) assertEquals("$rust", kotlin, learningResultOf(rust))
    }

    @Test
    fun cardsComeBackWithTheirStrokesAndReadings() {
        val char = RsCharCard("行", listOf(RsCharRow("xíng", "ㄒㄧㄥˊ", listOf("行走"), true)), "彳", 6, listOf(RsPart("彳", null)), listOf("P", "HZZZG", "SG"))
        val kotlinChar = CharCard("行", listOf(CharCard.Row("xíng", "ㄒㄧㄥˊ", listOf("行走"), true)), "彳", 6, listOf(CharCard.Part("彳", null)), listOf(StrokeShape.P, StrokeShape.HZZZG, StrokeShape.SG))
        assertEquals(CandidateCard.Looked(kotlinChar), candidateCardOf(RsCandidateCard.Looked(char)))
        assertEquals(CandidateCard.Char("l", kotlinChar), candidateCardOf(RsCandidateCard.Char("l", char)))
        val word = RsWordCard("银行", listOf("yín", "háng"), listOf("ㄧㄣˊ", "ㄏㄤˊ"), listOf(RsWordRow("银", "yín", "ㄧㄣˊ", "钅", 11, RsCardReading(5, 2))))
        assertEquals(
            CandidateCard.Word("l", WordCard("银行", listOf("yín", "háng"), listOf("ㄧㄣˊ", "ㄏㄤˊ"), listOf(WordCard.Row("银", "yín", "ㄧㄣˊ", "钅", 11, CardReading(5, 2))))),
            candidateCardOf(RsCandidateCard.Word("l", word)),
        )
        assertEquals(CandidateCard.Line("t", "l"), candidateCardOf(RsCandidateCard.Line("t", "l")))
        assertEquals(RsCardReading(5, null), rsCardReading(CardReading(5, null)))
    }

    @Test
    fun aTableKeyboardTakesItsTablesRootsOnlyWhereItHasThem() {
        val rs = RsTableKeyboard("wubi", listOf(';'.code.toUShort()), true, "ROOTS", true, false)
        val k = tableKeyboardOf(rs, TableRoots.WUBI86)
        assertEquals(setOf(';'), k.keys)
        assertEquals(KeyLabels.ROOTS, k.labels)
        assertSame(TableRoots.WUBI86, k.roots)
        assertTrue(k.lookingUp && !k.lookUpKey)
        assertNull(tableKeyboardOf(rs.copy(hasRoots = false, labels = "NONE"), TableRoots.WUBI86).roots)
    }

    @Test
    fun theUsersWordsGridAndImportsComeBack() {
        assertEquals(Engines.Imported(1, 2, 3, 4, 5), importedOf(RsImported(1u, 2u, 3u, 4u, 5u)))
        assertEquals(ImportLayer.Batch(1, "f.txt", 20000, 9, 8), batchOf(RsImportBatch(1, "f.txt", 20000, 9, 8)))
        val grid: RareGrid = rareGridOf(RsRareGrid(listOf(0x4E00, 0x4E01), byteArrayOf(0, 1), listOf(0u, 1u, 3u), listOf(10, 11, 12), listOf(1, 2, 3), List(CharLevels.Level.GRID.size) { it }))
        assertEquals(2, grid.size)
        assertEquals(CharLevels.Level.entries[1], grid.level(1))
        assertEquals(2, grid.readings(1).size)
        val syllables = charSyllablesOf(listOf(RsCharSyllables(0x20000u, listOf(1, 2))))
        assertArrayEquals(intArrayOf(1, 2), syllables[0x20000])
    }

    @Test
    fun homophonesAndAsksCrossByValue() {
        val chars = voiceCharsOf(listOf(RsCharSyllables('你'.code.toUInt(), listOf(10)), RsCharSyllables(0x20000u, listOf(1))))
        assertEquals(setOf('你'), chars.keys)
        val rs = RsHomophones(listOf(RsVoiceWord("你们", listOf(listOf(10), listOf(20)), VoiceHomophones.ADDED_BONUS)), listOf("你们"), 1u)
        val h = homophonesOf(rs, chars)
        assertEquals(1, h.added)
        assertEquals(setOf("你们"), h.own)
        assertEquals(rs, rsHomophones(h))
        val ask = RsAsk("词", "ci", "次", "此", true, listOf(1, 3), true, false)
        assertEquals(ask, rsAsk(askOf(ask)))
        val reply = replyOf(RsReply(true, ask))
        assertTrue(reply.open)
        assertEquals(setOf(1, 3), reply.ask!!.cells)
    }

    // ---- the doors over a fake binding

    private class Fake(val answers: MutableMap<String, (Array<Any?>) -> Any?> = HashMap()) {
        val calls = ArrayList<String>()
        var closed = 0
        lateinit var listener: EngineListener

        val open: (EngineListener, RsStart) -> RustEngineInterface = { l, _ ->
            listener = l
            Proxy.newProxyInstance(javaClass.classLoader, arrayOf(RustEngineInterface::class.java, AutoCloseable::class.java)) { _, m, args ->
                val name = m.name.substringBefore('-')
                calls += name
                if (name == "close") closed++
                answers[name]?.invoke(args ?: emptyArray()) ?: DEFAULTS[name]
            } as RustEngineInterface
        }
    }

    private fun parts(onError: (IOException) -> Unit = {}, additions: () -> RustEngines.Added? = { null }, between: Executor? = null, panicked: (Int) -> Unit = {}) =
        RustEngines.Parts(open = { Opened.Missing(it) }, onError = onError, additions = additions, clock = CLOCK, between = between, panicked = panicked)

    @Test
    fun awaitWritesTellsATimeoutAndLetsTheHandleGoOnlyOnceDone() {
        var writing = true
        val asked = ArrayList<Long>()
        val fake = Fake(mutableMapOf("awaitWrites" to { a -> asked += a[0] as Long; !writing }))
        val engines = RustEngines(parts(), fake.open)
        engines.close()
        assertFalse(engines.awaitWrites(5))
        assertEquals("still writing: the handle kept", 0, fake.closed)
        writing = false
        assertTrue(engines.awaitWrites(-1))
        assertEquals(listOf(5L, 0L), asked)
        assertEquals(1, fake.closed)
        assertTrue(fake.calls.indexOf("closeEngine") < fake.calls.indexOf("awaitWrites"))
    }

    // the provider reads them after a switch back to Kotlin's: a handle let go would throw
    @Test
    fun theCountsAreReadAfterTheHandleIsLetGo() {
        val fake = Fake(mutableMapOf("awaitWrites" to { _ -> true }, "panics" to { _ -> 2 }, "busy" to { _ -> 1L }, "kernel" to { _ -> "SDOT" }))
        val engines = RustEngines(parts(), fake.open)
        assertEquals(1L, engines.busy)
        engines.close()
        assertTrue(engines.awaitWrites(5))
        fake.calls.clear()
        assertEquals(0L, engines.busy)
        assertEquals(2, engines.panics)
        assertEquals("SDOT", engines.kernel)
        assertTrue("waited for once: the handle is not asked again", engines.awaitWrites(5))
        assertEquals(emptyList<String>(), fake.calls)
        assertEquals(1, fake.closed)
    }

    // a factory throwing past the engine's open leaves no one to close it: its writes would go on beside the next engine's
    @Test
    fun anEngineThatFailsAfterItsOpenIsClosed() {
        // a proxy cannot throw the binding's checked EngineException: a panic as the door turns it ([thrown])
        val fake = Fake(mutableMapOf("setSettings" to { _ -> throw IllegalStateException("the Rust engine panicked") }, "awaitWrites" to { _ -> true }))
        assertThrows(IllegalStateException::class.java) { RustEngines(parts(), fake.open) }
        assertTrue(fake.calls.indexOf("closeEngine") in 0 until fake.calls.indexOf("awaitWrites"))
        assertEquals(1, fake.closed)
    }

    @Test
    fun whatTheBindingThrowsComesOutAsKotlinsEngineThrowsIt() {
        val panicked = ArrayList<Int>()
        val parts = RustEngines.Parts(
            open = { Opened.Missing(it) }, clock = CLOCK, panicked = { panicked += it },
            packUnavailable = { kind, status -> FileNotFoundException("$kind $status") },
        )
        fun thrown(e: EngineException) = RustEngines.thrown(e, parts) { 2 }
        assertTrue(thrown(EngineException.Data("engine/pinyin.data", "bad")) is DataFormatException)
        assertEquals(IOException::class.java, thrown(EngineException.Io("engine/pinyin.data", "gone")).javaClass)
        assertEquals("text Missing", (thrown(EngineException.PackUnavailable("text", "Missing")) as FileNotFoundException).message)
        assertTrue(thrown(EngineException.Panic("boom")) is IllegalStateException)
        assertEquals(listOf(2), panicked)
        for (e in listOf(EngineException.OffThread(), EngineException.Reentry(), EngineException.Closed())) {
            assertSame(e, (thrown(e) as IllegalStateException).cause)
        }
    }

    @Test
    fun aCallbackThatThrowsIsThrownAfterTheCallNotIntoTheBinding() {
        val fake = Fake(
            mutableMapOf(
                "learning" to { a ->
                    (a[3] as TextShown).shown("體")
                    assertFalse("the binding hears no", (a[4] as CandidateAct).act(1, 2, "x"))
                    RsLearningResult.Done(0)
                },
            ),
        )
        val engines = RustEngines(parts(), fake.open)
        val thrown = runCatching {
            engines.learning("pinyin", LearningOp.Pin(2, "x"), shown = { throw IllegalArgumentException("shown") }, act = { _, _, _ -> error("act") })
        }.exceptionOrNull()
        assertEquals("the first", "shown", thrown?.message)
        // act null: no callback, the engine presses
        fake.answers["learning"] = { a -> assertNull(a[4]); RsLearningResult.Done(3) }
        assertEquals(LearningResult.Done(3), engines.learning(null, LearningOp.Overview))
    }

    @Test
    fun settingsKeepTheCallersObjectAndTellTheOwnKeys() {
        val sent = ArrayList<RsSettings>()
        val fake = Fake(mutableMapOf("setSettings" to { a -> sent += a[0] as RsSettings; Unit }))
        val engines = RustEngines(parts(), fake.open)
        assertEquals("the default told at the start", listOf(rsSettings(EngineSettings())), sent)
        val first = EngineSettings(pageSize = 5)
        engines.settings = first
        engines.settings = first.copy()
        assertSame("an equal one leaves the first held, as Engines does", first, engines.settings)
        assertEquals(2, sent.size)
        val own = listOf("qwe", "rty", "uio", "pas", "dfg", "hjk", "lzx", "cvb", "nm")
        engines.settings = first.copy(ownKeys = own)
        val code = NineKeyLetters.custom(own).codes[0]
        assertEquals(NineKeyLetters.custom(own), NineKeyLetters.ofCode(code.code))
        engines.settings = first
        assertNull("none told after one was", NineKeyLetters.ofCode(code.code))
    }

    @Test
    fun theListenerSavesThroughTheAdditionsAndTellsErrorsByKind() {
        val saved = ArrayList<String>()
        var refuse = false
        val errors = ArrayList<IOException>()
        val additions = Engines.Additions(
            phrases = "", dictionaries = "", dictionary = { null },
            savePhrases = { p -> if (refuse) throw IOException("not read") else saved += CustomPhrases.format(p.all) },
            saveCommonWords = { w -> saved += w.format() },
            dictionaryPending = { true },
        )
        val fake = Fake()
        val engines = RustEngines(parts(onError = { errors += it }, additions = { RustEngines.Added(additions, null, null) }), fake.open)
        val l = fake.listener
        assertTrue(l.savePhrases("ni,1=你\n"))
        assertEquals(listOf("ni,1=你\n"), saved)
        refuse = true
        assertFalse(l.savePhrases("ni,1=你\n"))
        assertTrue(l.saveCommonWords(CommonWords.parse("").words.format()))
        assertTrue(l.dictionaryPending())
        l.onError(ErrorKind.KEPT_ASIDE, "a")
        l.onError(ErrorKind.UNSAVED, "b")
        l.onError(ErrorKind.DATA, "c")
        assertTrue(errors[0] is RecordStore.KeptAside)
        assertTrue(errors[1] is Unsaved)
        assertEquals(IOException::class.java, errors[2].javaClass)
        assertEquals(CLOCK.offset(1), l.offset(1))
        RustEngines(RustEngines.Parts(open = { throw SecurityException("x") }, clock = CLOCK), fake.open)
        assertTrue("an open that throws is a missing file", fake.listener.open("p") is Opened.Missing)
        engines.close()
    }

    @Test
    fun theMergedDictionaryCrossesByPathAndStampAndAnUnreadOneIsTold() {
        var starts = ArrayList<RsStart>()
        val fake = Fake()
        val open: (EngineListener, RsStart) -> RustEngineInterface = { l, s -> starts += s; fake.open(l, s) }
        val errors = ArrayList<IOException>()
        RustEngines(parts(onError = { errors += it }, additions = { throw IOException("unread") }), open)
        assertTrue(starts.single().additions!!.unread)
        assertEquals(1, errors.size)
        starts = ArrayList()
        val noFile = Engines.Additions(phrases = "p", dictionaries = "d", dictionary = { null }, commonWords = "c", rareChars = "r", dictionaryStale = true)
        RustEngines(parts(additions = { RustEngines.Added(noFile, File("/m"), File("/i")) }), open)
        assertEquals(RsAdditions("p", "d", "c", "r", null, "/i", true, false), starts.single().additions)
    }

    @Test
    fun rareHeldKeptByTheTextsIdentityTillAReload() {
        var asked = 0
        val fake = Fake(mutableMapOf("rareHeld" to { a -> asked++; (a[0] as List<*>).take(1) }))
        val engines = RustEngines(parts(), fake.open)
        val texts = listOf("鿏", "一")
        assertEquals(setOf("鿏"), engines.rareHeld(texts, keep = true))
        assertEquals(setOf("鿏"), engines.rareHeld(texts, keep = true))
        assertEquals(1, asked)
        engines.rareHeld(texts.toList(), keep = true)
        assertEquals("other texts", 2, asked)
        engines.reload()
        engines.rareHeld(texts, keep = true)
        assertEquals(3, asked)
    }

    @Test
    fun aCommitsContextIsReadBetweenKeysASliceAtATime() {
        val queued = ArrayList<Runnable>()
        var left = 2
        val snapshot = RsSnapshot("你", "", emptyList(), 0, false, false, true, false, emptyList(), 0, 0, false, "", emptyList(), 0, emptyList(), 0, -1, false, emptyList(), false, null, -1, false, 0, null, emptyList())
        val fake = Fake(mutableMapOf("onEvent" to { _ -> snapshot }, "readAhead" to { _ -> --left > 0 }))
        val engines = RustEngines(parts(between = { queued += it }), fake.open)
        engines.onEvent("pinyin", EngineEvent.CHAR, 'a'.code)
        engines.onEvent("pinyin", EngineEvent.CHAR, 'a'.code)
        assertEquals("one queued at a time", 1, queued.size)
        queued.removeAt(0).run()
        assertEquals("more left: queued again", 1, queued.size)
        queued.removeAt(0).run()
        assertEquals(0, queued.size)
        assertEquals(2, fake.calls.count { it == "readAhead" })
    }

    // ---- the doors over the real binding, on the made-up data the Rust engine's own tests type on

    private val parity = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")
    private val files = File(parity, "engine/files")

    private fun fileOf(path: String) = if (path == InputMethodCatalog.PINYIN_DATA) File(parity, "fixture.data") else File(files, path)

    private interface LibC : Library {
        fun open(path: String, flags: Int): Int
    }

    private fun opened(path: String): Opened {
        val file = fileOf(path)
        if (!file.isFile) return Opened.Missing("no $path")
        return Opened.Region(libc.open(file.path, 0), 0u, file.length().toULong())
    }

    private fun rust(userDir: File?, open: (String) -> Opened = ::opened) =
        RustEngines(RustEngines.Parts(open = open, userDir = userDir, clock = CLOCK, background = false)).also { it.settings = SETTINGS }

    private fun kotlin(): Engines {
        val inPlace = Executor { it.run() }
        val blobs = Blobs { path -> fileOf(path).takeIf { it.isFile }?.let { ByteBuffer.wrap(it.readBytes()) } ?: throw FileNotFoundException(path) }
        return Engines(blobs, null, warmUps = inPlace, contextReads = inPlace, clock = CLOCK, background = inPlace, offHostThread = null)
            .also { it.settings = SETTINGS }
    }

    private fun org.fcitx.fcitx5.android.engine.runtime.EngineDoors.typed(keys: String): List<String> {
        make(PINYIN)
        for (c in keys) onEvent(PINYIN, EngineEvent.CHAR, c.code)
        return candidates(PINYIN, 0, 10).map { it.text }
    }

    @Test
    fun theDoorsAnswerAsKotlinsEngineAndTheWritesAreWaitedFor() {
        val dir = Files.createTempDirectory("rust-engines").toFile()
        try {
            val rust = rust(dir)
            val kotlin = kotlin()
            assertEquals(kotlin.typed("nihao"), rust.typed("nihao"))
            assertEquals(kotlin.offers(PINYIN, 1), rust.offers(PINYIN, 1))
            assertEquals(kotlin.onEvent(PINYIN, EngineEvent.PICK, 2).commit, rust.onEvent(PINYIN, EngineEvent.PICK, 2).commit)
            assertEquals(kotlin.typed("nihao"), rust.typed("nihao"))
            assertEquals(kotlin.userWordCounts(), rust.userWordCounts())
            assertEquals(kotlin.pinyinOf("你好"), rust.pinyinOf("你好"))
            assertEquals(kotlin.useHabits, rust.useHabits)
            var offThread: Throwable? = null
            Thread { offThread = runCatching { rust.candidates(PINYIN, 0, 1) }.exceptionOrNull() }.apply { start(); join() }
            assertTrue("$offThread", offThread?.cause is EngineException.OffThread)
            rust.close()
            assertTrue(rust.awaitWrites(5_000))
            kotlin.close()
        } finally {
            dir.deleteRecursively()
        }
    }

    @Test
    fun anUnusablePackIsThrownAsTheAppTellsIt() {
        val rust = RustEngines(
            RustEngines.Parts(
                open = { if (it == InputMethodCatalog.PINYIN_DATA) Opened.Unavailable("text", "Missing") else opened(it) },
                clock = CLOCK, background = false, packUnavailable = { kind, status -> FileNotFoundException("$kind:$status") },
            ),
        )
        // its settings taken all the same, as Kotlin's engine takes them
        rust.settings = SETTINGS.copy(pageSize = 5)
        rust.useHabits = false
        val thrown = runCatching { rust.make(PINYIN) }.exceptionOrNull()
        assertEquals("text:Missing", thrown?.message)
        // and answered as Kotlin's with no data answers them: the app tells every engine these as it is made
        val kotlin = Engines({ throw FileNotFoundException(it) }, null, offHostThread = null).apply { useHabits = false }
        assertEquals(kotlin.useHabits, rust.useHabits)
        assertEquals(kotlin.learning(null, BackupOp.SetAuto(true)), rust.learning(null, BackupOp.SetAuto(true)))
        kotlin.close()
        rust.close()
    }

    private companion object {
        // what the binding answers where a test names nothing: a null would not unbox
        val DEFAULTS = mapOf<String, Any>("panics" to 0, "busy" to 0L, "kernel" to "PORTABLE", "awaitWrites" to true)
        const val PINYIN = InputMethodCatalog.PINYIN
        val SETTINGS = EngineSettings(modelLevel = ModelLevel.LOW)
        val libc: LibC = Native.load("c", LibC::class.java)
        val CLOCK = object : Clock {
            override fun now() = 1_765_000_000_000L
            override fun offset(at: Long) = 8 * 3_600_000
            override fun uptimeMillis() = 1000L
        }
    }
}
