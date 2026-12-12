/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import androidx.annotation.StringRes
import kotlinx.coroutines.CancellationException
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.EngineNotices
import org.fcitx.fcitx5.android.core.HostApi
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.runtime.UserWord
import timber.log.Timber

/** What [change] gave, and whether the disk took all of it: the caller says so if not, in place of the engine's own notice. */
internal suspend fun <T> HostApi.keeping(change: suspend HostApi.() -> T): Pair<T, Boolean> =
    EngineNotices.saidByPage(R.string.learning_unkept) {
        val before = refused()
        val done = change()
        // not known (no engine to answer): nothing claimed
        val after = refused()
        done to (before == null || after == null || after <= before)
    }

/** [keeping], [refused] said if not: by default that it is in memory alone. */
internal suspend fun <T> HostApi.sayIfNotKept(@StringRes refused: Int = R.string.learning_unkept, change: suspend HostApi.() -> T): T {
    val (done, kept) = keeping(change)
    if (!kept) EngineNotices.failed(refusedMessage(refused))
    return done
}

/**
 * A change not made ([R.string.learning_change_refused] and the like) where the record neither takes writes nor a
 * rewrite: freed storage does not help it, only a restart does. One kept in memory says so as it is.
 */
private suspend fun HostApi.refusedMessage(@StringRes refused: Int): Int {
    if (refused == R.string.learning_unkept) return refused
    val saving = saving() ?: return refused
    return if (!saving.saving && !saving.rewrites) R.string.learning_change_refused_not_saving else refused
}

/**
 * 编辑 [old] to [text] [pinyin]: added before the old is removed, so a word that does not read leaves both be. Where
 * the disk does not let the old go, the new one is taken back and that said: an edit is never left as one more word.
 * Whether [text] read.
 */
internal suspend fun HostApi.editUserWord(old: UserWord, text: String, pinyin: String): Boolean =
    EngineNotices.saidByPage(R.string.learning_unkept) {
        fun UserWord.among(words: Collection<UserWord>) = words.any { it.text == this.text && it.pinyin == this.pinyin }
        val before = userWords(UserWord.Kind.ADDED)
        var removalKept = true
        val (added, kept) = keeping { addUserWord(text, pinyin).also { if (it) removalKept = keeping { removeUserWords(listOf(old)) }.second } }
        val now = userWords(UserWord.Kind.ADDED)
        if (added && !kept && old.among(now)) {
            val new = now.filterNot { it.among(before) }
            val (_, takenBack) = keeping { if (new.isNotEmpty()) removeUserWords(new) }
            EngineNotices.failed(if (takenBack) refusedMessage(R.string.learning_change_refused) else R.string.learning_edit_refused)
        } else if (added && !removalKept) {
            // gone in memory alone: the list was not written whole after, which would have taken the new one too
            EngineNotices.failed(R.string.learning_unkept)
        }
        added
    }

// asked around a change, which must not fail for it
private suspend fun HostApi.refused(): Int? = saving()?.refused

private suspend fun HostApi.saving(): LearningResult.Saving? = try {
    learning(LearningOp.Saving) as? LearningResult.Saving
} catch (e: CancellationException) {
    throw e
} catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
    Timber.w(e, "whether learning is saved")
    null
}
