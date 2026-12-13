/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.engine.glide.Glide
import org.fcitx.fcitx5.android.engine.glide.GlideLayout
import org.fcitx.fcitx5.android.engine.learn.control.BackupOp
import org.fcitx.fcitx5.android.engine.learn.control.BackupResult
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.learn.control.ListedItem
import org.fcitx.fcitx5.android.engine.reading.CandidateCard
import org.fcitx.fcitx5.android.engine.reading.CardReading
import org.fcitx.fcitx5.android.engine.reading.CharCard
import org.fcitx.fcitx5.android.engine.runtime.EngineDoors
import org.fcitx.fcitx5.android.engine.runtime.EngineEvent
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.Engines
import org.fcitx.fcitx5.android.engine.runtime.ImportLayer
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Choice
import org.fcitx.fcitx5.android.engine.session.Offer
import org.fcitx.fcitx5.android.engine.session.Snapshot
import org.fcitx.fcitx5.android.engine.table.TableKeyboard
import org.fcitx.fcitx5.android.engine.user.RareGrid
import org.fcitx.fcitx5.android.eval.EngineDump
import org.fcitx.fcitx5.android.eval.SessionDump
import org.fcitx.fcitx5.android.input.voice.VoiceEdits
import org.fcitx.fcitx5.android.input.voice.VoiceHomophones
import org.fcitx.fcitx5.android.engine.pinyin.Fuzzy
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.pinyin.Touch
import java.io.File
import java.io.Writer

/**
 * [Engines] as the UAT cases call it, every call that `EngineDump`'s script can say written as its line while the
 * case runs ([EngineScript]), so the Rust `Engines` can be driven through the same case (`:lib:ime-eval:uatRust`).
 */
class ScriptedEngines(val real: EngineDoors) {
    private val s get() = EngineScript

    var settings: EngineSettings
        get() = real.settings
        set(value) {
            s.settings(value)
            real.settings = value
        }

    var useHabits: Boolean
        get() = real.useHabits
        set(value) {
            s.line("@habits", on(value))
            real.useHabits = value
        }

    fun onEvent(im: String, event: Int, arg: Int, learning: Boolean = true, payload: Action? = null): Snapshot {
        if (!s.recording) return real.onEvent(im, event, arg, learning, payload)
        val glide = s.pendingGlide?.takeIf { it.second === payload && arg == Keyboard.GLIDE && event == EngineEvent.CHAR }
        val ink = s.pendingInk?.takeIf { it === payload && arg == Keyboard.INK && event == EngineEvent.CHAR }
        s.pendingGlide = null
        s.pendingInk = null
        val line = when {
            glide != null && learning -> glide.first
            ink != null && learning -> "i\t$im\t1\t" + EngineScript.ink(ink).joinToString("\t")
            else -> EngineScript.payload(payload)?.let { p -> listOf("e", im, event, arg, if (learning) "1" else "0").plus(p).joinToString("\t") }
        }
        if (line == null) {
            s.stop("payload ${payload?.javaClass?.simpleName}")
            return real.onEvent(im, event, arg, learning, payload)
        }
        if (ink != null) s.inkTaken = ink
        s.line(line)
        val snapshot = real.onEvent(im, event, arg, learning, payload)
        s.live {
            if (glide != null) it.append("Q\t").append(glide.third).append('\n')
            SessionDump.write(snapshot, it)
        }
        return snapshot
    }

    fun candidates(im: String, from: Int, count: Int): List<Choice> {
        s.line("?cand", im, from, count)
        return real.candidates(im, from, count).also { list ->
            s.live { out -> list.forEach { out.append("Q\t${esc(it.text)}\t${esc(it.hint)}\t${it.readings.joinToString(",", transform = ::esc)}\n") } }
        }
    }

    fun offers(im: String, index: Int): Set<Offer> {
        s.line("?offers", im, index)
        return real.offers(im, index).also { o -> s.live { it.append("Q\t${o.sortedBy { x -> x.bit }.joinToString(",") { x -> x.name }}\n") } }
    }

    fun context(
        im: String,
        before: String,
        learning: Boolean = true,
        cleared: Boolean = false,
        started: Boolean = false,
        after: String? = null,
        selected: Boolean = false,
        said: Boolean = false,
    ): Boolean {
        val flags = (if (cleared) "c" else "") + (if (started) "s" else "") + (if (selected) "x" else "") + (if (said) "y" else "")
        s.line("@context", im, on(learning), esc(before), flags.ifEmpty { "-" }, after?.let(::esc) ?: "-")
        return real.context(im, before, learning, cleared, started, after, selected, said).also { o -> s.live { it.append("Q\t${b(o)}\n") } }
    }

    fun learning(
        im: String?,
        op: LearningOp,
        shown: (String) -> String = { it },
        act: ((event: Int, index: Int, text: String) -> Boolean)? = null,
    ): LearningResult {
        s.learningOp(im, op, real)
        // the events the op has the host send are its own: the dump's op sends them itself
        s.quiet++
        val result = try {
            if (act == null) real.learning(im, op, shown) else real.learning(im, op, shown, act)
        } finally {
            s.quiet--
        }
        s.learned(op, result)
        return result
    }

    fun addWord(text: String, pinyin: String): Boolean {
        s.line("@addword", text, pinyin)
        return real.addWord(text, pinyin)
    }

    fun blockWord(text: String, pinyin: String): Boolean {
        s.line("@blockword", text, pinyin)
        return real.blockWord(text, pinyin)
    }

    fun userWords(): List<UserWord> = real.userWords()

    fun userWords(kind: UserWord.Kind): List<UserWord> {
        s.line("?words", kind.name)
        return real.userWords(kind)
    }

    fun userWordCounts(): Map<UserWord.Kind, Int> {
        s.line("?counts")
        return real.userWordCounts()
    }

    fun removeWords(words: Collection<UserWord>) {
        s.removeWords("@removewords", words.toList(), real)
        real.removeWords(words)
    }

    fun importWords(lines: Sequence<String>, file: String = ""): Engines.Imported {
        val all = lines.toList()
        s.line("@import", esc(file), *all.map(::esc).toTypedArray())
        return real.importWords(all.asSequence(), file)
    }

    fun importBatches(): List<ImportLayer.Batch> {
        s.line("?batches")
        return real.importBatches()
    }

    fun importedWords(batch: Int? = null): List<ImportLayer.Word> {
        s.line("?imported", batch?.toString() ?: "-")
        return real.importedWords(batch)
    }

    fun dropImport(batch: Int): Int? {
        s.line("@dropimport", batch)
        return real.dropImport(batch)
    }

    fun restoreImport(batch: Int): Boolean {
        s.line("@restoreimport", batch)
        return real.restoreImport(batch)
    }

    fun exportWords(): List<String> {
        s.line("?export")
        return real.exportWords()
    }

    fun englishWords(): List<UserWord> {
        s.line("?english")
        return real.englishWords()
    }

    fun addEnglishWord(text: String): Boolean {
        s.line("@addenglish", esc(text))
        return real.addEnglishWord(text)
    }

    fun forgetEnglishWords(texts: Collection<String>) {
        s.line("@forgetenglish", *texts.map(::esc).toTypedArray())
        real.forgetEnglishWords(texts)
    }

    fun restoreEnglishCorrection(texts: Collection<String>) {
        s.line("@restorecorrection", *texts.map(::esc).toTypedArray())
        real.restoreEnglishCorrection(texts)
    }

    fun pinyinOf(text: String): String? {
        s.line("?pinyinof", esc(text))
        return real.pinyinOf(text)
    }

    fun pinyinsOf(texts: Collection<String>): Map<String, String?> {
        s.line("?pinyinof", *texts.map(::esc).toTypedArray())
        return real.pinyinsOf(texts)
    }

    fun sameCodes(texts: Collection<String>, ims: Collection<String>): Map<String, List<Pair<String, String>>> {
        s.line("?samecodes", ims.joinToString(","), *texts.map(::esc).toTypedArray())
        return real.sameCodes(texts, ims)
    }

    fun tableKeys(im: String): Set<Char> {
        s.line("?tablekeys", im)
        return real.tableKeys(im)
    }

    fun tableKeyboard(im: String): TableKeyboard? {
        s.line("?tablekeyboard", im)
        return real.tableKeyboard(im)
    }

    fun rareHeld(texts: Collection<String>, keep: Boolean = false): Set<String> {
        if (keep) s.stop("rareHeld keep") else s.line("?rareheld", *texts.map(::esc).toTypedArray())
        return real.rareHeld(texts, keep)
    }

    fun withheld(text: String): Boolean {
        s.line("?withheld", esc(text))
        return real.withheld(text).also { w -> s.live { it.append("Q\t${if (w) "1" else "0"}\n") } }
    }

    fun rareGrid(): RareGrid? {
        s.line("?raregrid")
        return real.rareGrid()
    }

    fun card(im: String, index: Int, text: String, paged: Boolean = false, shown: (String) -> String = AS_IS): CandidateCard? {
        if (shown !== AS_IS || text in setOf("*", "+")) s.stop("card shown converted") else s.line("?card", im, index, esc(text), if (paged) "1" else "0")
        return real.card(im, index, text, paged, shown)
    }

    fun charCardOf(char: String, reading: CardReading?): CharCard? {
        when {
            reading == null -> s.line("?charcard", esc(char))
            reading.syllable < 0 -> s.stop("charCardOf an unknown syllable")
            else -> s.line("?charcard", esc(char), Syllables.spelling(reading.syllable) + (reading.tone ?: "?"))
        }
        return real.charCardOf(char, reading)
    }

    fun voiceHomophones(words: List<UserWord>): VoiceHomophones = real.voiceHomophones(words)

    fun voicePick(homophones: VoiceHomophones, text: String, before: String, blocked: List<String>): String =
        real.voicePick(homophones, text, before, blocked)

    fun voiceAlike(text: String): List<String> {
        s.line("?voicealike", esc(text))
        return real.voiceAlike(text)
    }

    fun voiceSaid(text: String, before: String?, hinted: Boolean) {
        s.line("@voicesaid", esc(text), before?.let(::esc) ?: "-", b(hinted))
        real.voiceSaid(text, before, hinted)
    }

    fun voiceStretches(texts: List<String>) {
        s.line("@voicestretches", *texts.map(::esc).toTypedArray())
        real.voiceStretches(texts)
    }

    fun voiceEditsEnd() {
        s.line("@voiceend")
        real.voiceEditsEnd()
    }

    fun voicePutIn(text: String): VoiceEdits.Reply {
        if ('^' in text) s.stop("voicePutIn ^") else s.line("?voiceputin", esc(text))
        return real.voicePutIn(text)
    }

    fun voiceConfirm(before: String?, after: String?): VoiceEdits.Ask? {
        if ('^' in before.orEmpty() + after.orEmpty()) s.stop("voiceConfirm ^") else s.line("?voiceconfirm", before?.let(::esc) ?: "-", after?.let(::esc) ?: "-")
        return real.voiceConfirm(before, after).also { if (it != null) s.ask = it }
    }

    fun voiceRemember(ask: VoiceEdits.Ask): Boolean {
        if (ask !== s.ask) s.stop("voiceRemember of an older ask") else s.line("@voiceremember")
        return real.voiceRemember(ask)
    }

    fun voiceForget(ask: VoiceEdits.Ask) {
        if (ask !== s.ask) s.stop("voiceForget of an older ask") else s.line("@voiceforget")
        real.voiceForget(ask)
    }

    fun make(im: String) {
        s.line("@make", im)
        real.make(im)
    }

    val inkEnded: Int
        get() {
            s.line("?inkended")
            return real.inkEnded
        }

    /** A shown ink is written with the event that carries it (`i im 1`); one held, as `i im 0`. */
    fun ink(ink: Action.Ink, shown: Boolean, im: String) {
        if (shown) s.pendingInk = ink else s.line("i", im, "0", *EngineScript.ink(ink).toTypedArray())
        real.ink(ink, shown, im)
    }

    fun inkSent(ink: Action.Ink, im: String) {
        if (ink !== s.inkTaken) s.stop("inkSent apart from its key")
        s.inkTaken = null
        real.inkSent(ink, im)
    }

    /** [glide] read; written with the event that carries what it read (`g`), [layout] the dump's name for its keys. */
    fun glide(im: String, glide: Glide, layout: String?): Action.Glide? {
        val read = real.glide(im, glide)
        if (read == null || layout == null) {
            s.stop(if (read == null) "a glide not read" else "a glide's keys")
        } else {
            val readings = read.readings?.joinToString(";") { "${esc(it.keys)}|${esc(it.word)}|${it.score.toRawBits()}|${esc(it.pinyin)}" } ?: "-"
            s.pendingGlide = Triple("g\t$im\t${glide.path.joinToString(",")}\t$layout\t${b(glide.shift)}\t${b(glide.capsLock)}", read, readings)
        }
        return read
    }

    /** [UatEngines]' additions read again: their texts and merged dictionary written first. */
    fun reload() {
        val merged = UatEngines.dictionaryFile
        if (UatEngines.dictionary !== UatEngines.NO_DICTIONARY && merged == null) {
            s.stop("reload with a dictionary not in a file")
        } else {
            s.additions(UatEngines.phrases, UatEngines.commonWords, UatEngines.rareChars)
            s.dictionary(merged, UatEngines.indexes != null)
            s.line("@reload")
        }
        real.reload()
    }

    fun close() = real.close()

    private companion object {
        // the text as the app shows it, unconverted: what the dump's `?card` reads
        val AS_IS: (String) -> String = { it }

        fun on(v: Boolean) = if (v) "on" else "off"

        fun b(v: Boolean) = if (v) "1" else "0"

        fun esc(t: String) = SessionDump.esc(t)
    }
}

/**
 * The current UAT case's script in `EngineDump`'s lines (`<case>.script`), and the Kotlin engine's answers as the case
 * saw them (`<case>.live`, `~` where not kept), under `uat.record`; nothing without it. A call the script cannot say
 * ends the case's script there ([stop]): what came before still replays.
 */
object EngineScript {
    private val dir: File? = System.getProperty("uat.record")?.let(::File)?.also { d ->
        d.deleteRecursively()
        d.mkdirs()
        Runtime.getRuntime().addShutdownHook(Thread { finish() })
    }

    private var case: String? = null
    private var file: String? = null
    private var script: Writer? = null
    private var live: Writer? = null
    private val names = HashMap<String, Int>()

    /** Not while an op runs its own events, nor once stopped. */
    val recording: Boolean get() = script != null && quiet == 0

    var quiet = 0

    // the script's own state, as the dump keeps it
    private var settings = EngineDump.SETTINGS
    private var at = 0L
    private var uptime = 0L
    private var zone = 0
    private var lastUndo = 0L
    private var added = Triple("", "", "")
    private val slots = ArrayList<ByteArray>()
    private var kept: List<String> = emptyList()
    private var listed: Pair<LearningOp.Listed, List<ListedItem>>? = null
    var ask: VoiceEdits.Ask? = null
    var pendingGlide: Triple<String, Action.Glide, String>? = null
    var pendingInk: Action.Ink? = null
    var inkTaken: Action.Ink? = null

    /** The engines made anew (`pm clear`), with [baseline] and the install's id [install], for the test running now. */
    fun fresh(baseline: EngineSettings, install: Long) {
        dir ?: return
        val name = testName()
        if (name != case) {
            finish()
            val n = names.merge(name, 1, Int::plus)!!
            val file = if (n == 1) name else "$name-$n"
            case = name
            this.file = file
            script = File(dir, "$file.script").bufferedWriter()
            live = File(dir, "$file.live").bufferedWriter()
            settings = EngineDump.SETTINGS
            at = DUMP_AT
            uptime = 0L
            zone = DUMP_ZONE
            lastUndo = 0L
            slots.clear()
            added = Triple("", "", "")
            merged = null
            indexed = false
        }
        kept = emptyList()
        listed = null
        ask = null
        pendingGlide = null
        pendingInk = null
        inkTaken = null
        settingLines(baseline)
        additions("", "", "")
        line("@userdir", install)
    }

    /** The additions' texts as the engine is to read them next: those changed written. */
    fun additions(phrases: String, common: String, rare: String) {
        if (phrases != added.first) line("@phrases", SessionDump.esc(phrases))
        if (common != added.second) line("@commonwords", SessionDump.esc(common))
        if (rare != added.third) line("@rarechars", SessionDump.esc(rare))
        if (recording) added = Triple(phrases, common, rare)
    }

    /** The app restarted on the same files. */
    fun reopen() = line("@reopen")

    private var merged: File? = null
    private var indexed = false
    private var copies = 0

    /** The additions' merged dictionary [dict], copied beside the script as it is now, and whether tables index it. */
    fun dictionary(dict: File?, indexes: Boolean) {
        if (!recording) return
        if (dict != merged) {
            val copy = dict?.let { File(dir, "$file.merged-${copies++}.ymd").also { c -> it.copyTo(c, overwrite = true) } }
            line("@dictionary", copy?.absolutePath ?: "-")
            merged = dict
        }
        if (indexes != indexed) line("@indexes", if (indexes) "on" else "off")
        indexed = indexes
    }

    /** [value] handed over: each setting changed, then `@settings`. */
    fun settings(value: EngineSettings) {
        if (!recording) return
        settingLines(value)
        line("@settings")
    }

    private fun settingLines(value: EngineSettings) {
        if (!recording) return
        val lines = settingsLines(settings, value)
        if (lines == null) return stop("settings")
        lines.forEach { line(it) }
        settings = value
    }

    fun line(vararg fields: Any?) {
        if (!recording) return
        clock()
        val text = fields.joinToString("\t")
        script!!.append(text).append('\n')
        live!!.append(text).append('\n')
        liveOpen = true
    }

    private var liveOpen = false

    /** The live answer to the line just written. */
    fun live(write: (Appendable) -> Unit) {
        if (!recording || !liveOpen) return
        live!!.append("~kept\n")
        write(live!!)
        liveOpen = false
    }

    /** The script ends here: [reason] the call it cannot say. */
    fun stop(reason: String) {
        if (script == null || quiet > 0) return
        File(dir, "$file.stopped").writeText(reason + "\n")
        finish(keepCase = true)
    }

    private fun finish(keepCase: Boolean = false) {
        script?.close()
        live?.close()
        script = null
        live = null
        if (!keepCase) case = null
    }

    // the learning clock, its zone and the sessions' clock as the live engine reads them now
    private fun clock() {
        val c = UatEngines.Clock
        val now = c.now()
        val offset = c.offset(now)
        val up = c.uptimeMillis()
        val w = script!!
        val l = live!!
        fun emit(t: String) {
            w.append(t).append('\n')
            l.append(t).append('\n')
        }
        if (offset != zone) {
            zone = offset
            emit("@zone\t$offset")
        }
        if (now != at) {
            at = now
            emit("@at\t$now")
        }
        if (up != uptime) {
            uptime = up
            emit("@uptime\t$up")
        }
    }

    /** The management door's [op] as the dump's `!` line, or the script stopped. */
    @Suppress("CyclomaticComplexMethod")
    fun learningOp(im: String?, op: LearningOp, real: EngineDoors) {
        if (!recording) return
        val target = im ?: "-"
        fun cand(o: LearningOp.OnCandidate): List<Any> = listOf(name(o), target, o.index, SessionDump.esc(o.text))
        val fields: List<Any>? = when (op) {
            is LearningOp.OnCandidate -> cand(op).let { listOf("!" + it[0]) + it.drop(1) }
            is LearningOp.OnPage -> listOf("!page") + cand(op.op)
            is LearningOp.Undo -> if (op.token == lastUndo) listOf("!undo", target) else null
            is LearningOp.UseHabits -> listOf("!habits", if (op.on) "on" else "off")
            is LearningOp.ClearRecent -> listOf("!clearrecent", op.span.name)
            is LearningOp.ClearLearned -> listOf("!clearlearned", if (op.all) "1" else "0")
            LearningOp.Overview -> listOf("!overview")
            LearningOp.Saving -> listOf("!saving")
            is LearningOp.ListItems -> listOf("!list", op.what.name)
            is LearningOp.RemoveItems -> listed?.takeIf { it.second == op.items }?.let { listOf("!removeitems", it.first.name) }
            is LearningOp.VoiceAlways -> listOf("!voicealways", SessionDump.esc(op.text), if (op.on) "on" else "off")
            is LearningOp.RemoveWords -> removeWords(op.words, real)?.let { listOf("!removewords") + it }
            is LearningOp.ResetTableOrder -> listOf("!resettableorder", op.im)
            is BackupOp -> backup(op)
            else -> null
        }
        if (fields == null) stop("learning ${op.javaClass.simpleName}") else line(*fields.toTypedArray())
    }

    private fun name(o: LearningOp.OnCandidate) = when (o) {
        is LearningOp.Menu -> "menu"
        is LearningOp.Delete -> "delete"
        is LearningOp.Block -> "block"
        is LearningOp.Pin -> "pin"
        is LearningOp.Unpin -> "unpin"
        is LearningOp.Demote -> if (o.on) "demote" else "undemote"
        is LearningOp.NoPredict -> "nopredict"
        is LearningOp.Report -> "report"
    }

    /** `[tag] KIND i,i|all`, [words] by place in their kind's list now; the script stopped if they are not one kind's. */
    fun removeWords(tag: String, words: List<UserWord>, real: EngineDoors) {
        if (!recording) return
        val fields = removeWords(words, real) ?: return stop("removing words of several kinds")
        line(tag, *fields.toTypedArray())
    }

    private fun removeWords(words: List<UserWord>, real: EngineDoors): List<Any>? {
        val kind = words.map { it.kind }.distinct().singleOrNull() ?: return null
        val all = real.userWords(kind)
        val at = words.map { w -> all.indexOfFirst { it.text == w.text && it.pinyin == w.pinyin } }
        if (at.any { it < 0 }) return null
        return listOf(kind.name, if (at == all.indices.toList()) "all" else at.joinToString(","))
    }

    private fun backup(op: BackupOp): List<Any>? = when (op) {
        BackupOp.Kept -> listOf("!backup", "KEPT")
        is BackupOp.Delete -> kept.indexOf(op.name).takeIf { it >= 0 }?.let { listOf("!backup", "DELETE", it) }
        is BackupOp.Peek -> slots.indexOfFirst { it.contentEquals(op.bytes) }.takeIf { it >= 0 }?.let { listOf("!backup", "PEEK", it) }
        is BackupOp.Restore -> slots.indexOfFirst { it.contentEquals(op.bytes) }.takeIf { it >= 0 }?.let { listOf("!backup", "RESTORE", it) }
        is BackupOp.RestoreKept -> kept.indexOf(op.name).takeIf { it >= 0 }?.let { listOf("!backup", "RESTORE_KEPT", it) }
        BackupOp.Revert -> listOf("!backup", "REVERT")
        BackupOp.Copy -> listOf("!backup", "COPY")
        is BackupOp.SetAuto -> listOf("!backup", "AUTO", if (op.on) "on" else "off")
    }

    /** What the dump keeps of an op's answer for the next lines: the undo, backups' bytes and names, a list. */
    fun learned(op: LearningOp, result: LearningResult) {
        if (result is LearningResult.Done && result.undo != 0L) lastUndo = result.undo
        if (result is BackupResult) {
            result.bytes?.let { slots += it }
            if (result.backups.isNotEmpty()) kept = result.backups.map { it.name }
        }
        if (op is LearningOp.ListItems && result is LearningResult.Listed) listed = op.what to result.items
    }

    /** An event's payload as the dump's action fields; null if it has none for it, empty for no payload. */
    fun payload(p: Action?): List<Any>? = when (p) {
        null -> emptyList()
        is Action.Key -> touch(p.touch)?.let { t -> listOf("key", SessionDump.esc(p.char.toString()), b(p.glided), if (p.at.isNaN()) "-" else p.at, t, b(p.capsLock)) }
        is Action.Ink -> listOf("ink") + ink(p)
        is Action.Remember -> listOf("remember", p.id, p.index, SessionDump.esc(p.before))
        is Action.Unremember -> listOf("unremember", SessionDump.esc(p.text), SessionDump.esc(p.code))
        is Action.Shown -> listOf("showntext", SessionDump.esc(p.text))
        else -> null
    }

    // a touch as the dump reads it back, `-` for none; null where its text loses something (a stacked neighbour)
    private fun touch(t: Touch?): String? = if (t == null) "-" else t.text().takeIf { Touch.parse(it) == t }

    fun ink(p: Action.Ink): List<Any> =
        listOf<Any>(p.piece) + p.reading?.let { r -> r.texts.indices.flatMap { listOf(SessionDump.esc(r.texts[it]), r.scores[it]) } }.orEmpty()

    /** [glide]'s keys as the dump names them: `@` QWERTY's, `#` the nine keys'; null for others. */
    fun layout(layout: GlideLayout): String? = when {
        layout === GlideLayout.QWERTY -> "@"
        same(layout, GlideLayout.nineKeys()) -> "#"
        else -> null
    }

    private fun same(a: GlideLayout, b: GlideLayout) = ('a'..'z').all { c ->
        runCatching { a.centre(c) }.getOrNull() == runCatching { b.centre(c) }.getOrNull()
    }

    /** The lines that set [to] where the dump's settings are [from]; null if one cannot be said. */
    @Suppress("CyclomaticComplexMethod", "ComplexCondition")
    fun settingsLines(from: EngineSettings, to: EngineSettings): List<String>? {
        val lines = ArrayList<String>()
        fun put(name: String, a: Any?, b: Any?, text: String) {
            if (a != b) lines += "@$name\t$text"
        }
        fun flag(v: Boolean) = if (v) "on" else "off"
        put("shuangpin", from.shuangpin, to.shuangpin, to.shuangpin)
        put("keysshown", from.shuangpinKeysShown, to.shuangpinKeysShown, flag(to.shuangpinKeysShown))
        put("fuzzy", from.fuzzy, to.fuzzy, Fuzzy.entries.filter { it in to.fuzzy }.joinToString(",").ifEmpty { "-" })
        put("typos", from.typos, to.typos, flag(to.typos))
        put("prediction", from.prediction, to.prediction, flag(to.prediction))
        put("spacepicks", from.spacePicksPrediction, to.spacePicksPrediction, flag(to.spacePicksPrediction))
        put("emoji", from.emoji, to.emoji, flag(to.emoji))
        put("chaizi", from.chaizi, to.chaizi, flag(to.chaizi))
        put("builtins", from.builtInPhrases, to.builtInPhrases, flag(to.builtInPhrases))
        put("page", from.pageSize, to.pageSize, to.pageSize.toString())
        put("model", from.modelLevel, to.modelLevel, to.modelLevel.name)
        put("latin", from.latinWords, to.latinWords, flag(to.latinWords))
        if (from.nineKeys != to.nineKeys) {
            if (to.nineKeys.isGrouped) return null
            lines += "@nine\t" + if (to.nineKeys.isStandard) "-" else "nine:" + to.nineKeys.serialize()
        }
        if (from.ownKeys != to.ownKeys) {
            val own = to.ownKeys
            if (own != null && own.any { ',' in it || '_' in it || it.isEmpty() }) return null
            lines += "@own\t" + (own?.joinToString(",") { it.replace(' ', '_') } ?: "-")
        }
        put("englishsuggest", from.englishSuggest, to.englishSuggest, flag(to.englishSuggest))
        put("autospace", from.englishAutoSpace, to.englishAutoSpace, flag(to.englishAutoSpace))
        put("reading", from.candidateReading, to.candidateReading, to.candidateReading.name)
        put("singles", from.strokeSingles, to.strokeSingles, to.strokeSingles.toString())
        put("abbrev", from.abbreviations, to.abbreviations, flag(to.abbreviations))
        put("unpairedslips", from.shuangpinUnpairedSlips, to.shuangpinUnpairedSlips, flag(to.shuangpinUnpairedSlips))
        put("wubi98", from.wubi98, to.wubi98, flag(to.wubi98))
        if (from.tables != to.tables) {
            lines += "@table\t-"
            for ((group, t) in to.tables) {
                val kv = listOfNotNull(
                    t.autoSelect?.let { "auto=${b(it)}" }, t.hint?.let { "hint=${b(it)}" }, t.orderByUse?.let { "order=${b(it)}" },
                    t.keyLabels?.let { "labels=${it.key}" }, t.offerWords?.let { "offer=${b(it)}" }, t.topOnNext?.let { "top=${b(it)}" },
                )
                lines += "@table\t$group:" + kv.joinToString(",")
            }
        }
        // what the lines say, read back as the dump reads them, is [to]
        val read = lines.fold(from) { s, l -> l.split('\t').let { f -> if (f[0] == "@model") s.copy(modelLevel = org.fcitx.fcitx5.android.engine.runtime.ModelLevel.valueOf(f[1])) else EngineDump.setting(s, f[0].substring(1), f[1]) } }
        return lines.takeIf { read == to }
    }

    private fun b(v: Boolean) = if (v) "1" else "0"

    // the @Test method on the stack: the case a fresh engine is made for
    private fun testName(): String {
        for (frame in Thread.currentThread().stackTrace) {
            val cls = runCatching { Class.forName(frame.className) }.getOrNull() ?: continue
            val test = cls.declaredMethods.any { it.name == frame.methodName && it.isAnnotationPresent(org.junit.Test::class.java) }
            if (test) return "${cls.simpleName}.${frame.methodName}"
        }
        return "unnamed"
    }

    private const val DUMP_AT = 1_765_000_000_000L
    private const val DUMP_ZONE = 8 * 3_600_000
}
