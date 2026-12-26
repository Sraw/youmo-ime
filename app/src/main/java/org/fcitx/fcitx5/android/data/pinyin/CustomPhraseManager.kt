/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.pinyin

import org.fcitx.fcitx5.android.core.withEngineLibrary
import org.fcitx.fcitx5.android.data.UserFile
import org.fcitx.fcitx5.android.data.pinyin.customphrase.PinyinCustomPhrase
import org.fcitx.fcitx5.android.engine.phrase.CustomPhrases
import java.io.File
import java.io.IOException
import java.io.OutputStream

/** Where fcitx5-chinese-addons kept them and the engine reads them. */
object CustomPhraseManager {

    private val saved = UserFile("pinyin/customphrase")

    /**
     * Turned off too; none if there is no file. Waits for a [saveOver] under way, so a recreated page reads the last save.
     * @throws IOException if there is one that cannot be read
     */
    @Synchronized
    fun load(from: File = saved.inUse()): List<PinyinCustomPhrase> =
        // no file asks the library all the same: the page is left at once rather than crash at its first edit
        withEngineLibrary { items(CustomPhrases.parse(if (from.isFile) from.readText() else "")) }

    fun items(phrases: CustomPhrases) = phrases.all.map { PinyinCustomPhrase(it.key, it.order, it.value) }

    /** Whole or not at all. */
    fun save(items: List<PinyinCustomPhrase>, to: File? = null) {
        val target = to ?: saved.toSave()
        write(phrases(items), target)
    }

    fun export(items: List<PinyinCustomPhrase>, to: OutputStream) = to.write(CustomPhrases.format(phrases(items)).toByteArray())

    private fun phrases(items: List<PinyinCustomPhrase>) = items.map { CustomPhrases.Phrase(it.key, it.order, it.value) }

    /**
     * The keyboard writes the file too: if it changed since [base], only the editor's adds and removals apply to it as it
     * is now. Returns the file's content, the next call's [base].
     * @throws IOException if the file cannot be read or written
     */
    @Synchronized
    fun saveOver(base: List<PinyinCustomPhrase>, mine: List<PinyinCustomPhrase>, to: File? = null): List<PinyinCustomPhrase> {
        val target = to ?: saved.toSave()
        val theirs = load(target)
        if (theirs == base) {
            save(mine, target)
        } else {
            val removed = base.toSet() - mine.toSet()
            val added = (mine.toSet() - base.toSet() - theirs.toSet()).toMutableList()
            // one edited or toggled takes the replaced one's place, not the end of its key
            val kept = theirs.mapNotNull { phrase ->
                if (phrase !in removed) phrase
                else added.firstOrNull { it.key == phrase.key }?.also { added.remove(it) }
            }
            save(kept + added, target)
        }
        return load(target)
    }

    /**
     * For the engine, which keeps its own list: nothing read back. A key [mine] changed takes [mine]'s order, less what the
     * file lost since, then what it gained; other keys as the file has them.
     * @throws IOException if the file cannot be read or written
     */
    @Synchronized
    fun saveKeysOver(base: List<PinyinCustomPhrase>, mine: List<PinyinCustomPhrase>, to: File? = null) {
        val target = to ?: saved.toSave()
        fun text(items: List<PinyinCustomPhrase>) = CustomPhrases.format(phrases(items))
        write(CustomPhrases.merged(text(base), text(mine), text(load(target))), target)
    }

    /** Whole or not at all; one writer at a time, sharing the file next to it. */
    @Synchronized
    fun write(phrases: List<CustomPhrases.Phrase>, to: File? = null) = write(CustomPhrases.format(phrases), to ?: saved.toSave())

    private fun write(text: String, target: File) {
        UserFile.replace(target, text)
    }
}
