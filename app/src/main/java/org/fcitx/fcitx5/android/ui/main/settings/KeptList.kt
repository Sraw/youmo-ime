/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.net.Uri
import androidx.fragment.app.Fragment
import androidx.lifecycle.lifecycleScope
import androidx.navigation.fragment.findNavController
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.daemon.HostConnection
import org.fcitx.fcitx5.android.ui.common.BaseDynamicListUi
import org.fcitx.fcitx5.android.utils.appContext
import org.fcitx.fcitx5.android.utils.toast
import timber.log.Timber
import java.io.IOException
import java.io.OutputStream

/**
 * [page]'s rows [T] out of a file [F] the keyboard writes too: read as the page is made, saved over the keyboard's
 * meanwhile deletions as it is left and read again as it returns, so an edit never restores them.
 */
internal class KeptList<T, F : Any>(
    private val page: Fragment,
    private val name: String,
    private val ui: () -> BaseDynamicListUi<T>,
    // throws where the file is not to be shown, so as not to be saved over
    private val load: () -> F,
    private val rows: (F) -> List<T>,
    // answers what the file then has
    private val saveOver: (base: F, rows: List<T>) -> F,
    // a dialog is open on a row as it is now
    private val busy: () -> Boolean = { false },
    private val refused: (IOException) -> Unit = { appContext.toast(it) },
) {
    /** False till read, or when unreadable: nothing saved over it. */
    var readable = false
        private set

    // an import or export delivered before it ends waits on it
    private var read: Job? = null

    /** The file as last read or saved. */
    lateinit var base: F
        private set

    // the list as last read or saved
    private var kept = emptyList<T>()

    private var saving: Deferred<Boolean>? = null

    private val edited get() = ui().entries != kept

    /** The page's view is another: what it lists is read anew. */
    fun forget() {
        readable = false
    }

    fun read(then: () -> Unit) {
        read = page.viewLifecycleOwner.lifecycleScope.launch {
            val file = try {
                withContext(Dispatchers.IO) { load() }
            } catch (e: IOException) {
                Timber.w(e, name)
                page.requireContext().toast(e)
                page.findNavController().popBackStack()
                return@launch
            }
            show(file)
            readable = true
            ui().updateFAB()
            // import and export too: one before the read would export nothing, or be lost
            page.requireActivity().invalidateMenu()
            then()
        }
    }

    // not added: an add offered an undo that deleted what was read
    private fun show(file: F) {
        base = file
        kept = rows(file)
        if (edited) ui().showAll(kept)
    }

    private fun onceRead(what: String, act: suspend () -> Unit) {
        val ctx = page.requireContext()
        page.lifecycleScope.launch {
            read?.join()
            // the read failed and the page is left, or its view went with the read
            if (readable) ctx.showingFileErrors("$name $what") { act() }
        }
    }

    fun import(uri: Uri, take: suspend (text: String) -> Unit) = onceRead("import") {
        val ctx = page.requireContext()
        take(withContext(Dispatchers.IO) { importedText(ctx, ctx.contentResolver.openInputStreamOrThrow(uri).use { it.readImported() }) })
    }

    fun export(uri: Uri, write: (base: F, rows: List<T>, to: OutputStream) -> Unit) = onceRead("export") {
        // a copy: written on another thread while the list may change
        val (file, listed) = base to ui().entries.toList()
        page.requireContext().exportTo(uri) { write(file, listed, it) }
    }

    /** In `onStop`. */
    fun save(connection: () -> HostConnection) {
        if (!readable || !edited) return
        val (file, before, now) = Triple(base, kept, ui().entries.toList())
        kept = now
        // outlives the page, whose scope leaving cancels; begun at once: a recreated page reads the file next
        val saved = FcitxApplication.getInstance().coroutineScope.async(Dispatchers.Main.immediate) {
            try {
                base = withContext(Dispatchers.IO) { saveOver(file, now) }
                true
            } catch (e: IOException) {
                Timber.w(e, name)
                // the fragment may be gone by now
                refused(e)
                // still shown as edited: saved again at the next leave
                if (kept === now) kept = before
                false
            }
        }
        saving = saved
        // checked now, while the page has it
        val fcitx = connection()
        fcitx.lifecycleScope.launch(Dispatchers.Main.immediate) {
            fcitx.runOnReady<Unit> { if (saved.await()) reloadEngine() }
        }
    }

    /** In `onStart`. Shown only if the user changed nothing since: else the rows would restore what the keyboard deleted. */
    fun readAgain() {
        fun hold() = !readable || edited || busy()
        if (hold()) return
        page.viewLifecycleOwner.lifecycleScope.launch {
            saving?.await()
            val file = try {
                withContext(Dispatchers.IO) { load() }
            } catch (e: IOException) {
                Timber.w(e, "$name: read again")
                return@launch
            }
            if (!hold()) show(file)
        }
    }
}
