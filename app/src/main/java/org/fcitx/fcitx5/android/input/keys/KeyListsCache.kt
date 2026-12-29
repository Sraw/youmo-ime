/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keys

import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.rs.RustKeySettings
import timber.log.Timber

/**
 * `key_lists` of no version ([KeyLists.needsMigration]: before the first unlock after an upgrade the
 * device-protected copy is still the old one's) reads as the old ones migrated in memory, never written
 * back; a later version's as [KeyLists.Empty]. Not thread-safe: the keyboards read it on the main thread.
 */
class KeyListsCache(private val stored: () -> Stored) {

    /** Read only when they are needed. */
    class Stored(val keyLists: String?, val nineLetters: () -> String? = { null }, val old: () -> Old)

    data class Old(val popupOverrides: String?, val t9Symbols: String?)

    private data class Upgraded(val nineLetters: String?, val old: Old)

    private var madeOf: Any? = null
    private var lists = KeyLists.Empty

    /** Read [current] first, which brings it up to date. */
    var version = 0
        private set

    /** A later version's, which nothing may change; as [version]. */
    var newer = false
        private set

    val current: KeyLists
        get() {
            val now = stored()
            val text = now.keyLists
            val of: Any = when {
                !KeyLists.needsMigration(text) -> text.orEmpty()
                else -> Upgraded(now.nineLetters(), now.old())
            }
            if (of == madeOf) return lists
            madeOf = of
            val read = KeyLists.parse(if (of is Upgraded) upgraded(of) else text)
            newer = read == null && of !is Upgraded
            made(read ?: KeyLists.Empty)
            return lists
        }

    private fun upgraded(u: Upgraded): String? =
        migrated(u.old, u.nineLetters)?.text

    /** Without a read for nothing. */
    val versionNow: Int
        get() {
            current
            return version
        }

    // kept as the instance: a cache comparing by instance (SceneBoard's) and one comparing [version] (KeyResolving's) agree.
    // the copies done too: equals leaves them out, and a change of them alone the next save would then drop
    private fun made(next: KeyLists) {
        if (next == lists && next.copied == lists.copied) return
        version++
        lists = next
    }

    companion object {
        // one copy for every keyboard, so a long press and the swipe and corner of its first cannot drift apart
        val user = KeyListsCache { of(AppPrefs.getInstance()) }

        /** Null where the library did not load or its code panicked, which would else stop every start and every drawing. */
        fun migrated(old: Old, nineLetters: String?): RustKeySettings.Lists? =
            runCatching { RustKeySettings.lists(old.popupOverrides, old.t9Symbols, nineLettersOf(nineLetters)) }
                .onFailure { Timber.e(it, "the old long presses not migrated") }.getOrNull()

        fun nineLettersOf(stored: String?): Map<Char, String> = NineKeyLetters.parse(stored.orEmpty())
            .let { l -> ('2'..'9').associateWith { l.letters(it).lowercase() } }

        fun of(prefs: AppPrefs) = Stored(prefs.storedKeyLists(), { prefs.storedOldLongPress(AppPrefs.T9_LETTERS) }) {
            Old(prefs.storedOldLongPress(AppPrefs.POPUP_OVERRIDES), prefs.storedOldLongPress(AppPrefs.T9_SYMBOLS))
        }
    }
}
