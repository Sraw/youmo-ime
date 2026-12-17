/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.learn.backup

import org.fcitx.fcitx5.android.engine.learn.LearningFiles
import java.io.IOException

/**
 * A restored settings backup's learning, left by the app in [DIR] while the engine was stopped (one
 * directory per import, named by epoch millis), merged at the next start rather than laid over the phone's.
 * Each is deleted only once merged (merging twice changes nothing); an unreadable one is set aside.
 */
object RestoreStash {
    const val DIR = "learn.restore"

    /** Beside [DIR]: unreadable stashes, reported once rather than retried every start. */
    const val UNREADABLE = "learn.restore.unreadable"

    const val BACKUP = "learning" + LearningFiles.BACKUP_EXTENSION

    /** Told when a stash did not read and was set aside: its learning is not merged, and the user is to be told. */
    class Unreadable(message: String, cause: Throwable? = null) : IOException(message, cause)
}
