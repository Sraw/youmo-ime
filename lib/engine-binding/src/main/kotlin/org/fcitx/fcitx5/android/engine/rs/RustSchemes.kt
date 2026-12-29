/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSchemeKept
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSchemeMap
import org.fcitx.fcitx5.android.engine.rs.ffi.schemeAddReady
import org.fcitx.fcitx5.android.engine.rs.ffi.schemeDelete
import org.fcitx.fcitx5.android.engine.rs.ffi.schemeFileName
import org.fcitx.fcitx5.android.engine.rs.ffi.schemeInUse
import org.fcitx.fcitx5.android.engine.rs.ffi.schemeKeep
import org.fcitx.fcitx5.android.engine.rs.ffi.schemeKeyHints
import org.fcitx.fcitx5.android.engine.rs.ffi.schemeLook
import org.fcitx.fcitx5.android.engine.rs.ffi.schemeMap
import org.fcitx.fcitx5.android.engine.rs.ffi.schemeName
import org.fcitx.fcitx5.android.engine.rs.ffi.schemeReadyMade
import org.fcitx.fcitx5.android.engine.rs.ffi.schemeRename
import org.fcitx.fcitx5.android.engine.rs.ffi.schemeRows
import org.fcitx.fcitx5.android.engine.rs.ffi.schemeText
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import java.io.File

/** 双拼's schemes with the user's own among them, by the setting's value: the board crate's `scheme_page`, over the files the engine reads. */
object RustSchemes {
    /** What is typed with where [stored] is chosen; [missing]: its name where it does not read, 小鹤 typed instead. */
    class InUse(val stored: String, val scheme: ShuangpinScheme, val missing: String? = null)

    /** [own]: the user's; not [reads]: its file is broken. */
    data class Row(val stored: String, val name: String, val own: Boolean, val inUse: Boolean, val reads: Boolean)

    data class Key(val key: String, val initials: String, val finals: String)

    /** 键位图: the letter rows, and how a syllable with no initial is typed. */
    data class KeyMap(val rows: List<List<Key>>, val zero: String)

    data class Named(val stored: String, val said: String)

    /** A file before it is imported; [error]: why it cannot be. [sameAs]: the app's own with the same keys; [twin]: the user's it would replace, with its keys too where [twinSameKeys]. */
    data class Look(
        val error: String?,
        val name: String,
        val map: KeyMap,
        val notes: List<String>,
        val sameAs: Named?,
        val twin: Named?,
        val twinSameKeys: Boolean,
    )

    /** The scheme's [id] and what of its text went unused, or what to say. */
    data class Kept(val error: String?, val id: String, val notes: List<String>)

    /** On any thread; a user's scheme's file is read, so the boards know it after. */
    fun inUse(userDir: File, stored: String): InUse {
        // the app's own need no library: the keyboard asks before it is known to load
        EngineSettings.SCHEMES[stored]?.let { return InUse(stored, it) }
        if (!EngineSettings.isOwnScheme(stored) || !TouchLibrary.loaded) return InUse(EngineSettings.XIAOHE, ShuangpinScheme.XIAOHE)
        val now = schemeInUse(userDir.path, stored)
        val scheme = EngineSettings.SCHEMES[now.stored] ?: ShuangpinScheme.own(now.scheme, now.semicolon)
        return InUse(now.stored, scheme, now.missing)
    }

    /** The app's own five, then the user's. */
    fun rows(userDir: File, stored: String): List<Row> =
        if (!TouchLibrary.loaded) EngineSettings.SCHEMES.keys.map { Row(it, it, own = false, inUse = it == stored, reads = true) }
        else schemeRows(userDir.path, stored).map { Row(it.stored, it.name, it.own, it.inUse, it.reads) }

    /** Empty for one never here; a deleted one says so. */
    fun nameOf(userDir: File, stored: String): String = if (TouchLibrary.loaded) schemeName(userDir.path, stored) else ""

    /** 现成的方案 not added yet. */
    fun readyMade(userDir: File): List<Named> = schemeReadyMade(userDir.path).map { Named(it.stored, it.said) }

    fun addReady(userDir: File, id: String): Kept = schemeAddReady(userDir.path, id).kept()

    fun map(userDir: File, stored: String): KeyMap? = schemeMap(userDir.path, stored)?.map()

    /** [bytes]: a file's of the name [file], or a pasted text's. */
    fun look(userDir: File, bytes: ByteArray, file: String): Look = schemeLook(userDir.path, bytes, file).let { l ->
        Look(l.error, l.name, l.map.map(), l.notes, l.sameAs?.let { Named(it.stored, it.said) }, l.twin?.let { Named(it.stored, it.said) }, l.twinSameKeys)
    }

    /** [over]: the user's scheme it replaces, empty for a new one. */
    fun keep(userDir: File, bytes: ByteArray, name: String, over: String = ""): Kept = schemeKeep(userDir.path, bytes, name, over).kept()

    fun rename(userDir: File, id: String, name: String): Kept = schemeRename(userDir.path, id, name).kept()

    fun delete(userDir: File, id: String): Kept = schemeDelete(userDir.path, id).kept()

    /** What is shared, saved and edited. */
    fun text(userDir: File, id: String): String? = schemeText(userDir.path, id)

    fun fileName(userDir: File, id: String): String = schemeFileName(userDir.path, id)

    /** A layout's `{sp-hint:q}` by its name, for its texts. */
    fun keyHints(scheme: ShuangpinScheme): Map<String, String> = if (TouchLibrary.loaded) schemeKeyHints(scheme.name) else emptyMap()

    private fun RsSchemeKept.kept() = Kept(error, id, notes)

    private fun RsSchemeMap.map() = KeyMap(rows.map { row -> row.map { Key(it.key, it.initials, it.finals) } }, zero)
}
