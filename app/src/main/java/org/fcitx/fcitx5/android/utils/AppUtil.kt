/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2025 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.utils

import android.content.Context
import android.content.Intent
import android.net.Uri
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.host.QuickPhraseBook
import org.fcitx.fcitx5.android.host.QuickPhraseEntry
import org.fcitx.fcitx5.android.scene.keys.ScrollDefaults
import org.fcitx.fcitx5.android.ui.main.ClipFolderActivity
import org.fcitx.fcitx5.android.ui.main.ClipboardEditActivity
import org.fcitx.fcitx5.android.ui.main.MainActivity
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import kotlin.system.exitProcess

object AppUtil {

    fun launchMain(context: Context) = KeyboardPages.open {
        context.startActivity<MainActivity> {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_EXCLUDE_FROM_RECENTS)
        }
    }

    private fun launchMainToDest(context: Context, route: SettingsRoute, packGate: Boolean = false) = KeyboardPages.open {
        context.startActivity<MainActivity> {
            action = Intent.ACTION_RUN
            putExtra(MainActivity.EXTRA_SETTINGS_ROUTE, route)
            if (packGate) putExtra(MainActivity.EXTRA_PACK_GATE, true)
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_EXCLUDE_FROM_RECENTS)
        }
    }

    /** MainActivity is exported, and some routes name any file: only routes [launchMainToDest] sends are opened from an intent. */
    fun isLaunchRoute(route: SettingsRoute) = when (route) {
        SettingsRoute.Keys, SettingsRoute.InputMethodList, SettingsRoute.Theme, SettingsRoute.Packs, SettingsRoute.ToolbarButtons,
        is SettingsRoute.InputMethodConfig, is SettingsRoute.QuickPhrase -> true
        // an unknown one opens the page alone
        is SettingsRoute.KeyList -> true
        is SettingsRoute.ScrollList -> ScrollDefaults.of(route.id) != null
        else -> false
    }

    /** [packGate]: from the keyboard's 需要导入文字包, which takes an unfinished guide to its pack page; the microphone's is not. */
    fun launchMainToPacks(context: Context, packGate: Boolean = false) =
        launchMainToDest(context, SettingsRoute.Packs, packGate)

    fun launchMainToKeyboard(context: Context) =
        launchMainToDest(context, SettingsRoute.Keys)

    /** From a toolbar button's long press. */
    fun launchMainToToolbar(context: Context) =
        launchMainToDest(context, SettingsRoute.ToolbarButtons)

    fun launchMainToInputMethodList(context: Context) =
        launchMainToDest(context, SettingsRoute.InputMethodList)

    /** A scroll list's editor, from its long press menu. */
    fun launchMainToScrollList(context: Context, id: String) =
        launchMainToDest(context, SettingsRoute.ScrollList(id))

    /** The long press of the key [name], from the pencil over it; [layout]: the user's layout it is on. */
    fun launchMainToKeyList(context: Context, name: String, layout: String?) =
        launchMainToDest(context, SettingsRoute.KeyList(name, layout))

    fun launchMainToThemeList(context: Context) =
        launchMainToDest(context, SettingsRoute.Theme)

    fun launchMainToInputMethodConfig(context: Context, uniqueName: String, displayName: String) =
        launchMainToDest(context, SettingsRoute.InputMethodConfig(displayName, uniqueName))

    /** Too-long content is refused here (false): megabyte clips would not fit the Intent (TransactionTooLargeException). */
    fun launchQuickPhraseEditor(
        context: Context,
        entry: QuickPhraseEntry? = null,
        content: String = "",
        key: String = "",
        folder: String = "",
    ): Boolean {
        val text = entry?.content ?: content
        if (text.length > QuickPhraseBook.MAX_CONTENT) {
            context.toast(context.getString(R.string.quick_phrase_too_long_to_save, QuickPhraseBook.MAX_CONTENT))
            return false
        }
        launchMainToDest(
            context,
            SettingsRoute.QuickPhrase(
                edit = true,
                key = entry?.key ?: key,
                content = text,
                existing = entry != null,
                note = entry?.note.orEmpty(),
                folder = entry?.folder ?: folder,
            ),
        )
        return true
    }

    /** 备份全部's file [uri], opened as one from another app is, in place of the guide. */
    fun launchRestore(context: Context, uri: Uri) = context.startActivity(
        Intent(Intent.ACTION_VIEW, uri, context, MainActivity::class.java).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    )

    fun launchClipboardEdit(context: Context, id: Int) = KeyboardPages.open {
        context.startActivity<ClipboardEditActivity> {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            putExtra(ClipboardEditActivity.ENTRY_ID, id)
        }
    }

    /** To name a folder of 收藏: a new one, the entry [keep] or the favourite [move] to go in it, or [rename] anew. */
    fun launchClipFolder(context: Context, keep: Int? = null, move: Int? = null, rename: String? = null) = KeyboardPages.open {
        context.startActivity<ClipFolderActivity> {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            keep?.let { putExtra(ClipFolderActivity.KEEP, it) }
            move?.let { putExtra(ClipFolderActivity.MOVE, it) }
            rename?.let { putExtra(ClipFolderActivity.RENAME, it) }
        }
    }

    fun exit() {
        exitProcess(0)
    }

    /** Kills the process after asking for the settings again; in the background it only ends, as Android 10+ blocks background starts. */
    fun restart(context: Context) {
        context.startActivity<MainActivity> {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK)
        }
        exit()
    }
}
