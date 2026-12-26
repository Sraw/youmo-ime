/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.pinyin

import org.fcitx.fcitx5.android.core.withEngineLibrary
import org.fcitx.fcitx5.android.data.UserFile
import org.fcitx.fcitx5.android.engine.phrase.CommonWords
import java.io.File
import java.io.IOException
import java.io.OutputStream

/** Both the settings page and the keyboard write the file, each merging its changes over the current file ([saveOver]). */
object CommonWordsManager {

    const val FILE = "pinyin/commonwords.txt"

    class Newer : IOException("common words: written by a later version, not saved over")

    private val saved = UserFile(FILE)

    /** Waits for a [saveOver] under way, so a recreated page reads the last save. */
    @Synchronized
    fun load(from: File = saved.inUse()): CommonWords =
        // no file asks the library all the same: the page is left at once rather than crash at its first edit
        withEngineLibrary { CommonWords.parse(if (from.isFile) from.readText() else "").words }

    /** Returns what the file then has: the next save's base. */
    @Synchronized
    fun saveOver(base: CommonWords, mine: CommonWords, to: File? = null): CommonWords {
        val target = to ?: saved.toSave()
        val theirs = load(target)
        // this build reads none of it, and would write it all away
        if (theirs.newer) throw Newer()
        val merged = CommonWords.merged(base, mine, theirs)
        write(merged, target)
        return merged
    }

    /** Whole or not at all. */
    @Synchronized
    fun write(words: CommonWords, to: File? = null) {
        val target = to ?: saved.toSave()
        UserFile.replace(target, words.format())
    }

    fun export(words: CommonWords, to: OutputStream) = to.write(words.format().toByteArray())
}
