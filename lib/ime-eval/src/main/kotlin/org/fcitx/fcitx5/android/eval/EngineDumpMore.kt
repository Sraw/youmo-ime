/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.learn.backup.BackupHead
import org.fcitx.fcitx5.android.engine.learn.backup.RestoreStash
import org.fcitx.fcitx5.android.engine.learn.control.BackupOp
import org.fcitx.fcitx5.android.engine.learn.control.BackupResult
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.platform.jvm.JvmFile
import org.fcitx.fcitx5.android.engine.platform.Blobs
import org.fcitx.fcitx5.android.engine.platform.jvm.JvmFiles
import org.fcitx.fcitx5.android.engine.user.DictionaryFile
import org.fcitx.fcitx5.android.engine.reading.CandidateCard
import org.fcitx.fcitx5.android.engine.runtime.Engines
import org.fcitx.fcitx5.android.engine.runtime.ModelLevel
import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.fcitx.fcitx5.android.input.voice.VoiceEdits
import org.fcitx.fcitx5.android.input.voice.VoiceHomophones
import org.fcitx.fcitx5.android.input.voice.VoiceRerank
import java.io.File
import java.nio.file.Files

/**
 * [EngineDump]'s lines beyond typing (the Rust `runtime/dump_more.rs` reads the same): the user's words, imports,
 * English's list, 生僻字屏蔽, the dictionary's readings, backups and restore stashes.
 *
 * `@userdir id` remakes the engine over a fresh user directory with an install file holding `id`; `@reopen` remakes it
 * over the same (restore stashes taken in); `@rare choice|-` remakes it with 生僻字屏蔽's choice; `@model
 * LOW|MEDIUM|HIGH` is a setting; `@stash time` leaves the last `!backup COPY` as a settings restore's stash;
 * `@phrases text`, `@commonwords text` and `@rarechars text` set the additions' texts (custom phrases, common words,
 * 生僻字屏蔽's choice) without a remake, `@dictionary path|-` their merged dictionary (a path, or relative: one of the files) and `@dictionaries text` which
 * dictionaries it holds, `@indexes on|off` whether tables index it; `@reload` has the engine read them again ([Engines.reload]); `@removewords
 * KIND i,i|all` and `@restorecorrection text...` call [Engines.removeWords] and [Engines.restoreEnglishCorrection], as
 * `!removewords` and `!restorecorrection` make the ops;
 * `@slotexport` keeps the export's lines as a slot; `@import file line...` answers `Q added blocked unread learned
 * imported`; `@addenglish text` `Q 1|0`; `@forgetenglish text...`; `@dropimport batch` `Q count|-`; `@restoreimport
 * batch` `Q 1|0`. `?pinyinof`, `?bounds`, `?logprobs` (float bits), `?charsyl`, `?charreading` take texts and answer
 * a `Q` line each; `?rareheld text...` answers `Q` with those held; `?card im i text|*|+ [1]` the card of the candidate at i (`*`
 * the engine's text there, `+` that as [shown] has it and the card asked through it; `1` i on the page shown): `Q -`, `Q Looked` or `Q Char line` then a
 * character card's lines, `Q Word line` then a word card's (as [ReadingDump] writes them), `Q Line text line`;
 * `?charcard char [reading]` a character card's lines (reading as `hang2`, `chun?`); `?raregrid`, `?english`, `?export`, `?batches`,
 * `?imported batch|-`; `?samecodes im,im text...` a `Q text im:word,...` line per text cut short; `?tablekeys im`
 * the codes read, `?tablekeyboard im` `Q codes lookingUp labels roots lookUpKey` or `-`. `!removewords KIND i,i|all`, `!restorecorrection text...`, `!resettableorder im`, `!backup
 * KEPT|DELETE i|PEEK slot|RESTORE slot|RESTORE_KEPT i|REVERT|COPY|AUTO on|off`: a backup answers `L Backup ok
 * canRevert own bytes error`, its head `H`, each backup kept `B`.
 *
 * Voice (`-` for a text not read; `^` in `?voiceputin` and `?voiceconfirm`: the last commit an event answered):
 * `@voicesaid text before|- hinted`; `@voicestretches text...`; `@voiceend`; `?voiceputin text` answers `Q open` and
 * the ask; `?voiceconfirm before|- after|-` the ask or `Q -`, kept for `@voiceremember` (`Q 1|0`) and
 * `@voiceforget`; an ask is `A word pinyin heard replaces|- hint always added`. `?voicecands text` each place one
 * of the user's words may go in, `Q from to word readings bonus` (as voice's homophones read them); `?voicepick
 * before text blocked...` the text with them put in; `?voicererank before text score...` the n-best reranked:
 * `Q text logProb` for each candidate, then `Q best picked` (picked: with the user's words put in); `?voicealike
 * text...` `Q text alike...`. `?homophones` the homophones' words as `?voicecands` reads them, then `Q own words added`,
 * kept: `?keptpick before text blocked...` picks with them, made by the engine then.
 */
internal class EngineDumpMore(private val host: Host) {

    interface Host {
        val engines: Engines

        /** Remakes the engine over [userDir] with [install] and [additions] as read then; null: in memory. */
        fun remake(userDir: File?, install: File?, additions: () -> Engines.Additions)

        fun line(tag: String, fields: List<Any?>)

        fun answer(r: LearningResult)

        /** The dump's files, a relative `@dictionary` among them. */
        val blobs: Blobs
    }

    private var root: File? = null
    private var rare = ""

    // `@phrases` and `@commonwords`: the additions' texts, read when the engine is remade or reloads
    private var phrases = ""
    private var common = ""

    /** The additions as these lines set them, read by the engine at need. */
    val additions: () -> Engines.Additions = {
        Engines.Additions(
            phrases, dictionaries, dictionary = { dictionary?.let(::merged) }, indexes = indexes?.let(::JvmFiles),
            commonWords = common, rareChars = rare,
        )
    }

    // `@dictionary`: the merged file the additions name, a path or one of the files; `@dictionaries`: which they are
    private var dictionary: String? = null
    private var dictionaries = ""

    // `@indexes on`: where tables keep their indexes of it
    private var indexes: File? = null

    private fun merged(path: String) =
        if (File(path).isAbsolute) DictionaryFile.open(JvmFile(File(path))) else DictionaryFile.of(host.blobs.load(path))
    private val slots = ArrayList<ByteArray>()
    private var kept: List<String> = emptyList()

    private fun q(vararg fields: Any?) = host.line("Q", fields.toList())

    private fun esc(s: String) = SessionDump.esc(s)

    private fun texts(f: List<String>) = f.drop(1).map(SessionDump::unesc)

    private fun b(v: Boolean) = if (v) "1" else "0"

    private val userDir get() = root?.resolve("user")

    private val install get() = root?.resolve("install")

    /** A setting-line answered here; false if not one of these. */
    fun set(name: String, f: List<String>): Boolean {
        val act = sets[name] ?: return false
        act(host.engines, f)
        return true
    }

    private val sets: Map<String, (Engines, List<String>) -> Unit> = mapOf(
        "userdir" to { _, f ->
            val before = root
            root = Files.createTempDirectory("engine-dump").toFile()
            install!!.writeText(f[1])
            host.remake(userDir, install, additions)
            before?.deleteRecursively()
        },
        "reopen" to { _, _ -> host.remake(userDir, install, additions) },
        "rare" to { _, f ->
            rare = if (f[1] == "-") "" else SessionDump.unesc(f[1])
            host.remake(userDir, install, additions)
        },
        "phrases" to { _, f -> phrases = SessionDump.unesc(f[1]) },
        "commonwords" to { _, f -> common = SessionDump.unesc(f[1]) },
        "dictionary" to { _, f -> dictionary = f[1].takeIf { it != "-" } },
        "dictionaries" to { _, f -> dictionaries = f.getOrElse(1) { "" } },
        "indexes" to { _, f -> indexes = if (f[1] == "on") Files.createTempDirectory("dump-indexes").toFile() else null },
        "rarechars" to { _, f -> rare = SessionDump.unesc(f[1]) },
        "reload" to { e, _ -> e.reload() },
        "removewords" to { e, f -> e.removeWords(listed(f)) },
        "restorecorrection" to { e, f -> e.restoreEnglishCorrection(texts(f)) },
        "stash" to { _, f ->
            check(slots.isNotEmpty()) { "@stash before any backup" }
            val dir = userDir!!.resolve(RestoreStash.DIR).resolve(f[1])
            dir.mkdirs()
            dir.resolve(RestoreStash.BACKUP).writeBytes(slots.last())
        },
        "slotexport" to { e, _ -> slots += e.exportWords().joinToString("\n").toByteArray() },
        "import" to { e, f ->
            e.importWords(f.drop(2).map(SessionDump::unesc).asSequence(), SessionDump.unesc(f[1])).let {
                q(it.added, it.blocked, it.unread, it.learned, it.imported)
            }
        },
        "addenglish" to { e, f -> q(b(e.addEnglishWord(SessionDump.unesc(f[1])))) },
        "forgetenglish" to { e, f -> e.forgetEnglishWords(texts(f)) },
        "dropimport" to { e, f -> q(e.dropImport(f[1].toInt()) ?: "-") },
        "restoreimport" to { e, f -> q(b(e.restoreImport(f[1].toInt()))) },
        "voicesaid" to { e, f -> e.voiceSaid(SessionDump.unesc(f[1]), read(f[2]), f[3] == "1") },
        "voicestretches" to { e, f -> e.voiceStretches(texts(f)) },
        "voiceend" to { e, _ -> e.voiceEditsEnd() },
        "voiceremember" to { e, _ -> q(b(e.voiceRemember(ask!!))) },
        "voiceforget" to { e, _ -> e.voiceForget(ask!!) },
    )

    /** The user directories `@userdir` made, removed. */
    fun clean() {
        root?.deleteRecursively()
        root = null
    }

    /** `@model`, as [EngineDump]'s settings take it. */
    fun model(name: String) = ModelLevel.valueOf(name)

    fun ask(f: List<String>): Boolean {
        val act = asks[f[0]] ?: return false
        act(host.engines, f)
        return true
    }

    private val asks: Map<String, (Engines, List<String>) -> Unit> = mapOf(
        "?pinyinof" to { e, f -> texts(f).let { t -> e.pinyinsOf(t).let { m -> t.forEach { q(esc(it), m[it]?.let(::esc) ?: "-") } } } },
        "?bounds" to { e, f -> texts(f).let { t -> e.wordBoundaries(t).let { m -> t.forEach { q(esc(it), m.getValue(it).joinToString(",")) } } } },
        "?logprobs" to { e, f -> texts(f).let { t -> e.logProbs(t).forEachIndexed { i, p -> q(esc(t[i]), java.lang.Float.floatToRawIntBits(p)) } } },
        "?card" to { _, f -> card(f) },
        "?charcard" to { e, f -> lines { ReadingDump.charLines(e.charCardOf(SessionDump.unesc(f[1]), f.getOrNull(2)?.let(ReadingDump::cardReading)), it) } },
        "?charsyl" to { e, f -> texts(f).forEach { c -> q(esc(c), e.charSyllables()[c.codePointAt(0)]?.joinToString(",") ?: "-") } },
        "?charreading" to { e, f -> texts(f).forEach { c -> q(esc(c), esc(e.charReading(c))) } },
        "?rareheld" to { e, f -> texts(f).let { t -> e.rareHeld(t).let { held -> q(*t.filter { it in held }.map(::esc).toTypedArray()) } } },
        "?raregrid" to { e, _ ->
            e.rareGrid()?.let { g ->
                var hash = 0
                for (i in 0 until g.size) hash = hash * 31 + g.chars[i] * 7 + g.level(i).ordinal
                q(g.size, g.unread.joinToString(","), hash, (0 until minOf(g.size, 5)).joinToString(",") { "${g.chars[it]}:${g.spelling(it)}" })
            } ?: q("-")
        },
        "?english" to { e, _ -> e.englishWords().forEach { q(esc(it.text), it.kind.name, java.lang.Float.floatToRawIntBits(it.count), b(it.neverCorrected)) } },
        "?export" to { e, _ -> e.exportWords().forEach { q(esc(it)) } },
        "?batches" to { e, _ -> e.importBatches().forEach { q(it.id, esc(it.file), it.localDay, it.count, it.left) } },
        "?samecodes" to { e, f ->
            e.sameCodes(texts(f).drop(1), f[1].split(',')).forEach { (text, words) ->
                q(esc(text), words.joinToString(",") { "${it.first}:${esc(it.second)}" })
            }
        },
        "?tablekeys" to { e, f -> q(e.tableKeys(f[1]).map { it.code }.sorted().joinToString(",")) },
        "?tablekeyboard" to { e, f ->
            e.tableKeyboard(f[1])?.let { k ->
                q(k.keys.map { it.code }.sorted().joinToString(","), b(k.lookingUp), k.labels.name, b(k.roots != null), b(k.lookUpKey))
            } ?: q("-")
        },
        "?imported" to { e, f -> e.importedWords(f[1].takeIf { it != "-" }?.toInt()).forEach { q(esc(it.text), esc(it.pinyin), it.batch) } },
        "?voiceputin" to { e, f ->
            e.voicePutIn(filled(SessionDump.unesc(f[1]))).let { r ->
                q(b(r.open))
                ask(r.ask)
            }
        },
        "?voiceconfirm" to { e, f ->
            e.voiceConfirm(read(f[1])?.let(::filled), read(f[2])?.let(::filled)).let { a ->
                if (a != null) ask = a
                ask(a)
            }
        },
        "?voicecands" to { e, f ->
            e.voiceHomophones(e.userWords()).candidates(SessionDump.unesc(f[1])).forEach {
                val w = it.word
                q(it.at + it.start, it.at + it.end, esc(w.text), w.readings.joinToString(";") { r -> r.joinToString(",") }, java.lang.Float.floatToRawIntBits(w.bonus))
            }
        },
        "?homophones" to { e, _ ->
            e.voiceHomophones(e.userWords()).let { h ->
                h.words.forEach { w -> q(esc(w.text), w.readings.joinToString(";") { r -> r.joinToString(",") }, java.lang.Float.floatToRawIntBits(w.bonus)) }
                q("own", h.own.sorted().joinToString(",", transform = ::esc), h.added)
                homophones = h
            }
        },
        "?keptpick" to { e, f -> q(esc(e.voicePick(checkNotNull(homophones) { "?homophones first" }, SessionDump.unesc(f[2]), SessionDump.unesc(f[1]), texts(f.drop(2))))) },
        "?voicepick" to { e, f -> q(esc(e.voicePick(e.voiceHomophones(e.userWords()), SessionDump.unesc(f[2]), SessionDump.unesc(f[1]), texts(f.drop(2))))) },
        "?voicererank" to { _, f -> rerank(SessionDump.unesc(f[1]), f.drop(2).chunked(2).map { VoiceRerank.Hypothesis(SessionDump.unesc(it[0]), it[1].toFloat()) }) },
        "?voicealike" to { e, f -> texts(f).forEach { t -> q(esc(t), *e.voiceAlike(t).map(::esc).toTypedArray()) } },
    )

    // the last ask confirmed, for 记住 and its 撤销
    private var ask: VoiceEdits.Ask? = null

    // `?homophones`' value, for `?keptpick` after the engine is remade
    private var homophones: VoiceHomophones? = null

    // the last commit an event answered, for `^` in the voice lines
    private var commit = ""

    /** An event's commit, kept for `^` in the voice lines. */
    fun committed(text: String) {
        if (text.isNotEmpty()) commit = text
    }

    private fun filled(t: String) = t.replace("^", commit)

    private fun read(s: String) = if (s == "-") null else SessionDump.unesc(s)

    // `?card im i text|*|+ [1]`
    private fun card(f: List<String>) {
        val (im, i) = f[1] to f[2].toInt()
        val own = { host.engines.candidates(im, i, 1).firstOrNull()?.text.orEmpty() }
        val text = when (f[3]) {
            "*" -> own()
            "+" -> shown(own())
            else -> SessionDump.unesc(f[3])
        }
        val through: (String) -> String = if (f[3] == "+") ::shown else { t -> t }
        when (val c = host.engines.card(im, i, text, paged = f.getOrNull(4) == "1", shown = through)) {
            null -> q("-")
            is CandidateCard.Looked -> q("Looked").also { lines { ReadingDump.charLines(c.card, it) } }
            is CandidateCard.Char -> q("Char", esc(c.line)).also { lines { ReadingDump.charLines(c.card, it) } }
            is CandidateCard.Word -> q("Word", esc(c.line)).also { lines { ReadingDump.wordLines(c.card, it) } }
            is CandidateCard.Line -> q("Line", esc(c.text), esc(c.line))
        }
    }

    // lines [write] writes, each through the host
    private fun lines(write: (Appendable) -> Unit) {
        StringBuilder().also(write).lineSequence().filter(String::isNotEmpty).forEach { l -> l.split('\t').let { host.line(it[0], it.drop(1)) } }
    }

    private fun ask(a: VoiceEdits.Ask?) {
        if (a == null) return q("-")
        host.line("A", listOf(esc(a.word), esc(a.pinyin), esc(a.heard), a.replaces?.let(::esc) ?: "-", b(a.hint), b(a.always), b(a.added)))
    }

    // as VoiceChoice.choose reranks a stretch's n-best, then puts the user's words in after [before]
    private fun rerank(before: String, nbest: List<VoiceRerank.Hypothesis>) {
        val e = host.engines
        val hypotheses = VoiceRerank.distinct(nbest)
        val candidates = VoiceRerank.candidates(hypotheses)
        val logProbs = e.logProbs(candidates.map { VoiceRerank.bare(it.text) })
        candidates.forEachIndexed { i, c -> q(esc(c.text), java.lang.Float.floatToRawIntBits(logProbs[i])) }
        val best = if (candidates.size < 2) hypotheses[0] else VoiceRerank.best(candidates, logProbs)
        q(esc(best.text), esc(e.voicePick(e.voiceHomophones(e.userWords()), best.text, before, emptyList())))
    }

    // `KIND i,i|all`: the user's words of a kind by place in their list
    private fun listed(f: List<String>): List<UserWord> {
        val all = host.engines.userWords(UserWord.Kind.valueOf(f[1]))
        return if (f[2] == "all") all else f[2].split(',').map { all[it.toInt()] }
    }

    /** A management-door op of these lines, or null. */
    fun op(f: List<String>): LearningOp? = when (f[0]) {
        "!removewords" -> LearningOp.RemoveWords(listed(f))
        "!restorecorrection" -> LearningOp.RestoreCorrection(texts(f))
        "!resettableorder" -> LearningOp.ResetTableOrder(f[1])
        "!backup" -> when (f[1]) {
            "KEPT" -> BackupOp.Kept
            "DELETE" -> BackupOp.Delete(kept[f[2].toInt()])
            "PEEK" -> BackupOp.Peek(slots[f[2].toInt()])
            "RESTORE" -> BackupOp.Restore(slots[f[2].toInt()])
            "RESTORE_KEPT" -> BackupOp.RestoreKept(kept[f[2].toInt()])
            "REVERT" -> BackupOp.Revert
            "COPY" -> BackupOp.Copy
            "AUTO" -> BackupOp.SetAuto(f[2] == "on")
            else -> error("no backup op ${f[1]}")
        }
        else -> null
    }

    /** A backup's answer: kept ones remembered by place for the next ops. */
    fun backup(r: BackupResult) {
        r.bytes?.let { slots += it }
        if (r.backups.isNotEmpty()) kept = r.backups.map { it.name }
        host.line("L", listOf("Backup", b(r.ok), b(r.canRevert), b(r.own), r.bytes?.size ?: "-", b(r.error != null)))
        r.head?.let { host.line("H", head(it)) }
        r.backups.forEach { host.line("B", listOf(esc(it.name), b(it.own), it.size) + head(it.head)) }
    }

    private fun head(h: BackupHead): List<Any?> = listOf(h.time, h.day, h.installId, h.kind, esc(h.version))

    /** A remade engine's files: [Engines]' own over [userDir], the install's id and [rareChars]. */
    companion object {
        // the app's shown form for `?card`: a few made-up traditional characters
        private val TRADITIONAL = mapOf('东' to '東', '个' to '個', '书' to '書', '亚' to '亞', '业' to '業', '为' to '爲')

        fun shown(text: String) = text.map { TRADITIONAL[it] ?: it }.joinToString("")

        fun files(userDir: File?) = userDir?.let { it.mkdirs(); JvmFiles(it) }

        fun installFile(install: File?) = install?.let(::JvmFile)

    }
}
