/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.layout

import androidx.annotation.VisibleForTesting
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.data.theme.ThemePackFiles
import org.fcitx.fcitx5.android.engine.rs.Answer
import org.fcitx.fcitx5.android.engine.rs.LayoutDrawn
import org.fcitx.fcitx5.android.input.keyboard.CustomChoice
import org.fcitx.fcitx5.android.input.layout.CustomLayoutChoices
import org.fcitx.fcitx5.android.input.layout.CustomLayoutFiles
import org.fcitx.fcitx5.android.input.layout.LayoutImport
import org.fcitx.fcitx5.android.scene.layout.LayoutCheck
import timber.log.Timber
import java.io.File
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

/**
 * The user's layouts as keyboards: each as its file reads ([CustomLayouts.read]), kept by mtime and size so a
 * replaced file is reread ([CustomChoice.stamp]). Asked on the main and fcitx threads: one stat a call when unchanged.
 */
object CustomKeyboards {
    private class Kept(val read: CustomLayouts.Read, val choice: CustomChoice?, val problems: List<LayoutCheck.Finding>)

    private val kept = HashMap<String, Kept>()

    @VisibleForTesting
    var dir: () -> File = { CustomLayouts.dir() }
        set(value) {
            field = value
            forget()
            forgetListed()
        }

    // written by the lister alone; a listing begun before a [changed] is dropped, so a slow stale one never overwrites a newer
    @Volatile
    private var listed: List<CustomChoice>? = null

    private val generation = AtomicInteger()

    // a listing's result kept only where none came since
    private val listing = Any()

    // one thread, so a list asked after a change ends after one begun before it
    private val lister by lazy { Executors.newSingleThreadExecutor { r -> Thread(r, LISTER).apply { isDaemon = true } } }

    /** Its `min-app=`s (a dev build: any). */
    val appVersion: String get() = LayoutImport.appVersion(ThemePackFiles.minAppVersion(BuildConfig.VERSION_NAME))

    /** [CustomChoice.drawn] false where refused; null where there is no such file, it does not read or the engine did not load. */
    fun choice(id: String): CustomChoice? = kept(id)?.choice

    /** As last read; empty where drawn or unreadable. */
    fun problems(id: String): List<LayoutCheck.Finding> = kept(id)?.problems.orEmpty()

    /** By table, those of its keys [id] lacks, for 用在… to say; none where it is no layout for letters or not drawn. */
    fun tableLacks(id: String): Map<String, String> = (kept(id)?.read?.drawn as? LayoutDrawn.Done)?.tables.orEmpty()

    /** As it was chosen by its file at [stamp], for its keyboard; null where that is gone or replaced since. */
    fun drawn(id: String, stamp: String): Answer<LayoutDrawn>? =
        kept(id)?.takeIf { it.choice?.stamp == stamp }?.read?.drawn?.let { Answer.Of(it) }

    @Synchronized
    private fun kept(id: String): Kept? {
        val read = fileOf(id)?.let(CustomLayouts::read) ?: return null.also { kept.remove(id) }
        return kept[id]?.takeIf { it.read === read } ?: make(id, read).also { kept[id] = it }
    }

    private fun make(id: String, read: CustomLayouts.Read): Kept {
        val not = read.drawn as? LayoutDrawn.Not
        if (not != null) Timber.w("layout %s not drawn: %s", id, not)
        return Kept(read, read.drawn?.let { CustomLayoutChoices.of(it, "${read.modified}-${read.size}") }, not?.findings.orEmpty())
    }

    /** Reads each new or changed file (thumbnail made, checked): off the main thread where many. */
    fun all(): List<CustomChoice> = CustomLayouts.list(dir()).mapNotNull { choice(it.id) }

    /** No file touched: what each input start asks. Empty till first listed, which this starts; relisted on [changed]. */
    fun listed(): List<CustomChoice> = listed ?: emptyList<CustomChoice>().also { relist() }

    /** Off the main thread: as the keyboard starts, and after a change. */
    fun relist() {
        lister.execute {
            val asked = generation.get()
            runCatching { all() }
                .onSuccess { synchronized(listing) { if (generation.get() == asked) listed = it } }
                .onFailure { Timber.w(it, "layouts not listed") }
        }
    }

    /** Relisted off the main thread where [folder] is ours. */
    fun changed(folder: File) {
        if (runCatching { dir() }.getOrNull() != folder) return
        forgetListed()
        relist()
    }

    private fun forgetListed() = synchronized(listing) {
        generation.incrementAndGet()
        listed = null
    }

    /** Not on the lister, which would wait on itself. */
    @VisibleForTesting
    fun awaitListed() {
        check(Thread.currentThread().name != LISTER) { "awaitListed on the lister thread" }
        lister.submit {}.get(LISTED_WAIT_S, TimeUnit.SECONDS)
    }

    /** Null where there is none or it does not read. */
    fun text(id: String): String? = fileOf(id)?.takeIf { it.isFile }?.let(CustomLayouts::text)

    // null for an id no file can have (a restored or hand-edited pref: fileName would throw, on the fcitx thread too)
    private fun fileOf(id: String): File? =
        id.takeIf(CustomLayoutFiles::validId)?.let { File(dir(), CustomLayoutFiles.fileName(it)) }

    /** Reread next asked (a test; a layout deleted). */
    @Synchronized
    fun forget(id: String? = null) {
        if (id == null) kept.clear() else kept.remove(id)
        CustomLayouts.forgetRead(id?.let { File(dir(), CustomLayoutFiles.fileName(it)) })
    }

    private const val LISTED_WAIT_S = 10L

    private const val LISTER = "custom-layouts"
}
