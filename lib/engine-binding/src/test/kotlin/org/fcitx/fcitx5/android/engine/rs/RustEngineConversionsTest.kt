/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.data.CharLevel
import org.fcitx.fcitx5.android.engine.glide.Glide
import org.fcitx.fcitx5.android.engine.glide.GlideLayout
import org.fcitx.fcitx5.android.engine.glide.GlideReading
import org.fcitx.fcitx5.android.engine.handwriting.InkReading
import org.fcitx.fcitx5.android.engine.learn.Code
import org.fcitx.fcitx5.android.engine.learn.Tier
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
import org.fcitx.fcitx5.android.engine.pinyin.Fuzzy
import org.fcitx.fcitx5.android.engine.pinyin.Near
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.Touch
import org.fcitx.fcitx5.android.engine.pinyin.ZhuyinKeys
import org.fcitx.fcitx5.android.engine.reading.CandidateCard
import org.fcitx.fcitx5.android.engine.reading.CardReading
import org.fcitx.fcitx5.android.engine.reading.CharCard
import org.fcitx.fcitx5.android.engine.reading.ReadingStyle
import org.fcitx.fcitx5.android.engine.reading.WordCard
import org.fcitx.fcitx5.android.engine.rs.ffi.Range
import org.fcitx.fcitx5.android.engine.rs.ffi.RsAction
import org.fcitx.fcitx5.android.engine.rs.ffi.RsAsk
import org.fcitx.fcitx5.android.engine.rs.ffi.RsBackupHead
import org.fcitx.fcitx5.android.engine.rs.ffi.RsBackupInfo
import org.fcitx.fcitx5.android.engine.rs.ffi.RsBackupOp
import org.fcitx.fcitx5.android.engine.rs.ffi.RsBackupResult
import org.fcitx.fcitx5.android.engine.rs.ffi.RsCandidateAct
import org.fcitx.fcitx5.android.engine.rs.ffi.RsCandidateCard
import org.fcitx.fcitx5.android.engine.rs.ffi.RsCardReading
import org.fcitx.fcitx5.android.engine.rs.ffi.RsCharCard
import org.fcitx.fcitx5.android.engine.rs.ffi.RsCharRow
import org.fcitx.fcitx5.android.engine.rs.ffi.RsCharSyllables
import org.fcitx.fcitx5.android.engine.rs.ffi.RsCode
import org.fcitx.fcitx5.android.engine.rs.ffi.RsContext
import org.fcitx.fcitx5.android.engine.rs.ffi.RsGlideKey
import org.fcitx.fcitx5.android.engine.rs.ffi.RsGlidePath
import org.fcitx.fcitx5.android.engine.rs.ffi.RsGlideReading
import org.fcitx.fcitx5.android.engine.rs.ffi.RsGridReading
import org.fcitx.fcitx5.android.engine.rs.ffi.RsHomophones
import org.fcitx.fcitx5.android.engine.rs.ffi.RsImportBatch
import org.fcitx.fcitx5.android.engine.rs.ffi.RsImported
import org.fcitx.fcitx5.android.engine.rs.ffi.RsInkReading
import org.fcitx.fcitx5.android.engine.rs.ffi.RsLearningOp
import org.fcitx.fcitx5.android.engine.rs.ffi.RsLearningResult
import org.fcitx.fcitx5.android.engine.rs.ffi.RsListed
import org.fcitx.fcitx5.android.engine.rs.ffi.RsListedItem
import org.fcitx.fcitx5.android.engine.rs.ffi.RsMenu
import org.fcitx.fcitx5.android.engine.rs.ffi.RsNear
import org.fcitx.fcitx5.android.engine.rs.ffi.RsNineKeys
import org.fcitx.fcitx5.android.engine.rs.ffi.RsOnCandidate
import org.fcitx.fcitx5.android.engine.rs.ffi.RsOverview
import org.fcitx.fcitx5.android.engine.rs.ffi.RsPart
import org.fcitx.fcitx5.android.engine.rs.ffi.RsRareGrid
import org.fcitx.fcitx5.android.engine.rs.ffi.RsReply
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSnapshot
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSpan
import org.fcitx.fcitx5.android.engine.rs.ffi.RsTableKeyboard
import org.fcitx.fcitx5.android.engine.rs.ffi.RsTableSettings
import org.fcitx.fcitx5.android.engine.rs.ffi.RsTouch
import org.fcitx.fcitx5.android.engine.rs.ffi.RsUserWord
import org.fcitx.fcitx5.android.engine.rs.ffi.RsUserWordKind
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceWord
import org.fcitx.fcitx5.android.engine.rs.ffi.RsWhy
import org.fcitx.fcitx5.android.engine.rs.ffi.RsWordCard
import org.fcitx.fcitx5.android.engine.rs.ffi.RsWordRow
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.ImportLayer
import org.fcitx.fcitx5.android.engine.runtime.ModelLevel
import org.fcitx.fcitx5.android.engine.runtime.TableSettings
import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Offer
import org.fcitx.fcitx5.android.engine.stroke.StrokeShape
import org.fcitx.fcitx5.android.engine.table.KeyLabels
import org.fcitx.fcitx5.android.engine.table.TableRoots
import org.fcitx.fcitx5.android.engine.user.RareGrid
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

/** [RustEngines]'s conversions of each type both ways, Kotlin's to the binding's and back. */
class RustEngineConversionsTest {

    @Test
    fun aSnapshotComesOverWhole() {
        val rs = RsSnapshot(
            commit = "你", preedit = "ni hao", candidates = listOf("你好", "拟好"), page = 1, hasPreviousPage = true,
            hasNextPage = true, handled = true, predicting = true, hints = listOf("h"), total = 9, first = 7, actionable = true,
            labels = "12", syllables = listOf("ni"), syllablesId = 3, syllablesSaid = listOf("hao"), deleteBefore = 2, cursor = 4,
            lookingUp = true, readings = listOf(listOf("ni3")), picked = true,
            spacePicks = 1, spaceMarks = true, spacePicksIn = 300, preeditMarks = listOf(Range(1, 2)),
        )
        val s = snapshotOf(rs)
        assertEquals("你", s.commit)
        assertEquals(listOf("你好", "拟好"), s.candidates)
        assertEquals(listOf(listOf("ni3")), s.readings)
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
        val touch = Touch(0.1f, 0.2f, 30f, 40f, listOf(Near('w', 1f, 0f, 1f, 1f, true)), stacked = true)
        val rsTouch = RsTouch(0.1f, 0.2f, 30f, 40f, true, listOf(RsNear('w'.code.toUShort(), 1f, 0f, 1f, 1f, true)))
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
            candidateReading = ReadingStyle.ZHUYIN, strokeSingles = 3, strokeMode = EngineSettings.STROKE_PER_CHAR, wubi98 = true,
            auxCode = EngineSettings.AUX_ZIRANMA,
            auxMode = EngineSettings.STROKE_PER_CHAR,
            auxButton = false,
            auxDirect = true,
            toneMode = EngineSettings.STROKE_ANY,
        )
        val rs = rsSettings(s)
        assertEquals(listOf("Z_ZH"), rs.fuzzy)
        assertEquals("MEDIUM", rs.modelLevel)
        assertEquals("ZHUYIN", rs.candidateReading)
        assertEquals(RsTableSettings(true, null, null, "Roots", null), rs.tables["wubi"])
        assertEquals(listOf(EngineSettings.XIAOHE, 5, 3, true, listOf("ab")), listOf(rs.shuangpin, rs.pageSize, rs.strokeSingles, rs.wubi98, rs.ownKeys))
        assertEquals(EngineSettings.STROKE_PER_CHAR, rs.strokeMode)
        assertEquals(EngineSettings.AUX_ZIRANMA, rs.auxCode)
        assertEquals(EngineSettings.STROKE_PER_CHAR, rs.auxMode)
        assertEquals(false to true, rs.auxButton to rs.auxDirect)
        assertEquals(EngineSettings.STROKE_ANY, rs.toneMode)
    }

    @Test
    fun settingsTheRustHostSentComeBackAsTheAppSetsThem() {
        val base = EngineSettings(
            shuangpin = EngineSettings.XIAOHE, fuzzy = setOf(Fuzzy.Z_ZH, Fuzzy.IN_ING), fuzzyEven = true, modelLevel = ModelLevel.LOW, pageSize = 7,
            tables = mapOf("wubi" to TableSettings(autoSelect = true, keyLabels = KeyLabels.ROOTS), "zhengma" to TableSettings(hint = false)),
            ownKeys = listOf("qw", "er"), candidateReading = ReadingStyle.PINYIN, strokeSingles = 2, strokeMode = EngineSettings.STROKE_PER_CHAR, wubi98 = true, typos = false,
            auxCode = EngineSettings.AUX_IMPORTED,
        )
        val nines = listOf(
            NineKeyLetters.STANDARD, NineKeyLetters.G14, NineKeyLetters.G18, NineKeyLetters.NINE_SP, ZhuyinKeys.NINE, ZhuyinKeys.DACHEN,
            NineKeyLetters.of(listOf("ab", "cdef")), NineKeyLetters.custom(listOf("qwe", "rt yu", "iop", "asd", "fgh", "jkl", "zxc", "vbnm")),
        )
        for (nine in nines) {
            val s = base.copy(nineKeys = nine)
            assertEquals(s, settingsOf(rsSettings(s)))
            assertEquals(rsSettings(s), rsSettings(settingsOf(rsSettings(s))))
        }
        assertEquals(EngineSettings(), settingsOf(rsSettings(EngineSettings())))
    }

    @Test
    fun eachCorrectionCrossesAlone() {
        val sent = listOf(EngineSettings(keyTwice = true), EngineSettings(keyMissed = true), EngineSettings(keysSwapped = true))
        sent.forEachIndexed { i, s ->
            val rs = rsSettings(s)
            assertEquals(listOf(i == 0, i == 1, i == 2), listOf(rs.keyTwice, rs.keyMissed, rs.keysSwapped))
            assertEquals(s, settingsOf(rs))
        }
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
            LearningOp.UndoGone(9) to RsLearningOp.UndoGone(9),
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
            LearningOp.ForgetEnglish(listOf("teh")) to RsLearningOp.ForgetEnglish(listOf("teh")),
            LearningOp.EditWord(word, "你号", "ni hao") to RsLearningOp.EditWord(rsWord, "你号", "ni hao"),
            LearningOp.RestoreCorrection(listOf("x")) to RsLearningOp.RestoreCorrection(listOf("x")),
            LearningOp.VoiceAlways("x", true) to RsLearningOp.VoiceAlways("x", true),
            LearningOp.RemoveItems(listOf(item)) to RsLearningOp.RemoveItems(listOf(rsItem)),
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
                LearningResult.Menu("词", WordKind.IMPORTED, listOf(MenuItem.PIN, MenuItem.WHY), Why(Tier.PINNED, 3, Code("wb", "a"), "整", true, true, true), BlockScope.UNDER_CODE),
            RsLearningResult.Text("t") to LearningResult.Text("t"),
            RsLearningResult.Failed to LearningResult.Failed,
            RsLearningResult.Cleared(LearningResult.ALL) to LearningResult.Cleared(LearningResult.ALL),
            RsLearningResult.Overview(RsOverview(1, 2, 3, 4, 5, true, false, 6)) to LearningResult.Overview(1, 2, 3, 4, 5, true, false, 6),
            RsLearningResult.Saving(true, false, false, 2) to LearningResult.Saving(true, false, false, 2),
            RsLearningResult.Listed(listOf(RsListedItem(null, "", "你", "", false, false))) to LearningResult.Listed(listOf(ListedItem(null, "", "你"))),
            RsLearningResult.Backup(RsBackupResult(true, listOf(RsBackupInfo("b", head, true, 9)), true, head, true, byteArrayOf(5), "e", true, 7L)) to
                BackupResult(true, listOf(BackupInfo("b", BackupHead(1, 2, 3, 4, "0.7.1"), true, 9)), true, BackupHead(1, 2, 3, 4, "0.7.1"), true, byteArrayOf(5), "e", true, 7L),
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
        val roots = TableRoots(mapOf('g' to "王"), mapOf('g' to listOf("王", "一")))
        val k = tableKeyboardOf(rs, roots)
        assertEquals(setOf(';'), k.keys)
        assertEquals(KeyLabels.ROOTS, k.labels)
        assertSame(roots, k.roots)
        assertTrue(k.lookingUp && !k.lookUpKey)
        assertNull(tableKeyboardOf(rs.copy(hasRoots = false, labels = "NONE"), roots).roots)
    }

    @Test
    fun theUsersWordsGridAndImportsComeBack() {
        assertEquals(ImportLayer.Imported(1, 2, 3, 4, 5), importedOf(RsImported(1u, 2u, 3u, 4u, 5u)))
        assertEquals(ImportLayer.Batch(1, "f.txt", 20000, 9, 8), batchOf(RsImportBatch(1, "f.txt", 20000, 9, 8)))
        val grid: RareGrid = rareGridOf(RsRareGrid(listOf(0x4E00, 0x4E01), byteArrayOf(0, 1), listOf(0u, 1u, 3u), listOf(0u, 1u, 2u), listOf("yi" to "yī", "ding" to "dīng", "zheng" to "zhēng").map { (s, p) -> RsGridReading(s, 1, p) }, List(CharLevel.GRID.size) { it }))
        assertEquals(2, grid.size)
        assertEquals(CharLevel.entries[1], grid.level(1))
        assertEquals(listOf("dīng", "zhēng"), grid.readings(1).map { it.pinyin })
        val syllables = charSyllablesOf(listOf(RsCharSyllables(0x20000u, listOf(1, 2))))
        assertArrayEquals(intArrayOf(1, 2), syllables[0x20000])
    }

    @Test
    fun homophonesAndAsksCrossByValue() {
        val rs = RsHomophones(listOf(RsVoiceWord("你们", listOf(listOf(10), listOf(20)), 0.5f)), listOf("你们"), 1u)
        val h = homophonesOf(rs)
        assertEquals(1, h.added)
        assertEquals(setOf("你们"), h.own)
        assertEquals(rs, rsHomophones(h))
        val ask = RsAsk("词", "ci", "次", "此", true, listOf(1, 3), true, false)
        assertEquals(ask, rsAsk(askOf(ask)))
        val reply = replyOf(RsReply(true, ask))
        assertTrue(reply.open)
        assertEquals(setOf(1, 3), reply.ask!!.cells)
    }
}
