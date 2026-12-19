/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.learn

import java.io.IOException

/** The learning's files as the engine names them, for what is copied, moved and cleared around it. */
object LearningFiles {
    const val LOG = "learn.log"
    const val ADDED = "words.added"
    const val BLOCKED = "words.blocked"
    const val VOICE_ALWAYS = "words.voice-always"
    const val ENGLISH_BLOCKED = "words.en.blocked"

    /** Marks the old table logs read into the record: the clears and the app's backups go by it. */
    const val TABLE_LOGS_READ = "learn.table-logs-read"

    // what was deleted and what waits to be learned; the notice a changed order is due; a clear of everything begun
    private val BESIDE = listOf("$LOG.kept", "$LOG.staged", "learn.order-notice", "learn.clearing").flatMap { listOf(it, "$it.new") }

    /** Whether [name] is this phone's alone: in no backup, and put in place by none (a clear begun on another phone would clear this one). */
    fun isThisPhones(name: String) = name in BESIDE

    /** The learning backups' own directory, and their names' end. */
    const val BACKUPS = "backups"
    const val BACKUP_EXTENSION = ".fxlb"

    private const val UNREADABLE = ".unreadable"

    /** Whether [name] is a copy of file [log] kept aside: `<log>.unreadable`, then `.unreadable.1`, ...; the one rule for the app and the clears. */
    fun isAside(log: String, name: String): Boolean {
        if (!name.startsWith(log + UNREADABLE)) return false
        val rest = name.substring(log.length + UNREADABLE.length)
        return rest.isEmpty() || (rest.length > 1 && rest[0] == '.' && rest.drop(1).all { it in '0'..'9' })
    }
}

/** Told when the learning or part of it was kept aside unread: it goes on from what read, and the user is to be told. */
class KeptAside(message: String) : IOException(message)
