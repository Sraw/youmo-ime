/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.glide.Glide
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
import org.fcitx.fcitx5.android.engine.rs.ffi.RsAction
import org.fcitx.fcitx5.android.engine.rs.ffi.RsAsk
import org.fcitx.fcitx5.android.engine.rs.ffi.RsBackupHead
import org.fcitx.fcitx5.android.engine.rs.ffi.RsBackupOp
import org.fcitx.fcitx5.android.engine.rs.ffi.RsCandidateAct
import org.fcitx.fcitx5.android.engine.rs.ffi.RsCandidateCard
import org.fcitx.fcitx5.android.engine.rs.ffi.RsCardReading
import org.fcitx.fcitx5.android.engine.rs.ffi.RsCharCard
import org.fcitx.fcitx5.android.engine.rs.ffi.RsCharSyllables
import org.fcitx.fcitx5.android.engine.rs.ffi.RsChoice
import org.fcitx.fcitx5.android.engine.rs.ffi.RsCode
import org.fcitx.fcitx5.android.engine.rs.ffi.RsContext
import org.fcitx.fcitx5.android.engine.rs.ffi.RsGlideKey
import org.fcitx.fcitx5.android.engine.rs.ffi.RsGlidePath
import org.fcitx.fcitx5.android.engine.rs.ffi.RsGlideReading
import org.fcitx.fcitx5.android.engine.rs.ffi.RsHomophones
import org.fcitx.fcitx5.android.engine.rs.ffi.RsImportBatch
import org.fcitx.fcitx5.android.engine.rs.ffi.RsImported
import org.fcitx.fcitx5.android.engine.rs.ffi.RsInkReading
import org.fcitx.fcitx5.android.engine.rs.ffi.RsLearningOp
import org.fcitx.fcitx5.android.engine.rs.ffi.RsLearningResult
import org.fcitx.fcitx5.android.engine.rs.ffi.RsListed
import org.fcitx.fcitx5.android.engine.rs.ffi.RsListedItem
import org.fcitx.fcitx5.android.engine.rs.ffi.RsNear
import org.fcitx.fcitx5.android.engine.rs.ffi.RsNineKeys
import org.fcitx.fcitx5.android.engine.rs.ffi.RsOfferedWord
import org.fcitx.fcitx5.android.engine.rs.ffi.RsOnCandidate
import org.fcitx.fcitx5.android.engine.rs.ffi.RsRareGrid
import org.fcitx.fcitx5.android.engine.rs.ffi.RsReply
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSettings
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
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.Engines
import org.fcitx.fcitx5.android.engine.runtime.ImportLayer
import org.fcitx.fcitx5.android.engine.runtime.ModelLevel
import org.fcitx.fcitx5.android.engine.runtime.TableSettings
import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Choice
import org.fcitx.fcitx5.android.engine.session.Offer
import org.fcitx.fcitx5.android.engine.session.OfferedWord
import org.fcitx.fcitx5.android.engine.session.Snapshot
import org.fcitx.fcitx5.android.engine.session.WordOffer
import org.fcitx.fcitx5.android.engine.stroke.StrokeShape
import org.fcitx.fcitx5.android.engine.table.KeyLabels
import org.fcitx.fcitx5.android.engine.table.TableKeyboard
import org.fcitx.fcitx5.android.engine.table.TableRoots
import org.fcitx.fcitx5.android.engine.user.RareGrid
import org.fcitx.fcitx5.android.input.voice.VoiceEdits
import org.fcitx.fcitx5.android.input.voice.VoiceHomophones

// The app's engine types to and from the binding's records (lib/engine-rs/ffi/src/convert.rs, the other half): enums
// by their Kotlin names, except where the Rust side reads another key (a table's key labels by KeyLabels.key).

// ---- typing

internal fun snapshotOf(s: RsSnapshot) = Snapshot(
    commit = s.commit, preedit = s.preedit, candidates = s.candidates, page = s.page, hasPreviousPage = s.hasPreviousPage,
    hasNextPage = s.hasNextPage, handled = s.handled, predicting = s.predicting, hints = s.hints, total = s.total,
    first = s.first, actionable = s.actionable, labels = s.labels, syllables = s.syllables, syllablesId = s.syllablesId,
    syllablesSaid = s.syllablesSaid, deleteBefore = s.deleteBefore, cursor = s.cursor, lookingUp = s.lookingUp,
    readings = s.readings, picked = s.picked,
    wordOffer = s.wordOffer?.let { o -> WordOffer(o.id, o.words.map(::offeredOf)) },
    spacePicks = s.spacePicks, spaceMarks = s.spaceMarks, spacePicksIn = s.spacePicksIn,
    remembered = s.remembered?.let(::offeredOf), preeditMarks = s.preeditMarks.map { it.first..it.last },
)

internal fun offeredOf(w: RsOfferedWord) = OfferedWord(w.text, w.code)

internal fun choiceOf(c: RsChoice) = Choice(c.text, c.hint, c.readings)

internal fun offersOf(bits: UInt): Set<Offer> = Offer.entries.filterTo(LinkedHashSet()) { bits.toInt() and it.bit != 0 }

private fun Char.unit(): UShort = code.toUShort()

private fun UShort.char(): Char = toInt().toChar()

internal fun rsTouch(t: Touch) = RsTouch(
    t.dx, t.dy, t.widthDp, t.heightDp, t.near.map { RsNear(it.char.unit(), it.nx, it.ny, it.nw, it.nh, it.stacked) },
)

internal fun touchOf(t: RsTouch) = Touch(t.dx, t.dy, t.widthDp, t.heightDp, t.near.map { Near(it.char.char(), it.nx, it.ny, it.nw, it.nh, it.stacked) })

internal fun rsGlide(g: Glide) = RsGlidePath(
    g.path.toList(), g.layout.keys.map { (c, at) -> RsGlideKey(c.unit(), at.first, at.second) }, g.shift, g.capsLock,
)

private fun rsGlideReading(r: GlideReading) = RsGlideReading(r.keys, r.word, r.score, r.pinyin)

private fun glideReadingOf(r: RsGlideReading) = GlideReading(r.keys, r.word, r.score, r.pinyin)

// a variant for each of Action's: one flat table reads plainer than any split
@Suppress("CyclomaticComplexMethod")
internal fun rsAction(a: Action): RsAction = when (a) {
    is Action.Key -> RsAction.Key(a.char.unit(), a.glided, a.at, a.touch?.let(::rsTouch), a.capsLock)
    Action.Backspace -> RsAction.Backspace
    is Action.Select -> RsAction.Select(a.index)
    is Action.Pick -> RsAction.Pick(a.index)
    is Action.Forget -> RsAction.Forget(a.index)
    is Action.Pin -> RsAction.Pin(a.index)
    is Action.Unpin -> RsAction.Unpin(a.index)
    is Action.Demote -> RsAction.Demote(a.index, a.on)
    is Action.Shown -> RsAction.Shown(a.text)
    is Action.Block -> RsAction.Block(a.index)
    Action.NextPage -> RsAction.NextPage
    Action.PreviousPage -> RsAction.PreviousPage
    is Action.Syllable -> RsAction.Syllable(a.index, a.of)
    is Action.Letter -> RsAction.Letter(a.letter.unit(), a.again, a.glided)
    is Action.NineKey -> RsAction.NineKey(a.digit.unit(), a.upper, a.touch?.let(::rsTouch))
    Action.CommitRaw -> RsAction.CommitRaw
    is Action.Ink -> RsAction.Ink(a.piece, a.reading?.let { RsInkReading(it.texts, it.scores.toList()) })
    is Action.Glide -> RsAction.Glide(a.glide?.let(::rsGlide), a.readings?.map(::rsGlideReading))
    is Action.Stroke -> RsAction.Stroke(a.stroke.unit())
    is Action.Cursor -> RsAction.Cursor(a.at)
    is Action.Step -> RsAction.Step(a.by)
    Action.LookUp -> RsAction.LookUp
    Action.Reset -> RsAction.Reset
    is Action.Remember -> RsAction.Remember(a.id, a.index, a.before)
    is Action.Unremember -> RsAction.Unremember(a.text, a.code)
    is Action.OfferShown -> RsAction.OfferShown(a.id)
    Action.DropPredictions -> RsAction.DropPredictions
    is Action.Context -> RsAction.Context(RsContext(a.before, a.cleared, a.host, a.started, a.after, a.selected, a.offers, a.said))
}

/** What [glide] answers: its own path back where the engine handed the path on (English), else only the readings. */
internal fun glideOf(a: RsAction?, sent: Glide): Action.Glide? = when (a) {
    null -> null
    is RsAction.Glide -> Action.Glide(a.glide?.let { sent }, a.readings?.map(::glideReadingOf))
    else -> throw IllegalStateException("a glide answered with ${a.javaClass.simpleName}")
}

internal fun inkReadingOf(r: RsInkReading) = InkReading(r.texts, r.scores.toDoubleArray())

// ---- settings

internal fun rsNineKeys(k: NineKeyLetters): RsNineKeys {
    val rows = k.codes.map { k.rowsOf(it).joinToString(" ") }
    val oneRowEach = k.codes.all { k.rowsOf(it).size == 1 }
    return when {
        k == NineKeyLetters.STANDARD -> RsNineKeys.Named(STANDARD)
        k == NineKeyLetters.NINE_SP -> RsNineKeys.Named(NINE_SP)
        k == ZhuyinKeys.NINE -> RsNineKeys.Named(ZHUYIN)
        k == ZhuyinKeys.DACHEN -> RsNineKeys.Named(DACHEN)
        // the built-in groups with rows of a layout's own are custom groups that come out as them (NineKeyLetters.custom)
        k == NineKeyLetters.G14 && oneRowEach -> RsNineKeys.Named(G14)
        k == NineKeyLetters.G18 && oneRowEach -> RsNineKeys.Named(G18)
        k.isGrouped -> RsNineKeys.Custom(rows)
        else -> RsNineKeys.Nine(rows)
    }
}

internal fun rsSettings(s: EngineSettings) = RsSettings(
    shuangpin = s.shuangpin, shuangpinKeysShown = s.shuangpinKeysShown, shuangpinUnpairedSlips = s.shuangpinUnpairedSlips,
    fuzzy = s.fuzzy.map { it.name }, typos = s.typos, prediction = s.prediction, spacePicksPrediction = s.spacePicksPrediction,
    emoji = s.emoji, chaizi = s.chaizi, builtInPhrases = s.builtInPhrases, pageSize = s.pageSize, modelLevel = s.modelLevel.name,
    latinWords = s.latinWords, abbreviations = s.abbreviations,
    tables = s.tables.mapValues { (_, t) -> RsTableSettings(t.autoSelect, t.hint, t.orderByUse, t.keyLabels?.key, t.offerWords, t.topOnNext) },
    nineKeys = rsNineKeys(s.nineKeys), ownKeys = s.ownKeys, englishSuggest = s.englishSuggest, englishAutoSpace = s.englishAutoSpace,
    candidateReading = s.candidateReading.name, strokeSingles = s.strokeSingles, strokeMode = s.strokeMode, wubi98 = s.wubi98,
    symbols = s.symbols,
    auxCode = s.auxCode,
)

internal fun nineKeysOf(k: RsNineKeys): NineKeyLetters = when (k) {
    is RsNineKeys.Named -> when (k.name) {
        G14 -> NineKeyLetters.G14
        G18 -> NineKeyLetters.G18
        NINE_SP -> NineKeyLetters.NINE_SP
        ZHUYIN -> ZhuyinKeys.NINE
        DACHEN -> ZhuyinKeys.DACHEN
        else -> NineKeyLetters.STANDARD
    }
    is RsNineKeys.Nine -> NineKeyLetters.of(k.groups)
    is RsNineKeys.Custom -> NineKeyLetters.custom(k.groups)
}

/** The settings the Rust host sent the engine, as the app keeps them. */
internal fun settingsOf(s: RsSettings) = EngineSettings(
    shuangpin = s.shuangpin, shuangpinKeysShown = s.shuangpinKeysShown, shuangpinUnpairedSlips = s.shuangpinUnpairedSlips,
    fuzzy = s.fuzzy.map(Fuzzy::valueOf).toSet(), typos = s.typos, prediction = s.prediction,
    spacePicksPrediction = s.spacePicksPrediction, emoji = s.emoji, chaizi = s.chaizi, builtInPhrases = s.builtInPhrases,
    pageSize = s.pageSize, modelLevel = ModelLevel.valueOf(s.modelLevel), latinWords = s.latinWords, abbreviations = s.abbreviations,
    tables = s.tables.mapValues { (_, t) ->
        TableSettings(t.autoSelect, t.hint, t.orderByUse, t.keyLabels?.let { k -> KeyLabels.entries.first { it.key == k } }, t.offerWords, t.topOnNext)
    },
    nineKeys = nineKeysOf(s.nineKeys), ownKeys = s.ownKeys, englishSuggest = s.englishSuggest, englishAutoSpace = s.englishAutoSpace,
    candidateReading = ReadingStyle.valueOf(s.candidateReading), strokeSingles = s.strokeSingles, strokeMode = s.strokeMode,
    wubi98 = s.wubi98, symbols = s.symbols, auxCode = s.auxCode,
)

// ---- learning

private fun rsKind(k: UserWord.Kind) = when (k) {
    UserWord.Kind.ADDED -> RsUserWordKind.ADDED
    UserWord.Kind.LEARNED -> RsUserWordKind.LEARNED
    UserWord.Kind.BLOCKED -> RsUserWordKind.BLOCKED
}

internal fun kindOf(k: RsUserWordKind) = when (k) {
    RsUserWordKind.ADDED -> UserWord.Kind.ADDED
    RsUserWordKind.LEARNED -> UserWord.Kind.LEARNED
    RsUserWordKind.BLOCKED -> UserWord.Kind.BLOCKED
}

internal fun rsKindOf(k: UserWord.Kind) = rsKind(k)

internal fun rsUserWord(w: UserWord) =
    RsUserWord(w.text, w.pinyin, rsKind(w.kind), w.count, w.neverCorrected, w.lastUsed, w.idle, w.order, w.voiceAlways, w.table)

internal fun userWordOf(w: RsUserWord) =
    UserWord(w.text, w.pinyin, kindOf(w.kind), w.count, w.neverCorrected, w.lastUsed, w.idle, w.order, w.voiceAlways, w.table)

private fun rsCode(c: Code) = RsCode(c.kind, c.keys)

private fun codeOf(c: RsCode) = Code(c.kind, c.keys)

internal fun rsListedItem(i: ListedItem) = RsListedItem(i.code?.let(::rsCode), i.prev, i.text, i.reading, i.blocked, i.demoted)

internal fun listedItemOf(i: RsListedItem) = ListedItem(i.code?.let(::codeOf), i.prev, i.text, i.reading, i.blocked, i.demoted)

private fun rsOn(o: LearningOp.OnCandidate): RsOnCandidate {
    val act = when (o) {
        is LearningOp.Menu -> RsCandidateAct.MENU
        is LearningOp.Delete -> RsCandidateAct.DELETE
        is LearningOp.Block -> RsCandidateAct.BLOCK
        is LearningOp.Pin -> RsCandidateAct.PIN
        is LearningOp.Unpin -> RsCandidateAct.UNPIN
        is LearningOp.Demote -> if (o.on) RsCandidateAct.DEMOTE else RsCandidateAct.UNDEMOTE
        is LearningOp.NoPredict -> RsCandidateAct.NO_PREDICT
        is LearningOp.Report -> RsCandidateAct.REPORT
    }
    return RsOnCandidate(act, o.index, o.text)
}

private fun rsBackupOp(o: BackupOp): RsBackupOp = when (o) {
    BackupOp.Kept -> RsBackupOp.Kept
    is BackupOp.Delete -> RsBackupOp.Delete(o.name)
    is BackupOp.Peek -> RsBackupOp.Peek(o.bytes)
    is BackupOp.Restore -> RsBackupOp.Restore(o.bytes)
    is BackupOp.RestoreKept -> RsBackupOp.RestoreKept(o.name)
    BackupOp.Revert -> RsBackupOp.Revert
    BackupOp.Copy -> RsBackupOp.Copy
    is BackupOp.SetAuto -> RsBackupOp.SetAuto(o.on)
}

// a variant for each of LearningOp's, as rsAction
@Suppress("CyclomaticComplexMethod")
internal fun rsLearningOp(op: LearningOp): RsLearningOp = when (op) {
    is LearningOp.OnCandidate -> RsLearningOp.OnCandidate(rsOn(op))
    is LearningOp.OnPage -> RsLearningOp.OnPage(rsOn(op.op))
    is LearningOp.Undo -> RsLearningOp.Undo(op.token)
    is LearningOp.UseHabits -> RsLearningOp.UseHabits(op.on)
    is LearningOp.ClearRecent -> RsLearningOp.ClearRecent(
        when (op.span) {
            LearningOp.Span.TEN_MINUTES -> RsSpan.TEN_MINUTES
            LearningOp.Span.HOUR -> RsSpan.HOUR
            LearningOp.Span.TODAY -> RsSpan.TODAY
        },
    )
    is LearningOp.ClearLearned -> RsLearningOp.ClearLearned(op.all)
    LearningOp.Overview -> RsLearningOp.Overview
    LearningOp.Saving -> RsLearningOp.Saving
    is LearningOp.ListItems -> RsLearningOp.ListItems(
        when (op.what) {
            LearningOp.Listed.PINS -> RsListed.PINS
            LearningOp.Listed.NO_PREDICT -> RsListed.NO_PREDICT
            LearningOp.Listed.TABLE_BLOCKS -> RsListed.TABLE_BLOCKS
            LearningOp.Listed.DEMOTED -> RsListed.DEMOTED
        },
    )
    is LearningOp.RemoveWords -> RsLearningOp.RemoveWords(op.words.map(::rsUserWord))
    is LearningOp.RestoreCorrection -> RsLearningOp.RestoreCorrection(op.texts)
    is LearningOp.VoiceAlways -> RsLearningOp.VoiceAlways(op.text, op.on)
    is LearningOp.RemoveItems -> RsLearningOp.RemoveItems(op.items.map(::rsListedItem))
    is LearningOp.ResetTableOrder -> RsLearningOp.ResetTableOrder(op.im)
    is BackupOp -> RsLearningOp.Backup(rsBackupOp(op))
}

private fun headOf(h: RsBackupHead) = BackupHead(h.time, h.day, h.installId, h.kind, h.version)

private fun whyOf(w: RsWhy) = Why(
    w.tier?.let(HabitRanker.Tier::valueOf), w.uses, w.code?.let(::codeOf), w.whole, w.remembered, w.long, w.demoted,
)

internal fun learningResultOf(r: RsLearningResult): LearningResult = when (r) {
    RsLearningResult.Unavailable -> LearningResult.Unavailable
    is RsLearningResult.Done -> LearningResult.Done(r.undo)
    is RsLearningResult.Menu -> r.menu.let { m ->
        LearningResult.Menu(m.text, WordKind.valueOf(m.kind), m.items.map(MenuItem::valueOf), m.why?.let(::whyOf), BlockScope.valueOf(m.scope))
    }
    is RsLearningResult.Text -> LearningResult.Text(r.text)
    RsLearningResult.Failed -> LearningResult.Failed
    is RsLearningResult.Cleared -> LearningResult.Cleared(r.count)
    is RsLearningResult.Overview -> r.overview.let { o ->
        LearningResult.Overview(o.mine, o.added, o.pinned, o.blocked, o.noPredict, o.habits, o.saving, o.demoted)
    }
    is RsLearningResult.Saving -> LearningResult.Saving(r.saving, r.rewrites, r.whole, r.refused)
    is RsLearningResult.Listed -> LearningResult.Listed(r.items.map(::listedItemOf))
    is RsLearningResult.Backup -> r.result.let { b ->
        BackupResult(
            b.ok, b.backups.map { BackupInfo(it.name, headOf(it.head), it.own, it.size) }, b.canRevert, b.head?.let(::headOf),
            b.own, b.bytes, b.error, b.pending, b.revertTime,
        )
    }
}

// ---- cards

internal fun rsCardReading(r: CardReading) = RsCardReading(r.syllable, r.tone)

private fun cardReadingOf(r: RsCardReading) = CardReading(r.syllable, r.tone)

private val strokes: Map<String, StrokeShape> = StrokeShape.entries.associateBy { it.code }

internal fun charCardOf(c: RsCharCard) = CharCard(
    c.text, c.readings.map { CharCard.Row(it.pinyin, it.zhuyin, it.examples, it.inWord) }, c.radical, c.strokes,
    c.parts?.map { CharCard.Part(it.text, it.pinyin) },
    c.strokeOrder?.map { requireNotNull(strokes[it]) { "a stroke $it" } },
)

private fun wordCardOf(w: RsWordCard) = WordCard(
    w.text, w.pinyin, w.zhuyin,
    w.rows.map { WordCard.Row(it.text, it.pinyin, it.zhuyin, it.radical, it.strokes, it.reading?.let(::cardReadingOf)) },
)

internal fun candidateCardOf(c: RsCandidateCard): CandidateCard = when (c) {
    is RsCandidateCard.Looked -> CandidateCard.Looked(charCardOf(c.card))
    is RsCandidateCard.Char -> CandidateCard.Char(c.line, charCardOf(c.card))
    is RsCandidateCard.Word -> CandidateCard.Word(c.line, wordCardOf(c.card))
    is RsCandidateCard.Line -> CandidateCard.Line(c.text, c.line)
}

// ---- tables

/** The roots are the table's own ([EngineSettings.tableMethodOf]), which the binding only says it has. */
internal fun tableKeyboardOf(k: RsTableKeyboard, roots: TableRoots?) = TableKeyboard(
    k.im, k.keys.mapTo(HashSet()) { it.char() }, k.lookingUp, KeyLabels.valueOf(k.labels), roots.takeIf { k.hasRoots }, k.lookUpKey,
)

internal fun tableKeysOf(keys: List<UShort>): Set<Char> = keys.mapTo(HashSet()) { it.char() }

// ---- the user's words

internal fun importedOf(i: RsImported) =
    Engines.Imported(i.added.toInt(), i.blocked.toInt(), i.unread.toInt(), i.learned.toInt(), i.imported.toInt())

internal fun batchOf(b: RsImportBatch) = ImportLayer.Batch(b.id, b.file, b.localDay, b.count, b.left)

internal fun rareGridOf(g: RsRareGrid) = RareGrid.of(
    g.chars.toIntArray(), g.levels, g.readingStart.map { it.toInt() }.toIntArray(), g.syllables.toIntArray(), g.tones.toByteArray(),
    g.unread.toIntArray(),
)

internal fun charSyllablesOf(v: List<RsCharSyllables>): Map<Int, IntArray> = v.associateTo(HashMap()) { it.char.toInt() to it.syllables.toIntArray() }

// ---- voice

/** The voice's characters' readings by character: the BMP's alone, as [VoiceHomophones] reads a char at a time. */
internal fun voiceCharsOf(v: List<RsCharSyllables>): Map<Char, IntArray> =
    v.filter { it.char <= Char.MAX_VALUE.code.toUInt() }.associateTo(HashMap()) { it.char.toInt().toChar() to it.syllables.toIntArray() }

internal fun homophonesOf(h: RsHomophones, chars: Map<Char, IntArray>) = VoiceHomophones.of(
    h.words.map { w -> VoiceHomophones.Word(w.text, w.readings.map { it.toIntArray() }, w.bonus) }, h.own.toSet(), chars::get,
    h.added.toInt(),
)

internal fun rsHomophones(h: VoiceHomophones) = RsHomophones(
    h.words.map { w -> RsVoiceWord(w.text, w.readings.map { it.toList() }, w.bonus) }, h.own.toList(), h.added.toUInt(),
)

internal fun rsAsk(a: VoiceEdits.Ask) = RsAsk(a.word, a.pinyin, a.heard, a.replaces, a.hint, a.cells.toList(), a.always, a.added)

internal fun askOf(a: RsAsk) = VoiceEdits.Ask(a.word, a.pinyin, a.heard, a.replaces, a.hint, a.cells.toSet(), a.always, a.added)

internal fun replyOf(r: RsReply) = VoiceEdits.Reply(r.open, r.ask?.let(::askOf))

private const val STANDARD = "standard"
private const val G14 = "g14"
private const val G18 = "g18"
private const val NINE_SP = "ninesp"
private const val ZHUYIN = "zhuyin"
private const val DACHEN = "dachen"
