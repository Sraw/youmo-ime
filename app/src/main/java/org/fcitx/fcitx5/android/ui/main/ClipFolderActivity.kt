/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main

import android.content.Intent
import android.os.Bundle
import android.view.Gravity
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import androidx.activity.ComponentActivity
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.clipboard.ClipboardManager
import org.fcitx.fcitx5.android.data.clipboard.FolderNamed
import org.fcitx.fcitx5.android.databinding.ActivityClipFolderBinding
import org.fcitx.fcitx5.android.host.QuickPhraseBook
import org.fcitx.fcitx5.android.input.clipboard.saidOf
import org.fcitx.fcitx5.android.utils.appContext
import org.fcitx.fcitx5.android.utils.inputMethodManager
import org.fcitx.fcitx5.android.utils.str
import org.fcitx.fcitx5.android.utils.toast

/** Names a folder of the clipboard's 收藏, which the keyboard cannot type into itself: [RENAME] anew, or a new one, the entry [KEEP] or the favourite [MOVE] put in it. */
class ClipFolderActivity : ComponentActivity() {

    private lateinit var binding: ActivityClipFolderBinding

    private val renamed get() = intent.getStringExtra(RENAME)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.attributes.gravity = Gravity.TOP
        binding = ActivityClipFolderBinding.inflate(layoutInflater)
        setContentView(binding.root)
        binding.clipFolderCancel.setOnClickListener { finish() }
        binding.clipFolderOk.setOnClickListener { save() }
        binding.clipFolderName.setOnEditorActionListener { _, action, _ ->
            if (action == EditorInfo.IME_ACTION_DONE) save()
            action == EditorInfo.IME_ACTION_DONE
        }
        show(typed = savedInstanceState != null)
        inputMethodManager.showSoftInput(binding.clipFolderName, InputMethodManager.SHOW_IMPLICIT)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        show(typed = false)
    }

    /** [typed]: made again, the box brings back what was typed. */
    private fun show(typed: Boolean) {
        setTitle(if (renamed == null) R.string.clip_folder_new else R.string.clip_folder_rename)
        if (typed) return
        binding.clipFolderName.run {
            setText(renamed.orEmpty())
            setSelection(length())
            error = null
        }
    }

    private fun save() {
        if (!binding.clipFolderOk.isEnabled) return
        binding.clipFolderOk.isEnabled = false
        val name = binding.clipFolderName.str
        val old = renamed
        val keep = entry(KEEP)
        val move = entry(MOVE)
        launchOutlivingPage("clipboard folder") {
            val named = if (old == null) ClipboardManager.newFolder(name, keep, move) else ClipboardManager.renameFolder(old, name)
            binding.clipFolderOk.isEnabled = true
            val wrong = when (named.said) {
                FolderNamed.Said.Done -> null
                FolderNamed.Said.There -> getString(R.string.clip_folder_exists)
                FolderNamed.Said.Reserved -> getString(R.string.quick_phrase_folder_reserved, name.trim())
                FolderNamed.Said.Invalid -> getString(R.string.clip_folder_invalid, QuickPhraseBook.MAX_FOLDER)
                FolderNamed.Said.Gone -> getString(R.string.clip_folder_gone)
                FolderNamed.Said.Unwritten -> getString(R.string.clipboard_not_written)
            }
            if (wrong != null) {
                // closed meanwhile, its box is seen by nobody
                if (isFinishing || isDestroyed) appContext.toast(wrong) else binding.clipFolderName.error = wrong
                return@launchOutlivingPage
            }
            named.kept?.let { appContext.toast(saidOf(it, named.name)) }
            finish()
        }
    }

    private fun entry(extra: String) = intent.takeIf { it.hasExtra(extra) }?.getIntExtra(extra, 0)

    // left for another app: no window waits in the background for a name
    override fun onStop() {
        super.onStop()
        if (!isChangingConfigurations) finish()
    }

    companion object {
        const val KEEP = "keep"
        const val MOVE = "move"
        const val RENAME = "rename"
    }
}
