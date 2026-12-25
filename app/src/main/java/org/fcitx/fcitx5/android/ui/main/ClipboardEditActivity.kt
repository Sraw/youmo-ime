/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main

import android.app.Activity
import android.app.ActivityManager
import android.app.AlertDialog
import android.content.Intent
import android.os.Bundle
import android.view.Gravity
import android.view.inputmethod.InputMethodManager
import android.widget.EditText
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.clipboard.ClipboardManager
import org.fcitx.fcitx5.android.data.clipboard.db.ClipboardEntry
import org.fcitx.fcitx5.android.databinding.ActivityClipboardEditBinding
import org.fcitx.fcitx5.android.utils.appContext
import org.fcitx.fcitx5.android.utils.clipboardManager
import org.fcitx.fcitx5.android.utils.inputMethodManager
import org.fcitx.fcitx5.android.utils.str
import org.fcitx.fcitx5.android.utils.toast
import timber.log.Timber

class ClipboardEditActivity : Activity() {

    private val scope: CoroutineScope = MainScope()

    private lateinit var editText: EditText

    private var entryId: Int = -1

    private var sensitive = false

    /** The entry's own text; null till read. */
    private var was: String? = null

    // as it was when made again, till the entry is read
    private var changedBefore = false

    private val changed get() = was?.let { editText.str != it } ?: changedBefore

    private var asked: AlertDialog? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.attributes.gravity = Gravity.TOP
        val binding = ActivityClipboardEditBinding.inflate(layoutInflater).apply {
            editText = clipboardEditText
            clipboardEditCancel.setOnClickListener { leave() }
            clipboardEditOk.setOnClickListener { finishEditing() }
            clipboardEditCopy.setOnClickListener { finishEditing(copy = true) }
        }
        setContentView(binding.root)
        // a tap beside the window closes it without a word
        setFinishOnTouchOutside(false)
        inputMethodManager.showSoftInput(editText, InputMethodManager.SHOW_IMPLICIT)
        changedBefore = savedInstanceState?.getBoolean(CHANGED) == true
        // made again: the box brings back what was typed
        show(intent.getIntExtra(ENTRY_ID, -1), fill = savedInstanceState == null)
    }

    private fun finishEditing(copy: Boolean = false) {
        val str = editText.str
        val id = entryId
        val hidden = sensitive
        // the app's scope: onDestroy cancels this one, losing the edit
        launchOutlivingPage("clipboard edit") {
            val edited = ClipboardManager.updateText(id, str)
            if (copy && edited != ClipboardManager.Edited.Blank) {
                copyingClip({
                    Timber.w(it, "clipboard edit copy")
                    // not its message, the binder's "TransactionTooLargeException: data parcel size N bytes"
                    appContext.toast(R.string.clipboard_copy_too_large)
                }) {
                    appContext.clipboardManager.setPrimaryClip(ClipboardEntry.clipOf(str, hidden))
                }
            }
            when (edited) {
                ClipboardManager.Edited.Saved -> finish()
                ClipboardManager.Edited.Blank -> editText.error = getString(R.string._cannot_be_empty, getString(R.string.clipboard_edit_text_hint))
                // left open: what was typed is nowhere else
                ClipboardManager.Edited.Gone -> appContext.toast(R.string.clipboard_entry_gone)
                ClipboardManager.Edited.NotWritten -> appContext.toast(R.string.clipboard_not_written)
            }
        }
    }

    /** [then] at once, or once the user drops what was typed. */
    private fun dropping(then: () -> Unit) {
        asked?.dismiss()
        if (!changed) return then()
        asked = AlertDialog.Builder(this)
            .setMessage(R.string.quick_phrase_discard_confirm)
            .setNegativeButton(R.string.quick_phrase_keep_editing, null)
            .setPositiveButton(R.string.quick_phrase_discard) { _, _ -> then() }
            .show()
    }

    private fun leave() = dropping(::finish)

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() = leave()

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        val id = intent.getIntExtra(ENTRY_ID, -1)
        if (id == entryId && changed) return
        dropping {
            setIntent(intent)
            show(id, fill = true)
        }
    }

    private fun show(id: Int, fill: Boolean) {
        entryId = id
        scope.launch {
            val entry = ClipboardManager.get(id)
            sensitive = entry?.sensitive == true
            was = entry?.text.orEmpty()
            if (fill && entry != null) editText.setText(entry.text)
        }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putBoolean(CHANGED, changed)
    }

    override fun onStop() {
        super.onStop()
        if (isChangingConfigurations) return
        if (!changed) return finish()
        // the way back to what was typed; a password's stays out of the recent apps, 编辑 there opens it again
        if (!sensitive) getSystemService(ActivityManager::class.java).appTasks.forEach { if (it.taskInfo?.taskId == taskId) it.setExcludeFromRecents(false) }
    }

    override fun onDestroy() {
        asked?.dismiss()
        super.onDestroy()
        scope.cancel()
    }

    companion object {
        const val ENTRY_ID = "id"
        private const val CHANGED = "changed"
    }
}

/** A clip too big for a binder transaction is the user's text, not a bug: shown, not crashed on (which takes the keyboard too). */
internal fun copyingClip(onRefused: (RuntimeException) -> Unit, copy: () -> Unit) {
    try {
        copy()
    } catch (@Suppress("TooGenericExceptionCaught") e: RuntimeException) {
        onRefused(e)
    }
}
