/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.pinyin

import androidx.annotation.VisibleForTesting
import org.fcitx.fcitx5.android.core.RustEngineFiles
import org.fcitx.fcitx5.android.core.withEngineLibrary
import org.fcitx.fcitx5.android.data.UserFile
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.data.CharLevels
import org.fcitx.fcitx5.android.engine.data.DataFormatException
import org.fcitx.fcitx5.android.engine.user.RareChoice
import timber.log.Timber
import java.io.File
import java.io.IOException

/**
 * 生僻字屏蔽's file beside 常用词' in fcitx's pinyin data. Two writers (the grid page and the user words' 「放行」) hand in
 * changes laid over the file as it is then ([update]), so neither writes the other's away.
 */
object RareCharsManager {

    const val FILE = "pinyin/rarechars.txt"

    /** A later version's file ([RareChoice.newer]), left as is. */
    class Newer : IOException("rare characters: written by a later version, not saved over")

    private val saved = UserFile(FILE)

    /** The APK's table (not a pack's); null, logged, where unreadable: 生僻字屏蔽 then off as the engine has it. */
    val levels: CharLevels? get() = read.value

    private var read = lazy {
        try {
            withEngineLibrary { CharLevels.load(RustEngineFiles.open(InputMethodCatalog.CHAR_LEVELS_DATA)) }
        } catch (e: IOException) {
            Timber.w(e, "rare characters: no levels")
            null
        } catch (e: DataFormatException) {
            Timber.w(e, "rare characters: no levels")
            null
        }
    }

    // the JVM tests have no APK assets
    @VisibleForTesting
    internal fun useLevels(levels: CharLevels?) {
        read = lazyOf(levels)
    }

    /**
     * Off if there is none. Waits for an [update] under way.
     * @throws IOException if there is one that cannot be read
     */
    @Synchronized
    fun load(from: File = saved.inUse()): RareChoice = withEngineLibrary { if (from.isFile) RareChoice.parse(from.readText()) else RareChoice.NONE }

    val NO_MARKS: (String) -> List<String> = { emptyList() }

    /** A word's characters held back, for the user words' pages to mark: none if it cannot be read. */
    fun marks(levels: CharLevels? = this.levels): (String) -> List<String> = try {
        val choice = load()
        if (levels == null) NO_MARKS else { text -> choice.heldIn(text, levels) }
    } catch (e: IOException) {
        Timber.w(e, "rare characters: not read, none marked")
        NO_MARKS
    }

    /** A user word's 「放行」, laid over the file as it is. @throws IOException as [update] */
    fun allow(chars: Collection<String>, levels: CharLevels, to: File? = null): RareChoice =
        update(chars.map { RareChoice.Change.One(it.codePointAt(0), false) }, levels, to)

    /**
     * Whole or not at all; returns what the file then has.
     * @throws IOException if unreadable (nothing written), unwritable, or a later version's ([Newer])
     */
    @Synchronized
    fun update(changes: List<RareChoice.Change>, levels: CharLevels, to: File? = null): RareChoice {
        val target = to ?: saved.toSave()
        val now = load(target)
        // this version reads none of it and would write it all away
        if (now.newer) throw Newer()
        val made = now.with(changes, levels)
        UserFile.replace(target, made.format())
        return made
    }
}
