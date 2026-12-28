/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2024 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.behavior

import android.content.Context
import android.net.Uri
import android.os.Bundle
import android.view.View
import android.widget.Toast
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.StringRes
import androidx.appcompat.app.AlertDialog
import androidx.fragment.app.activityViewModels
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.preference.Preference
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.withEngineLibrary
import org.fcitx.fcitx5.android.daemon.HostDaemon
import org.fcitx.fcitx5.android.data.PortableBackup
import org.fcitx.fcitx5.android.data.RestoreAtStart
import org.fcitx.fcitx5.android.data.Restores
import org.fcitx.fcitx5.android.data.UserDataManager
import org.fcitx.fcitx5.android.data.clipboard.ClipboardManager
import org.fcitx.fcitx5.android.data.clipboard.KeptFavorites
import org.fcitx.fcitx5.android.data.pack.PackImports
import org.fcitx.fcitx5.android.engine.learn.control.BackupOp
import org.fcitx.fcitx5.android.engine.learn.control.BackupResult
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupLearningUndo
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupPending
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupUndoInfo
import org.fcitx.fcitx5.android.engine.user.ImportedText
import org.fcitx.fcitx5.android.ui.common.PaddingPreferenceFragment
import org.fcitx.fcitx5.android.ui.common.PageDialogs
import org.fcitx.fcitx5.android.ui.common.withLoadingDialog
import org.fcitx.fcitx5.android.ui.main.MainViewModel
import org.fcitx.fcitx5.android.ui.main.settings.LearningRestore
import org.fcitx.fcitx5.android.ui.main.settings.PickedSave
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.ui.main.settings.openInputStreamOrThrow
import org.fcitx.fcitx5.android.ui.main.settings.readAtMost
import org.fcitx.fcitx5.android.ui.main.settings.search.PageEntry
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchHighlight
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchablePage
import org.fcitx.fcitx5.android.utils.AppUtil
import org.fcitx.fcitx5.android.utils.errorRuntime
import org.fcitx.fcitx5.android.utils.formatDateTime
import org.fcitx.fcitx5.android.utils.importErrorDialog
import org.fcitx.fcitx5.android.utils.iso8601UTCDateTime
import org.fcitx.fcitx5.android.utils.lazyRoute
import org.fcitx.fcitx5.android.utils.queryFileName
import org.fcitx.fcitx5.android.utils.setup
import org.fcitx.fcitx5.android.utils.toast
import timber.log.Timber

/** All user data in and out as one file: where it lies on the phone is not the user's business. */
class BackupFragment : PaddingPreferenceFragment() {

    private val viewModel: MainViewModel by activityViewModels()

    private val dialogs = PageDialogs(this)

    private var exportTimestamp = System.currentTimeMillis()

    private lateinit var exportLauncher: ActivityResultLauncher<String>

    private lateinit var importLauncher: ActivityResultLauncher<String>

    private lateinit var keptLauncher: ActivityResultLauncher<String>

    private lateinit var importRow: Preference
    private lateinit var undoRow: Preference
    private lateinit var abandonRow: Preference
    private lateinit var keptRow: Preference

    private var undo: BackupUndoInfo? = null

    private val args by lazyRoute<SettingsRoute.Backup>()

    private var asked = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        importLauncher =
            registerForActivityResult(ActivityResultContracts.GetContent()) { uri ->
                if (uri != null) picked(uri)
            }
        keptLauncher =
            registerForActivityResult(ActivityResultContracts.CreateDocument("application/zip")) { uri ->
                if (uri != null) exportKept(uri)
            }
        exportLauncher =
            registerForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
                if (uri != null) export(uri)
            }
    }

    // in the application's scope: the page gone, it is still written or its file deleted, and told
    internal fun export(uri: Uri) {
        val ctx = requireContext()
        val app = ctx.applicationContext
        val (fcitx, time) = viewModel.fcitx to exportTimestamp
        lifecycleScope.withLoadingDialog(ctx) {
            FcitxApplication.getInstance().coroutineScope.async(Dispatchers.Main.immediate) {
                val save = PickedSave(app.contentResolver, uri)
                try {
                    // taken once a file is picked, not before, so a page recreated under the picker still writes it; held only till written
                    val learning = fcitx.runOnReady {
                        save()
                        (learning(BackupOp.Copy) as? BackupResult)?.bytes
                    }
                    val favorites = ClipboardManager.favoritesToBackUp()
                    val summary = withContext(Dispatchers.IO) {
                        PortableBackup.export(save::open, time, learning, favorites ?: KeptFavorites(), written = { save.written(it) })
                    }
                    // said: the picker closes on its own and nothing else shows it worked
                    val name = withContext(Dispatchers.IO) { runCatching { app.contentResolver.queryFileName(uri) }.getOrNull() }
                    val done = app.getString(R.string.user_data_exported, name ?: uri.lastPathSegment.orEmpty())
                    val unread = if (favorites == null) app.getString(R.string.backup_lacks_favorites_unread) else ""
                    val unchecked = if (save.checked) "" else app.getString(R.string.backup_not_checked, formatDateTime(time))
                    val lacks = listOf(unchecked, unread, RestoreTexts.lacks(app, summary.lacks)).filter { it.isNotEmpty() }.joinToString("\n")
                    if (lacks.isEmpty()) app.toast(done) else warn(ctx, done, lacks, "$lacks\n$done")
                } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                    // told, the page left as it was; its class alone, a message may name a file of the user's
                    Timber.w("Failed to export the user's data: %s", e.javaClass.name)
                    val why = RestoreTexts.notExported(app, e)
                    if (withContext(Dispatchers.IO) { save.failed() }) {
                        val left = app.getString(R.string.backup_left_damaged)
                        warn(ctx, app.getString(R.string.export_user_data), "$why\n$left", "$left\n$why")
                    } else {
                        app.toast(why, Toast.LENGTH_LONG)
                    }
                }
            }.await()
        }
    }

    // in the application's scope, as [export]: the page gone, a zip cut short is still deleted, and told
    internal fun exportKept(uri: Uri) {
        val ctx = requireContext()
        val app = ctx.applicationContext
        lifecycleScope.withLoadingDialog(ctx) {
            FcitxApplication.getInstance().coroutineScope.async(Dispatchers.Main.immediate) {
                val save = PickedSave(app.contentResolver, uri)
                try {
                    withContext(Dispatchers.IO) { Restores.exportKept(app, save.open()) }
                    val name = withContext(Dispatchers.IO) { runCatching { app.contentResolver.queryFileName(uri) }.getOrNull() }
                    app.toast(app.getString(R.string.user_data_exported, name ?: uri.lastPathSegment.orEmpty()))
                } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                    // its class alone, a message may name a file of the user's
                    Timber.w("Failed to export the kept files: %s", e.javaClass.name)
                    val why = RestoreTexts.notExported(app, e)
                    // a zip cut short is no copy of the old files: not to be taken for one before they are deleted
                    if (withContext(Dispatchers.IO) { save.failed() }) {
                        val left = app.getString(R.string.backup_left_damaged)
                        warn(ctx, app.getString(R.string.restore_kept), "$why\n$left", "$left\n$why")
                    } else {
                        app.toast(why, Toast.LENGTH_LONG)
                    }
                }
            }.await()
        }
    }

    // not to be missed: a dialog while the page is up; a toast shows two lines, so [away] has the warning first
    private fun warn(ctx: Context, title: String, message: String, away: String) {
        if (lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)) {
            dialogs.own(AlertDialog.Builder(ctx).setTitle(title).setMessage(message).setPositiveButton(android.R.string.ok, null).show())
        } else {
            ctx.applicationContext.toast(away, Toast.LENGTH_LONG)
        }
    }

    // the kind told by its content, not its name, which a provider may give otherwise; asked about once it is read
    internal fun picked(uri: Uri) {
        val ctx = requireContext()
        // the restart after a restore would end an import half done, unsaid
        PackImports.busy()?.let { return ctx.toast(it) }
        val open = { ctx.contentResolver.openInputStreamOrThrow(uri) }
        lifecycleScope.withLoadingDialog(ctx) {
            try {
                if (!settled(ctx)) return@withLoadingDialog
                // 学习备份's file: asked and merged as its own page does
                val learned = withContext(Dispatchers.IO) { open().use { withEngineLibrary { ImportedText.isLearningBackup(it.readAtMost(LearningRestore.HEAD)) } } }
                if (learned) return@withLoadingDialog LearningRestore(this@BackupFragment, dialogs, { viewModel.fcitx }).from(uri)
                val read = withContext(Dispatchers.IO) { if (UserDataManager.isPortable(open())) UserDataManager.read(open()) else null }
                if (read == null) {
                    confirm(ctx, R.string.import_user_data, ctx.getString(R.string.confirm_import_user_data)) {
                        replace(ctx) { open().use { UserDataManager.import(it).getOrThrow() }.let { RestoreTexts.layoutsLeft(ctx, it.layoutsLeft) + imported(ctx, it.exportTime) } }
                    }
                } else {
                    confirmRead(ctx, read)
                }
            } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                currentCoroutineContext().ensureActive()
                dialogs.own(ctx.importErrorDialog(RestoreTexts.failed(ctx, e)))
            }
        }
    }

    private fun imported(ctx: Context, time: Long) =
        if (RestoreAtStart.committed(ctx)) ctx.getString(R.string.restore_to_finish) else ctx.getString(R.string.user_data_imported, formatDateTime(time))

    private fun confirmRead(ctx: Context, read: UserDataManager.Read) {
        // an hour unheard from, it would be cleaned away
        val alive = lifecycleScope.launch(Dispatchers.IO) {
            while (true) {
                delay(HEARTBEAT_MS)
                runCatching { read.heartbeat() }
            }
        }
        var restoring = false
        val dialog = confirm(ctx, R.string.import_user_data, RestoreTexts.confirm(ctx, read.preview), read.preview.skip.takeIf { it.isNotEmpty() }?.let { RestoreTexts.skipped(ctx, it) }) {
            restoring = replace(ctx) {
                read.restore()
                imported(ctx, read.preview.created)
            }
        }
        fun gone() {
            alive.cancel()
            if (!restoring) FcitxApplication.getInstance().coroutineScope.launch(Dispatchers.IO) { runCatching { read.discard() } }
        }
        // the page gone as it was read: closed already, no listener is told
        if (dialog.isShowing) dialog.setOnDismissListener { gone() } else gone()
    }

    private fun confirm(ctx: Context, @StringRes title: Int, message: String, details: String? = null, yes: () -> Unit): AlertDialog =
        AlertDialog.Builder(ctx)
            .setIconAttribute(android.R.attr.alertDialogIcon)
            .setTitle(title)
            .setMessage(message)
            .setPositiveButton(android.R.string.ok) { _, _ -> yes() }
            .setNegativeButton(android.R.string.cancel, null)
            .apply { if (details != null) setNeutralButton(R.string.portable_data_skipped_details, null) }
            .show()
            .let(dialogs::own)
            .also { dialog ->
                // over it, which stays
                dialog.getButton(AlertDialog.BUTTON_NEUTRAL)?.setOnClickListener {
                    dialogs.own(AlertDialog.Builder(ctx).setTitle(R.string.portable_data_skipped_details).setMessage(details).setPositiveButton(android.R.string.ok, null).show())
                }
            }

    // what is committed taken on first, its card back or room made since the start; false: still not done, the rows say why
    private suspend fun settled(ctx: Context): Boolean {
        if (!RestoreAtStart.committed(ctx)) return true
        outliving {
            if (closed { Restores.recover() }.didSteps) AppUtil.restart(ctx.applicationContext)
            restartAfterFailedImport({ ClipboardManager.reopenDatabase() }) { HostDaemon.startFcitx() }
        }?.let { throw it }
        refresh()
        return RestoreAtStart.pending == null
    }

    // the start does the rest, a revert of the learning too; a start each time, so that it can be given up after three
    private fun again(ctx: Context) {
        PackImports.busy()?.let { return ctx.toast(it) }
        lifecycleScope.withLoadingDialog(ctx) {
            outliving {
                withContext(Dispatchers.IO) { HostDaemon.stopFcitx() }
                AppUtil.restart(ctx.applicationContext)
            }
        }
    }

    private suspend fun <T> closed(block: () -> T): T = withContext(Dispatchers.IO) {
        // stop fcitx before overwriting, off the main thread: a host stuck starting would read and write them as replaced, so
        // the restore stops there
        if (!HostDaemon.stopFcitx()) errorRuntime(R.string.exception_user_data_host_starting)
        ClipboardManager.closeDatabase()
        block()
    }

    /** [block], which replaces the phone's files, then what it says and a restart; where it throws, all is as it was. False: not begun. */
    private fun replace(ctx: Context, block: () -> String): Boolean {
        // begun while it was asked
        PackImports.busy()?.let {
            ctx.toast(it)
            return false
        }
        lifecycleScope.withLoadingDialog(ctx) {
            outliving {
                ctx.toast(closed(block), Toast.LENGTH_LONG)
                // the toast made before the process ends
                delay(400L)
                AppUtil.restart(ctx.applicationContext)
            }?.let { dialogs.own(ctx.importErrorDialog(RestoreTexts.failed(ctx, it))) }
        }
        return true
    }

    override fun onCreatePreferences(savedInstanceState: Bundle?, rootKey: String?) {
        val ctx = requireContext()
        val screen = preferenceManager.createPreferenceScreen(ctx)
        preferenceScreen = screen
        screen.addPreference(Preference(ctx).apply {
            key = EXPORT_USER_DATA_KEY
            setup(ctx.getString(EXPORT_USER_DATA), ctx.getString(EXPORT_USER_DATA_SUMMARY)) {
                exportTimestamp = System.currentTimeMillis()
                exportLauncher.launch("youmo_${iso8601UTCDateTime(exportTimestamp).replace(':', '-')}.youmobackup")
            }
        })
        importRow = Preference(ctx).apply {
            key = IMPORT_USER_DATA_KEY
            // every file: a renamed backup is no application/zip to the picker; a non-backup is refused by content
            setup(ctx.getString(IMPORT_USER_DATA)) { if (RestoreAtStart.pending == null) importLauncher.launch("*/*") else again(ctx) }
        }
        undoRow = Preference(ctx).apply {
            key = RESTORE_UNDO_KEY
            isEnabled = false
            setup(ctx.getString(RESTORE_UNDO)) { undo?.let(::confirmUndo) }
        }
        abandonRow = Preference(ctx).apply {
            isVisible = false
            setup(ctx.getString(R.string.restore_abandon)) { RestoreAtStart.pending?.let(::confirmAbandon) }
        }
        keptRow = Preference(ctx).apply {
            isVisible = false
            setup(ctx.getString(R.string.restore_kept), ctx.getString(R.string.restore_kept_summary)) { askAboutKept() }
        }
        listOf(importRow, undoRow, abandonRow, keptRow).forEach(screen::addPreference)
    }

    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {
        super.onViewCreated(view, savedInstanceState)
        // once: the view made anew from a page above has no saved state; taken as the import row's pick. With a restore
        // pending the page alone opens: any app can open a file with the exported activity, and only the user restarts
        if (savedInstanceState == null && !asked && RestoreAtStart.pending == null) args.uri?.let { picked(Uri.parse(it)) }
        asked = true
    }

    override fun onStart() {
        super.onStart()
        // the learning's revert ends while the page is open
        RestoreAtStart.changed = { lifecycleScope.launch { if (isAdded) refresh() } }
        refresh()
    }

    override fun onDestroyView() {
        dialogs.dismiss()
        super.onDestroyView()
    }

    override fun onStop() {
        RestoreAtStart.changed = null
        super.onStop()
    }

    private fun refresh() {
        val ctx = requireContext()
        val pending = RestoreAtStart.pending
        importRow.setTitle(if (pending == null) IMPORT_USER_DATA else R.string.restore_again)
        importRow.summary = pending?.let { ctx.getString(RestoreTexts.busy(it)) }
        abandonRow.isVisible = pending?.canAbandon == true
        keptRow.isVisible = RestoreAtStart.keptAside(ctx).isNotEmpty()
        lifecycleScope.launch {
            undo = if (pending != null) null else withContext(Dispatchers.IO) { runCatching { Restores.undoInfo(ctx) }.getOrNull() }
            val info = undo
            undoRow.isEnabled = info?.unavailable == false
            undoRow.summary = when {
                pending != null -> ctx.getString(RestoreTexts.busy(pending))
                info == null -> ctx.getString(R.string.restore_undo_none)
                info.unavailable -> ctx.getString(R.string.restore_undo_unavailable)
                else -> ctx.getString(R.string.restore_undo_summary, formatDateTime(info.time), formatDateTime(info.expires))
            }
        }
    }

    private fun confirmUndo(info: BackupUndoInfo) {
        val ctx = requireContext()
        val learning = if (info.learning == BackupLearningUndo.NOT_UNDONE) ctx.getString(R.string.restore_undo_learning_stays) else ""
        confirm(ctx, RESTORE_UNDO, ctx.getString(R.string.restore_undo_confirm, formatDateTime(info.time), learning)) {
            replace(ctx) {
                // the learning's revert, which needs the engine, is always the next start's
                val left = Restores.undo(ctx.applicationContext).run { stillPending && reason != null }
                ctx.getString(if (left) R.string.restore_to_finish else R.string.restore_undone)
            }
        }
    }

    private fun confirmAbandon(pending: BackupPending) {
        val ctx = requireContext()
        val external = if (pending.reason == "Unavailable") ctx.getString(R.string.restore_abandon_external) else ""
        val message = if (pending.unreadable) ctx.getString(R.string.restore_abandon_unreadable) else ctx.getString(R.string.restore_abandon_confirm, external)
        confirm(ctx, R.string.restore_abandon, message) {
            replace(ctx) { ctx.getString(RestoreTexts.abandoned(Restores.abandon(ctx.applicationContext))) }
        }
    }

    private fun askAboutKept() {
        val ctx = requireContext()
        val dialog = AlertDialog.Builder(ctx)
            .setTitle(R.string.restore_kept)
            .setMessage(R.string.restore_kept_summary)
            .setPositiveButton(R.string.export) { _, _ -> keptLauncher.launch("youmo_old_files.zip") }
            .setNegativeButton(android.R.string.cancel, null)
            .setNeutralButton(R.string.delete) { _, _ ->
                confirm(ctx, R.string.restore_kept, ctx.getString(R.string.restore_kept_delete_confirm)) {
                    lifecycleScope.withLoadingDialog(ctx) {
                        withContext(Dispatchers.IO) { runCatching { Restores.dropKept() } }.onFailure { dialogs.own(ctx.importErrorDialog(RestoreTexts.failed(ctx, it))) }
                        refresh()
                    }
                }
            }
            .show()
        dialogs.own(dialog)
    }

    // hand-drawn here: the search finds them by these
    companion object : SearchablePage {
        @StringRes val EXPORT_USER_DATA = R.string.export_user_data
        @StringRes val EXPORT_USER_DATA_SUMMARY = R.string.export_user_data_summary
        @StringRes val IMPORT_USER_DATA = R.string.import_user_data
        const val EXPORT_USER_DATA_KEY = "export_user_data"
        @StringRes val RESTORE_UNDO = R.string.restore_undo
        const val IMPORT_USER_DATA_KEY = "import_user_data"
        const val RESTORE_UNDO_KEY = "restore_undo"
        private const val HEARTBEAT_MS = 60_000L

        override fun searchEntries(context: Context) = listOf(
            PageEntry(context.getString(EXPORT_USER_DATA), SearchHighlight.PREF + EXPORT_USER_DATA_KEY, summary = context.getString(EXPORT_USER_DATA_SUMMARY)),
            PageEntry(context.getString(IMPORT_USER_DATA), SearchHighlight.PREF + IMPORT_USER_DATA_KEY),
            PageEntry(context.getString(RESTORE_UNDO), SearchHighlight.PREF + RESTORE_UNDO_KEY),
        )
    }
}

/**
 * Restarts fcitx first in any case, then reopens the clipboard if it can (that may throw); the import's error is the one
 * shown. An Error or a cancellation is rethrown.
 */
/**
 * [block], which closes fcitx and the clipboard, in the application's scope: cancelled with its page it would leave the keyboard
 * without fcitx, or the app writing to files since replaced. What it throws, once both are up again.
 */
internal suspend fun outliving(
    scope: CoroutineScope = FcitxApplication.getInstance().coroutineScope,
    reopen: suspend () -> Unit = { restartAfterFailedImport({ ClipboardManager.reopenDatabase() }) { HostDaemon.startFcitx() } },
    block: suspend () -> Unit,
): Exception? = scope.async(Dispatchers.Main.immediate) {
    PackImports.restoring = true
    try {
        block()
        null
    } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
        reopen()
        e
    } finally {
        PackImports.restoring = false
    }
}.await()

internal suspend fun restartAfterFailedImport(reopenClipboard: suspend () -> Unit, startFcitx: () -> Unit) {
    try {
        reopenClipboard()
    } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
        // a CancellationException is an Exception too
        currentCoroutineContext().ensureActive()
        Timber.w(e, "Failed to reopen the clipboard after an import")
    } finally {
        startFcitx()
    }
}
