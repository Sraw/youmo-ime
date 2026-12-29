/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 */
package org.fcitx.fcitx5.android.ui.main.settings.behavior

import android.content.Context
import androidx.annotation.StringRes
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupFailure
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupHow
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupKind
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupLacks
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupPending
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupPreview
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupSkip
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupSkipReason
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupWhy
import org.fcitx.fcitx5.android.engine.rs.ffi.settingTitles
import org.fcitx.fcitx5.android.utils.formatDateTime
import timber.log.Timber

/** What a restore says of itself: before it, refused, and not done. */
internal object RestoreTexts {

    fun confirm(ctx: Context, p: BackupPreview): String {
        val time = formatDateTime(p.created)
        val note = ctx.getString(R.string.portable_undo_note)
        val skipped = p.skip.sumOf { it.count }.toInt()
        val skips = if (skipped > 0) ctx.getString(R.string.portable_will_skip, skipped) else ""
        if (p.androidSame) return ctx.getString(R.string.confirm_import_android_backup, p.version, time, skips, note)
        val items = listOf(
            BackupHow.REPLACE to R.string.portable_will_replace, BackupHow.CLEAR to R.string.portable_will_clear, BackupHow.MERGE to R.string.portable_will_merge,
        ).joinToString("") { (how, text) ->
            // the settings it has are written over the phone's, the others of which stay
            val kinds = p.restore.filter { (if (it.kind == BackupKind.SETTINGS) BackupHow.REPLACE else it.how) == how }.map { it.kind }.distinct()
            if (kinds.isEmpty()) "" else ctx.getString(text, kinds.joinToString(ctx.getString(R.string.portable_item_separator)) { ctx.getString(name(it)) })
        }
        val from = ctx.getString(
            when (p.platform) {
                "android" -> R.string.portable_from_android
                "ios" -> R.string.portable_from_ios
                "ohos" -> R.string.portable_from_ohos
                "windows" -> R.string.portable_from_windows
                "macos" -> R.string.portable_from_macos
                "linux" -> R.string.portable_from_linux
                else -> R.string.portable_from_other
            },
        )
        return ctx.getString(R.string.confirm_import_portable_data, from, p.version, time, items + skips, note)
    }

    fun skipped(ctx: Context, skips: List<BackupSkip>): String = skips.joinToString("\n") { skip ->
        val count = skip.count.toInt()
        val kind = ctx.getString(name(skip.kind))
        val line = when (skip.reason) {
            BackupSkipReason.SETTING_HIDDEN -> ctx.getString(R.string.skip_setting_hidden, count)
            BackupSkipReason.UNKNOWN_SETTING -> ctx.getString(R.string.skip_unknown_setting, count)
            BackupSkipReason.BAD_VALUE -> ctx.getString(R.string.skip_bad_value, count)
            BackupSkipReason.THEME_MISSING -> ctx.getString(R.string.skip_theme_missing, count)
            BackupSkipReason.NEWER_ITEM -> ctx.getString(R.string.skip_newer, kind)
            BackupSkipReason.BAD_ITEM -> ctx.getString(R.string.skip_bad_item, kind)
            BackupSkipReason.TOO_MANY -> ctx.getString(R.string.skip_too_many, kind)
            // the learning is always within reach on Android
            BackupSkipReason.NOT_ON_THIS_PLATFORM, BackupSkipReason.NO_LEARNING_ACCESS -> ctx.getString(R.string.skip_not_on_platform, kind)
        }
        // a setting's key is no name for the user
        val names = if (skip.kind == BackupKind.SETTINGS) settingTitles(skip.examples, english = ctx.resources.configuration.locales[0].language != "zh") else skip.examples
        if (names.isEmpty()) line else "$line (${names.joinToString(", ")}${if (skip.count > names.size) "…" else ""})"
    }

    /** Before the rest: a toast shows two lines. */
    fun layoutsLeft(ctx: Context, names: List<String>): String =
        if (names.isEmpty()) "" else ctx.getString(R.string.restore_layouts_left, names.joinToString(ctx.getString(R.string.portable_item_separator))) + "\n"

    /** What a restore of the backup just made will lack, a line each; a setting only on another platform: Android has its file whole. */
    fun lacks(ctx: Context, lacks: List<BackupLacks>): String = lacks.filter { it.kind != BackupKind.SETTINGS || it.why == BackupWhy.BAD_VALUE }.joinToString("\n") {
        val what = "${ctx.getString(name(it.kind))} (${it.what.trimEnd('/').substringAfterLast('/')})"
        when {
            it.kind == BackupKind.SETTINGS -> ctx.getString(R.string.backup_lacks_setting, setting(ctx, it.what))
            it.kind == BackupKind.FAVORITES -> ctx.getString(R.string.backup_lacks_favorites, it.what)
            // not in the file at all
            it.kind == BackupKind.LEARNING -> ctx.getString(R.string.backup_lacks_learning_too_big, what)
            it.why == BackupWhy.TOO_BIG -> ctx.getString(R.string.backup_lacks_too_big, what)
            else -> ctx.getString(R.string.backup_lacks_name, what)
        }
    }

    // those a backup may find too long, as their page names them
    private fun setting(ctx: Context, key: String): String = when (key) {
        "key_swipes" -> ctx.getString(R.string.long_press_characters)
        "key_lists" -> ctx.getString(R.string.long_press_lists)
        "scroll_lists" -> ctx.getString(R.string.scroll_lists)
        else -> key
    }

    fun notExported(ctx: Context, e: Throwable): String = when (e) {
        is BackupFailure -> ctx.getString(
            when (e) {
                is BackupFailure.Busy -> R.string.restore_busy
                is BackupFailure.NoRoom -> R.string.export_user_data_no_room
                is BackupFailure.Unavailable -> R.string.export_user_data_unavailable
                is BackupFailure.TooBig, is BackupFailure.TooManyEntries -> R.string.export_user_data_too_big
                else -> R.string.export_user_data_failed
            },
        )
        else -> e.localizedMessage ?: e.javaClass.name
    }

    @StringRes
    private fun name(kind: BackupKind?): Int = when (kind) {
        BackupKind.SETTINGS -> R.string.backup_item_settings
        BackupKind.INPUT_METHODS -> R.string.backup_item_input_methods
        BackupKind.LEARNING -> R.string.backup_item_learning
        BackupKind.ENGLISH_BLOCKED -> R.string.backup_item_english_blocked
        BackupKind.CUSTOM_PHRASE -> R.string.backup_item_custom_phrase
        BackupKind.COMMON_WORDS -> R.string.backup_item_common_words
        BackupKind.RARE_CHARS -> R.string.backup_item_rare_chars
        BackupKind.VOICE_WRITING -> R.string.backup_item_voice_writing
        BackupKind.AUX_CODE -> R.string.backup_item_aux_code
        BackupKind.SHUANGPIN -> R.string.backup_item_shuangpin
        BackupKind.QUICK_PHRASE -> R.string.backup_item_quick_phrase
        BackupKind.QUICK_PHRASE_STATE -> R.string.backup_item_quick_phrase_state
        BackupKind.DICTIONARY -> R.string.backup_item_dictionary
        BackupKind.FCITX_CONFIG -> R.string.backup_item_fcitx_config
        BackupKind.THEME -> R.string.backup_item_theme
        BackupKind.LAYOUT -> R.string.backup_item_layout
        BackupKind.FAVORITES -> R.string.backup_item_favorites
        BackupKind.ANDROID -> R.string.backup_item_android
        null -> R.string.backup_item_other
    }

    fun failed(ctx: Context, e: Throwable): String = when (e) {
        is BackupFailure.CrossVolume -> ctx.getString(R.string.exception_portable_cross_volume, e.item)
        is BackupFailure.Unwritable -> ctx.getString(R.string.exception_portable_unwritable, e.item)
        is BackupFailure -> ctx.getString(
            when (e) {
                is BackupFailure.NotABackup -> R.string.exception_user_data_not_a_backup
                is BackupFailure.NewerFormat -> R.string.exception_portable_newer
                is BackupFailure.Corrupt, is BackupFailure.BadPath -> R.string.exception_portable_corrupt
                is BackupFailure.TooBig -> R.string.exception_user_data_too_big
                // the .youmobackup reader's limit (backup crate limits::ENTRIES), not the old zip's 100,000
                is BackupFailure.TooManyEntries -> R.string.exception_portable_too_many_entries
                is BackupFailure.NoRoom -> R.string.exception_user_data_no_room
                is BackupFailure.Busy -> R.string.restore_busy
                is BackupFailure.ReadAgain -> R.string.exception_portable_read_again
                is BackupFailure.NothingToUndo -> R.string.restore_undo_none
                is BackupFailure.Unavailable -> R.string.exception_portable_unavailable
                else -> R.string.exception_portable_io
            },
        )
        // no stack in a dialog: internal names and paths, of no use to the user
        else -> e.localizedMessage ?: ctx.getString(R.string.exception_portable_io).also { Timber.w("restore failed: %s", e.javaClass.name) }
    }

    /** Why neither a restore nor an undo can be made now. */
    @StringRes
    fun busy(p: BackupPending): Int = when {
        p.abandoning -> if (p.reason == "NoRoom") R.string.restore_abandon_busy_no_room else R.string.restore_abandon_busy
        p.reason == "Unavailable" -> R.string.restore_busy_unavailable
        p.reason == "NoRoom" -> R.string.restore_busy_no_room
        else -> R.string.restore_busy
    }

    fun abandoned(p: BackupPending): Int = when {
        p.stillPending -> busy(p)
        p.kept.isNotEmpty() -> R.string.restore_abandoned_kept
        p.notBack.any { it == "settings" || it == "input-methods" } -> R.string.restore_abandoned_settings_stay
        else -> R.string.restore_abandoned
    }
}
