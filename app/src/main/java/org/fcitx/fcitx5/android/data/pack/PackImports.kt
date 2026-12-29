/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.pack

import android.content.ContentResolver
import android.content.Context
import android.net.Uri
import android.text.format.Formatter
import androidx.annotation.StringRes
import androidx.annotation.VisibleForTesting
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.pack.EngineSupport
import org.fcitx.fcitx5.android.pack.ImportResult
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackManifest
import org.fcitx.fcitx5.android.pack.PackStatus
import org.fcitx.fcitx5.android.pack.Refusal
import org.fcitx.fcitx5.android.pack.Replacing
import org.fcitx.fcitx5.android.utils.queryFileName
import timber.log.Timber

internal typealias PackImporter =
    suspend (ContentResolver, Uri, (Long, Long) -> Unit, suspend (PackManifest, Replacing) -> Boolean) -> ImportResult

/** Imports run one after another on the app's scope, so a rotation or leaving the page does not stop them. */
object PackImports {

    class Running(val file: String, val percent: Int)

    class Outcome(val file: String, val result: ImportResult)

    private val runningNow = MutableStateFlow<Running?>(null)
    val running: StateFlow<Running?> = runningNow.asStateFlow()

    private val done = MutableStateFlow<List<Outcome>?>(null)
    val results: StateFlow<List<Outcome>?> = done.asStateFlow()

    /** Whether [file] ([manifest]) is to replace an older one's newer pack, or another engine's. */
    class ReplaceQuestion(val file: String, val manifest: PackManifest, val replacing: Replacing) {
        internal val answer = CompletableDeferred<Boolean>()
    }

    private val replaceQuestionNow = MutableStateFlow<ReplaceQuestion?>(null)
    val replaceQuestion: StateFlow<ReplaceQuestion?> = replaceQuestionNow.asStateFlow()

    /** A question no longer asked is let be. */
    fun answer(question: ReplaceQuestion, replace: Boolean) {
        question.answer.complete(replace)
        replaceQuestionNow.compareAndSet(question, null)
    }

    @VisibleForTesting
    internal var importer: PackImporter =
        { resolver, uri, progress, replace -> PackStore.import(resolver, uri, progress, replace) }

    /** A restore's files are being replaced, before the app starts again; on the main thread. */
    internal var restoring = false

    /** Why neither an import nor a restore can begin now. */
    @StringRes
    fun busy(): Int? = when {
        // it waits for an answer, however long
        replaceQuestionNow.value != null -> R.string.pack_import_asking
        runningNow.value != null -> R.string.pack_import_busy
        // it ends in a restart, and an import with it
        restoring -> R.string.backup_restoring
        else -> null
    }

    /** False (nothing started) if [busy]. */
    fun start(context: Context, uris: List<Uri>): Boolean {
        if (busy() != null || uris.isEmpty()) return false
        val resolver = context.applicationContext.contentResolver
        runningNow.value = Running("", 0)
        FcitxApplication.getInstance().coroutineScope.launch {
            val outcomes = ArrayList<Outcome>()
            try {
                importAll(resolver, uris, outcomes)
            } finally {
                done.value = outcomes
                runningNow.value = null
            }
        }
        return true
    }

    /** One that throws is its own outcome; the rest import all the same. */
    @VisibleForTesting
    internal suspend fun importAll(resolver: ContentResolver, uris: List<Uri>, outcomes: MutableList<Outcome>) {
        for (uri in uris) outcomes += importOne(resolver, uri)
    }

    private suspend fun importOne(resolver: ContentResolver, uri: Uri): Outcome {
        var name = uri.lastPathSegment.orEmpty()
        val result = try {
            // a provider's binder call, perhaps over the network
            name = withContext(Dispatchers.IO) { resolver.queryFileName(uri) } ?: name
            runningNow.value = Running(name, 0)
            val progress = { copied: Long, total: Long ->
                val percent = if (total > 0) (copied * PERCENT / total).toInt() else 0
                if (runningNow.value?.percent != percent) runningNow.value = Running(name, percent)
            }
            // an older pack over a newer one, or another engine's: asked on the page (again when reopened)
            importer(resolver, uri, progress) { manifest, replacing ->
                val question = ReplaceQuestion(name, manifest, replacing)
                replaceQuestionNow.value = question
                try {
                    question.answer.await()
                } finally {
                    replaceQuestionNow.compareAndSet(question, null)
                }
            }
        } catch (e: CancellationException) {
            throw e
        } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
            // no paths or names (a provider's message may carry them), frames kept to find an importer bug
            Timber.w(Throwable(e.javaClass.name).apply { stackTrace = e.stackTrace }, "pack import")
            ImportResult.Refused(Refusal.Unreadable(e.message ?: e.javaClass.simpleName))
        }
        return Outcome(name, result)
    }

    @VisibleForTesting
    fun finished(outcomes: List<Outcome>) {
        done.value = outcomes
    }

    /** Nothing left running, asked or to be told for the next tests ([start] clears its own). */
    @VisibleForTesting
    internal fun reset() {
        runningNow.value = null
        replaceQuestionNow.value = null
        done.value = null
        restoring = false
    }

    fun seen() {
        done.value = null
    }

    fun name(context: Context, kind: PackKind): String = context.getString(
        when (kind) {
            PackKind.TEXT -> R.string.pack_text
            PackKind.VOICE -> R.string.pack_voice
        },
    )

    /** A pack's own name: a voice pack's says which engine (the card, the results). */
    fun name(context: Context, manifest: PackManifest): String =
        voiceName(context, manifest, R.string.pack_voice_fun, R.string.pack_voice_basic)

    // the name inside a sentence: 「导入增强语音包会替换现在的基础语音包」
    private fun sentenceName(context: Context, manifest: PackManifest): String =
        voiceName(context, manifest, R.string.pack_voice_fun_long, R.string.pack_voice_basic_long)

    private fun voiceName(context: Context, manifest: PackManifest, @StringRes enhanced: Int, @StringRes basic: Int): String = when {
        manifest.kind != PackKind.VOICE -> name(context, manifest.kind)
        manifest.engine == EngineSupport.FUN -> context.getString(enhanced)
        manifest.engine == PackKind.VOICE.engine -> context.getString(basic)
        else -> name(context, manifest.kind)
    }

    /** A card's line: a pack in use says its size, as the two voice packs differ by hundreds of MB. */
    fun describeInstalled(context: Context, status: PackStatus): String =
        if (status is PackStatus.Ready) {
            context.getString(R.string.pack_status_ready_sized, status.manifest.version, Formatter.formatShortFileSize(context, status.manifest.size))
        } else {
            describe(context, status)
        }

    fun ask(context: Context, question: ReplaceQuestion): String {
        val installed = question.replacing.installed
        return if (question.replacing.crossEngine) {
            context.getString(
                R.string.pack_replace_engine, sentenceName(context, question.manifest), sentenceName(context, installed), installed.version,
                Formatter.formatShortFileSize(context, installed.size), Formatter.formatShortFileSize(context, question.manifest.size),
            )
        } else {
            context.getString(R.string.pack_replace_newer, installed.version, question.manifest.version)
        }
    }

    /** Why the keys type no Chinese, in a line of its own; null once the text pack is in. */
    fun textNeeded(context: Context, @StringRes missing: Int = R.string.pack_text_needed): String? = when (val status = PackStore.status(PackKind.TEXT)) {
        is PackStatus.Ready -> null
        // one may well be there, unread
        PackStatus.Missing -> context.getString(if (PackStore.unloaded) R.string.engine_unavailable_here else missing)
        else -> context.getString(R.string.pack_text_status, describe(context, status))
    }

    fun describe(context: Context, status: PackStatus): String = when (status) {
        PackStatus.Missing -> context.getString(if (PackStore.unloaded) R.string.engine_unavailable_here else R.string.pack_status_missing)
        is PackStatus.Ready -> context.getString(R.string.pack_status_ready, status.manifest.version)
        is PackStatus.NeedsUpdate -> context.getString(R.string.pack_status_needs_update, status.needed.oldest(status.manifest), status.manifest.version)
        is PackStatus.NeedsNewerApp -> context.getString(R.string.pack_status_needs_app, status.manifest.version)
        is PackStatus.Damaged -> context.getString(R.string.pack_status_damaged, status.manifest.version)
    }

    fun describe(context: Context, outcome: Outcome): String {
        val file = outcome.file
        return when (val result = outcome.result) {
            is ImportResult.Imported -> {
                val replaced = result.replaced
                when {
                    // versions of two engines are not compared
                    replaced != null && replaced.engine != result.manifest.engine -> context.getString(
                        R.string.pack_imported_replacing, name(context, result.manifest), result.manifest.version, sentenceName(context, replaced),
                    )
                    // an older one over a newer is allowed (taking back a bad pack), and said
                    replaced != null && replaced.version > result.manifest.version ->
                        context.getString(R.string.pack_imported_older, name(context, result.manifest), result.manifest.version, replaced.version)
                    else -> context.getString(R.string.pack_imported, name(context, result.manifest), result.manifest.version)
                }
            }
            is ImportResult.AlreadyThere -> context.getString(R.string.pack_already_there, name(context, result.manifest), result.manifest.version)
            is ImportResult.KeptNewer -> if (result.installed.engine != result.manifest.engine) {
                context.getString(R.string.pack_kept_installed, name(context, result.installed), sentenceName(context, result.manifest), result.manifest.version)
            } else {
                context.getString(R.string.pack_kept_newer, name(context, result.manifest), result.installed.version, result.manifest.version)
            }
            is ImportResult.Refused -> refused(context, file, result.why)
        }
    }

    // youmo-pack's shelf::UNLISTED: BadFile's path for a file the manifest does not list
    private const val UNLISTED = "?"

    private fun refused(context: Context, file: String, why: Refusal): String = when (why) {
        is Refusal.NotAPack -> context.getString(R.string.pack_not_a_pack, file)
        is Refusal.BadSignature -> context.getString(R.string.pack_bad_signature, file)
        // a file the manifest does not list is not named (the name is the sender's)
        is Refusal.BadFile -> if (why.path == UNLISTED) {
            context.getString(R.string.pack_unlisted_file, file)
        } else {
            context.getString(R.string.pack_bad_file, file, why.path)
        }
        is Refusal.Unreadable if PackStore.unloaded -> context.getString(R.string.engine_unavailable_here)
        is Refusal.Incompatible -> if (why.needed.needsNewerApp(why.manifest)) {
            context.getString(R.string.pack_incompatible_new, file, sentenceName(context, why.manifest), why.manifest.version)
        } else {
            context.getString(R.string.pack_incompatible_old, file, sentenceName(context, why.manifest), why.manifest.version, why.needed.oldest(why.manifest))
        }
        is Refusal.Unsupported -> context.getString(
            when (why.reason) {
                Refusal.Unsupported.Reason.CPU -> R.string.pack_unsupported_cpu
                Refusal.Unsupported.Reason.MEMORY -> R.string.pack_unsupported_memory
                Refusal.Unsupported.Reason.RUNTIME -> R.string.pack_unsupported_runtime
            },
            file, sentenceName(context, why.manifest),
        )
        is Refusal.NoSpace -> context.getString(
            R.string.pack_no_space, file, Formatter.formatShortFileSize(context, why.need), Formatter.formatShortFileSize(context, why.free),
        )
        is Refusal.Unreadable -> context.getString(R.string.pack_unreadable, file, why.detail)
    }

    private const val PERCENT = 100
}
