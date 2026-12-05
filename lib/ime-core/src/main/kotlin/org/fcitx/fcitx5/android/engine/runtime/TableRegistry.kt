/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.TABLES
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.TABLE_DIR
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.VERSIONS
import org.fcitx.fcitx5.android.engine.data.CodeTable
import org.fcitx.fcitx5.android.engine.data.DataFormatException
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.TableWordRow
import org.fcitx.fcitx5.android.engine.learn.LearnState
import org.fcitx.fcitx5.android.engine.platform.Blobs
import org.fcitx.fcitx5.android.engine.platform.UserFiles
import org.fcitx.fcitx5.android.engine.table.CodedIndex
import org.fcitx.fcitx5.android.engine.table.CodedWords
import org.fcitx.fcitx5.android.engine.table.SavedPhrases
import org.fcitx.fcitx5.android.engine.table.SharedWords
import org.fcitx.fcitx5.android.engine.table.TableDictionary
import org.fcitx.fcitx5.android.engine.table.TableOptions
import org.fcitx.fcitx5.android.engine.user.DictionaryFile
import org.fcitx.fcitx5.android.engine.user.UserModel
import java.io.FileNotFoundException
import java.io.IOException
import java.nio.Buffer
import java.nio.ByteBuffer
import java.util.concurrent.Executor
import java.util.zip.CRC32

/** The table input methods, each loaded at first need and kept with the words it remembered ([SavedPhrases], in the record). Shares the user's words coded per table ([shared]). On the fcitx thread. */
internal class TableRegistry(
    private val blobs: Blobs,
    private val onError: (IOException) -> Unit,
    // codes the user's words for a table, off the input thread
    private val coding: Executor,
    private val assets: EngineAssets,
    private val lexicon: UserLexicon,
    // the record's state, holding the tables' remembered words (LearnState.tableWords)
    private val state: () -> LearnState = { LearnState() },
    // removes those words from the record (LearnLog.dropTableWords)
    private val dropSaved: (List<TableWordRow>) -> Unit = {},
    // writes one (LearnLog.rememberTableWord): im, code, text
    private val remember: (String, String, String) -> Unit = { _, _, _ -> },
    // where per-table on-disk indexes of merged dictionaries live ([CodedIndex]; objects once exhausted the heap);
    // null keeps none and tables offer none of the file's words
    private val indexes: () -> UserFiles? = { null },
) {

    /** Both outlive the sessions made over them. */
    class Table(
        val dictionary: TableDictionary,
        val saved: SavedPhrases,
        // the loaded table data: its merged-file index is keyed on it
        val data: ByteBuffer? = null,
    ) {
        var shared: SharedWords? = null

        // the user's words coded for this table: dictionaries' per user model, with later add()s apart ([later]), and
        // made or typed words as of its changes then
        var listed: CodedWords? = null
        // dictionaries' words (300k+) coded off the input thread: a second or more on a phone
        var coding: InBackground<Listed>? = null
        var later: CodedWords? = null
        var own: CodedWords? = null
        // added by hand, coded at once and apart from the listed: whether a lone code commits itself must not wait on [coding]
        var added: CodedWords? = null
        var addedAt = -1
        var codedFor: UserModel? = null
        var listedAt = -1
        var listedFrom = 0
        var laterTo = -1
        var ownAt = -1
        // the merged file's words coded for this table, opened or built off the input thread
        var indexing: InBackground<CodedIndex>? = null
    }

    private val listedSince get() = lexicon.listedSince

    /** One user lexicon for every input method: [table] offers the user's words coded by its rules; older saved phrases are pinyin's words; blocks and forgets anywhere apply here, except to the table's own entries, which a pinyin block leaves. */
    fun shared(table: Table, im: String): SharedWords = table.shared ?: object : SharedWords {
        // an added word also in the file comes from both: offered once
        override fun words(prefix: String): List<Pair<String, String>> {
            val listed = coded().flatMap { it.words(prefix) }
            val merged = mergedNow()?.let { (index, file) -> index.exact(prefix, file) }.orEmpty()
            return if (merged.isEmpty()) listed else (listed + merged).distinct()
        }
        // never a dictionary's or an import's
        override fun mine(code: String): List<Pair<String, String>> {
            fun under(words: CodedWords) = words.words(code).filter { it.first == code }
            return (under(own()) + under(added())).distinct()
        }
        override fun longer(prefix: String, byLength: Boolean) =
            mergedNow()?.let { (index, file) -> index.longer(prefix, byLength, file) }.orEmpty()
        override fun leadsAnywhere(prefix: String) = coded().any { it.leadsAnywhere(prefix) } || mergedNow()?.first?.leadsAnywhere(prefix) == true
        // the gate besides isBlockedWord (two characters at least): a lone held character is held too
        override fun blocked(text: String) = lexicon.isBlockedWord(text) || lexicon.gate().holds(text)
        override fun blockable(text: String) = text.codePointCount(0, text.length) >= 2 && assets.pinyinOf(text) != null
        override fun forget(text: String) = lexicon.forgetEverywhere(text)
        // at a field's start, not on the key reaching a lone code: own() and added() code synchronously
        override fun prepare() {
            coded()
            added()
            mergedNow()
        }

        private fun mergedNow(): Pair<CodedIndex, DictionaryFile>? = merged(table, im, lexicon.user())

        private fun coded(): List<CodedWords> {
            val model = model()
            // recoded only once words were listed other than by add() (a reload's dictionaries), in the background
            val listed = table.listed?.takeIf { model.listings - table.listedAt == listedSince.size - table.listedFrom }
                ?: coded(table, model)?.also { table.listed = it }
                ?: CodedWords(table.dictionary, emptyList())
            val later = table.later?.takeIf { table.laterTo == listedSince.size }
                ?: listedLater(table, listed, merged(table, im, model)).also {
                    table.later = it
                    table.laterTo = listedSince.size
                }
            return listOf(own(), listed, later)
        }

        private fun model(): UserModel = lexicon.user().also { model ->
            if (table.codedFor !== model) {
                table.listed = null
                table.own = null
                table.codedFor = model
            }
        }

        private fun own(): CodedWords {
            val model = model()
            return table.own?.takeIf { table.ownAt == model.changes }
                ?: CodedWords(table.dictionary, model.ownTexts()).also {
                    table.own = it
                    table.ownAt = model.changes
                }
        }

        private fun added(): CodedWords = table.added?.takeIf { table.addedAt == lexicon.addedChanges }
            ?: CodedWords(table.dictionary, lexicon.addedTexts()).also {
                table.added = it
                table.addedAt = lexicon.addedChanges
            }
    }.also { table.shared = it }

    /** Starts coding [im]'s shared words for the current user model, if its session made them. */
    fun prepare(im: String) {
        tables[im]?.shared?.prepare()
    }

    // [table]'s listed words for [model], once coded on [coding]; null till then. add()s are coded apart (later)
    private fun coded(table: Table, model: UserModel): CodedWords? {
        val coding = table.coding ?: InBackground<Listed>(coding) { onError(IOException("coding the user's words for a table", it)) }.also { table.coding = it }
        val dictionary = table.dictionary
        val made = coding.get(model to model.listings - listedSince.size) {
            // merged-file words are left to its index (1.9 million were 250 MB a table); one also added by hand is coded
            // here too, offered once ([words])
            val texts = model.listedTexts()
            val at = model.listings
            val from = listedSince.size
            { stillAsked -> Listed(CodedWords(dictionary, texts, stillAsked), at, from) }
        } ?: return null
        if (table.listedAt != made.at || table.listedFrom != made.from) {
            table.listedAt = made.at
            table.listedFrom = made.from
            table.later = null
        }
        return made.words
    }

    // the coded words and the listings and add()s read at
    internal class Listed(val words: CodedWords, val at: Int, val from: Int)

    /** add()s since [table]'s [listed] were coded, coded alone; texts already coded in another reading or in the merged [index] left out. */
    private fun listedLater(table: Table, listed: CodedWords, index: Pair<CodedIndex, DictionaryFile>?): CodedWords {
        val texts = listedSince.subList(table.listedFrom, listedSince.size).filterNot { text ->
            table.dictionary.encode(text)?.let { code ->
                listed.words(code).any { it.first == code && it.second == text } || index?.let { (i, file) -> i.has(code, text, file) } == true
            } == true
        }
        return CodedWords(table.dictionary, texts)
    }

    /** [shared] while habits are off: blocks and enabled dictionaries' words (a setting, not a habit), none of the user's own. */
    fun dictionariesOnly(table: Table, im: String): SharedWords = object : SharedWords by shared(table, im) {
        private fun mergedNow() = merged(table, im, lexicon.freshUser())
        override fun words(prefix: String) = mergedNow()?.let { (index, file) -> index.exact(prefix, file) }.orEmpty()
        override fun mine(code: String) = emptyList<Pair<String, String>>()
        override fun longer(prefix: String, byLength: Boolean) =
            mergedNow()?.let { (index, file) -> index.longer(prefix, byLength, file) }.orEmpty()
        override fun leadsAnywhere(prefix: String) = mergedNow()?.first?.leadsAnywhere(prefix) == true
        override fun prepare() {
            mergedNow()
        }
    }

    /** [table]'s index of the merged file, opened or built on [coding]; null till then or with no file or place. An OOM is reported, not fatal ([InBackground]), though [CodedIndex.RUN] bounds the build. */
    private fun merged(table: Table, im: String, model: UserModel): Pair<CodedIndex, DictionaryFile>? {
        val file = model.dictionaryFile ?: return null
        val dir = indexes() ?: return null
        val name = "merged.$im.ymc"
        val indexing = table.indexing
            ?: InBackground<CodedIndex>(coding) { onError(IOException("coding the merged dictionaries for a table", it)) }.also { table.indexing = it }
        val dictionary = table.dictionary
        val data = table.data
        val index = indexing.get(file) {
            { stillAsked ->
                val key = "${data?.let(::crc32) ?: 0}/${file.size}/${file.stamp}"
                // stopped: what it returns is dropped
                CodedIndex.open(dir.file(name), key) ?: CodedIndex.build(dictionary, file, dir, name, key, stillAsked) ?: CodedIndex.NONE
            }
        } ?: return null
        return index to file
    }

    // the whole buffer, position kept: CRC32.update(ByteBuffer) is API 26, minSdk 29
    private fun crc32(buffer: ByteBuffer): Long = CRC32().apply { update(buffer.duplicate().also { (it as Buffer).clear() }) }.value

    /**
     * Of [texts], those [im] cannot type, with the table word that commits first: a shorter code of theirs is a lone, whole,
     * self-committing entry under [options], not [hidden] there and joined by none of the user's (TableSession.rank), so
     * typing stops there.
     */
    fun sameCode(im: String, options: TableOptions, texts: Collection<String>, hidden: (code: String, text: String) -> Boolean = { _, _ -> false }): Map<String, String> {
        if (!options.autoSelect || options.autoSelectLength == 0) return emptyMap()
        val table = table(im)
        val dictionary = table.dictionary
        if (dictionary.rules.isEmpty) return emptyMap()
        val shared = shared(table, im)
        // a blocked word joins nothing: the session leaves it out before a lone entry commits (TableSession.rank)
        val joined = { code: String -> (table.saved.saved(code).map { it.second } + shared.mine(code).map { it.second }).filterNot(shared::blocked) }
        return texts.mapNotNull { text -> cutShort(dictionary, options, text, hidden, joined)?.let { text to it } }.toMap()
    }

    // the lone word under a self-committing code shorter than [text]'s; null if none. A whole code's lone word is no
    // bar: the user's word joins it
    private fun cutShort(
        dictionary: TableDictionary,
        options: TableOptions,
        text: String,
        hidden: (String, String) -> Boolean,
        joined: (String) -> List<String>,
    ): String? {
        if (text.codePointCount(0, text.length) < 2) return null
        val code = dictionary.encode(text) ?: return null
        if ((1..code.length).any { dictionary.contains(code.substring(0, it), text) }) return null
        val from = if (options.autoSelectLength < 0) 1 else options.autoSelectLength
        return (from until minOf(code.length, dictionary.maxLength + 1)).asSequence().map { code.substring(0, it) }
            .filter { dictionary.matchPinyin(it, prefix = true).isEmpty() }
            .firstNotNullOfOrNull { prefix ->
                val coded = dictionary.match(prefix, null)
                if (coded.any { dictionary.code(it) != prefix }) null else coded.map(dictionary::text).distinct().filterNot { hidden(prefix, it) }.singleOrNull()
                    ?.takeIf { lone -> joined(prefix).all { it == lone || hidden(prefix, it) } }
            }
    }

    private val tables = HashMap<String, Table>()

    fun table(im: String): Table = tables.getOrPut(im) {
        val method = requireNotNull(InputMethodCatalog.tableMethod(im)) { "no table $im" }
        val data = blobs.load("$TABLE_DIR/${method.file}")
        val dictionary = TableDictionary(CodeTable.load(data.duplicate(), verify = false))
        Table(dictionary, SavedPhrases(dictionary, im, state, dropSaved) { code, text -> remember(im, code, text) }, data)
    }

    /** Lets go of the other 五笔 version's tables once [wubi98] chose: their coded user words are tens of MB. */
    fun versionChosen(wubi98: Boolean) {
        val typed = TABLES.keys.mapTo(HashSet()) { InputMethodCatalog.tableOf(it, wubi98) }
        tables.keys.retainAll(typed)
    }

    /** Adds to [into] the beyond-BMP characters of every [TABLES] and [VERSIONS] entry, each table read and let go; unreadable ones told and skipped, a missing version (a v1 text pack) quietly. */
    fun beyondBasic(into: MutableSet<Int>) {
        for (method in TABLES.values + VERSIONS.values) {
            val table = readAlone(method.file, optional = method in VERSIONS.values) ?: continue
            for (i in 0 until table.size) beyondBasic(table.textLength(i), { table.textChar(i, it) }, into)
        }
    }

    // null, told, if it cannot be read (as EngineAssets.readOr)
    private fun readAlone(file: String, optional: Boolean): CodeTable? {
        val failed = try {
            return CodeTable.load(blobs.load("$TABLE_DIR/$file"), verify = false)
        } catch (e: FileNotFoundException) {
            if (optional) return null
            e
        } catch (e: IOException) {
            e
        } catch (e: DataFormatException) {
            e
        } catch (e: IllegalArgumentException) {
            e
        }
        onError(IOException("cannot read $file: its characters not in 生僻字屏蔽's grid", failed))
        return null
    }

    /** After the engines closed: each table loads again. */
    fun closed() {
        tables.clear()
    }
}
