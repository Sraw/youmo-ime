/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.layout

import android.content.Context
import androidx.annotation.VisibleForTesting
import org.fcitx.fcitx5.android.engine.rs.Answer
import org.fcitx.fcitx5.android.engine.rs.LayoutDrawn
import org.fcitx.fcitx5.android.engine.rs.SceneFiles
import org.fcitx.fcitx5.android.engine.rs.ThemeSource
import org.fcitx.fcitx5.android.input.keyboard.canvas.BuiltInLayouts
import org.fcitx.fcitx5.android.input.layout.CustomLayoutFiles
import org.fcitx.fcitx5.android.input.layout.LayoutImport
import org.fcitx.fcitx5.android.input.layout.LayoutThumbnail
import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.layout.Include
import org.fcitx.fcitx5.android.scene.layout.Layout
import org.fcitx.fcitx5.android.scene.layout.LayoutCheck
import org.fcitx.fcitx5.android.utils.appContext
import timber.log.Timber
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap

/** Every file is untrusted: what breaks reading or checking one makes it unreadable, never a crash. */
object CustomLayouts {
    const val DIR = "layouts"

    private const val SAVING = ".saving"

    private const val SAVING_LEFT_MS = 60_000L

    fun dir(context: Context = appContext): File = File(context.filesDir, DIR)

    /**
     * A file and what the engine says of it, asked once while the file is unchanged: its list, its choice and its keyboard
     * are all of this one answer. [drawn] null: does not read, or the engine did not load ([noLibrary]).
     */
    class Read(val modified: Long, val size: Long, id: String, answer: Answer<LayoutDrawn>?) {
        val noLibrary: Boolean = answer is Answer.NoLibrary

        // a file of another id is not this layout (renamed by hand)
        val drawn: LayoutDrawn? = answer?.orNull()?.takeIf { it.shown?.layout?.id == id }
    }

    // the main thread waits only for a file just being read, not for a list of them
    private val reads = ConcurrentHashMap<String, Read>()

    /** Null: no such file. */
    fun read(file: File): Read? {
        val modified = file.lastModified()
        val size = file.length()
        val id = CustomLayoutFiles.idOf(file.name)
        if (id == null || !file.isFile) {
            reads.remove(file.path)
            return null
        }
        return reads.compute(file.path) { _, last ->
            last?.takeIf { it.modified == modified && it.size == size } ?: Read(modified, size, id, text(file)?.let { drawn(id, it) }).also {
                if (it.drawn == null) Timber.w("layout %s does not read", id)
            }
        }
    }

    /** A user's layout's text as the keyboard draws it, refused where this version does not. */
    fun drawn(id: String, text: String): Answer<LayoutDrawn> = SceneFiles.layoutDrawn(id, text, SceneFiles.From.OWN, CustomKeyboards.appVersion)

    /** [shown] null: does not read, or includes what is not the app's; shown so and only deleted. */
    class Entry(val id: String, val file: File, val modified: Long, val size: Long, private val read: Read, val cells: List<LayoutThumbnail.Cell>) {
        val shown: LayoutDrawn.Done? get() = read.drawn?.shown?.takeIf(::whole)
        val layout: Layout? get() = shown?.layout

        val noLibrary: Boolean get() = read.noLibrary

        /** Hidden characters ([LayoutCheck.hidden]) left out, its id where nothing is left. */
        val name: String get() = layout?.name?.let(LayoutCheck::plain)?.takeIf { it.isNotBlank() } ?: id
        val family: String? get() = layout?.family
    }

    private fun whole(d: LayoutDrawn.Done) = d.layout.parts.all { it !is Include || it.src in d.fragments }

    // by path, as last listed
    private val kept = HashMap<String, Entry>()

    /** A minute-old `.saving` left by a kill is deleted (one being written is younger, and under this lock). */
    @Synchronized
    fun list(dir: File = dir()): List<Entry> {
        val files = dir.listFiles().orEmpty()
        val now = System.currentTimeMillis()
        files.filter { it.name.endsWith(SAVING) && now - it.lastModified() > SAVING_LEFT_MS }.forEach { it.delete() }
        val layouts = files.filter { it.isFile && CustomLayoutFiles.idOf(it.name) != null }
        val paths = layouts.map { it.path }.toSet()
        kept.keys.retainAll(paths)
        reads.keys.retainAll(paths)
        return layouts.mapNotNull { f ->
            val read = read(f) ?: return@mapNotNull null
            kept[f.path]?.takeIf { it.modified == read.modified && it.size == read.size } ?: entry(f, read).also { kept[f.path] = it }
        }.sortedWith(compareBy({ it.name }, { it.id }))
    }

    private fun entry(f: File, read: Read): Entry {
        val cells = if (read.drawn == null) null else text(f)?.let { SceneFiles.layoutCells(it).orNull() }
        return Entry(CustomLayoutFiles.idOf(f.name)!!, f, read.modified, read.size, read, cells.orEmpty())
    }

    /** Every file's text, those of [first] ids first, one that is no text left out; null where the directory or a file could not be read. */
    fun texts(first: Set<String>, dir: File = dir()): List<String>? {
        val files = dir.listFiles() ?: return if (dir.exists()) null else emptyList()
        val ids = files.mapNotNull { f -> CustomLayoutFiles.idOf(f.name)?.takeUnless { f.isDirectory }?.let { it to f } }
        return try {
            ids.sortedWith(compareBy({ it.first !in first }, { it.first }))
                .mapNotNull { (_, f) -> (f.inputStream().use { CustomLayoutFiles.read(it) } as? CustomLayoutFiles.Read.Text)?.text }
        } catch (e: IOException) {
            Timber.w(e, "layouts unread")
            null
        }
    }

    /** Whether [texts] is null for [file]: not read for now, not one that is no text. */
    fun holdsBack(file: File): Boolean = runCatching { file.inputStream().use { CustomLayoutFiles.read(it) } }.isFailure

    fun text(file: File): String? =
        runCatching { file.inputStream().use { CustomLayoutFiles.read(it) } }
            .onFailure { Timber.w(it, "layout %s unread", file.name) }.getOrNull()
            .let { (it as? CustomLayoutFiles.Read.Text)?.text }

    /** The app's own, for the skins, which are still converted in Kotlin (AndroidSkinCodec). */
    val sources: LayoutCheck.Sources by lazy {
        val app = BuiltInLayouts(appContext)
        val texts = BuiltInLayouts.RAW.keys.associateWith { app.text(it).orEmpty() }
        LayoutCheck.Sources(texts.filterKeys { it !in BuiltInLayouts.FRAGMENTS }, texts.filterKeys { it in BuiltInLayouts.FRAGMENTS })
    }

    sealed interface Opened {
        data object TooBig : Opened

        data object NotText : Opened

        /** The engine did not load: nothing is said of the file. */
        data object NoEngine : Opened

        /** [drawn]: as the keyboard will, of one to confirm. */
        class Judged(val text: String, val verdict: LayoutImport.Verdict, val drawn: LayoutDrawn? = null) : Opened
    }

    /** Null [versionName]: a dev build, any `min-app`. Off the main thread: it builds every scene. */
    fun open(input: InputStream, versionName: String?, theme: ThemeSource?, dir: File = dir()): Opened {
        val text = when (val read = CustomLayoutFiles.read(input)) {
            CustomLayoutFiles.Read.TooBig -> return Opened.TooBig
            CustomLayoutFiles.Read.NotText -> return Opened.NotText
            is CustomLayoutFiles.Read.Text -> read.text
        }
        val report = when (val checked = SceneFiles.layoutCheck(text, LayoutImport.appVersion(versionName), theme, strict = true)) {
            is Answer.Of -> checked.value
            Answer.NoLibrary -> return Opened.NoEngine
            // a crafted file: refused as unreadable
            is Answer.Broken -> {
                Timber.w("layout check failed: %s", checked.why)
                return Opened.Judged(text, LayoutImport.Verdict.Refused(listOf(LayoutCheck.Finding(0, "read", listOf(BROKEN))), 0))
            }
        }
        val layout = if (report.ok) layoutOf(text) else null
        val installed = list(dir).map { e -> e.layout?.let(LayoutImport::installed) ?: LayoutImport.Installed(e.id, e.id, null) }
        val verdict = LayoutImport.judge(layout, report, installed)
        return Opened.Judged(text, verdict, (verdict as? LayoutImport.Verdict.Ok)?.let { drawn(it.layout.id, text).orNull() })
    }

    // the word a finding "read" is told with
    private const val BROKEN = "broken"

    private fun layoutOf(text: String): Layout? = (SceneFiles.layoutRead(text).orNull() as? Parsed.Ok)?.value

    @Throws(IOException::class)
    fun save(id: String, text: String, dir: File = dir()) = putInPlace(File(dir, CustomLayoutFiles.fileName(id)), text)

    // under the list's lock, which deletes any `.saving` it finds
    @Synchronized
    @Throws(IOException::class)
    private fun putInPlace(target: File, text: String) {
        val dir = target.parentFile!!
        if (!dir.isDirectory && !dir.mkdirs()) throw IOException("cannot make ${dir.name}")
        val temp = File(dir, UUID.randomUUID().toString() + SAVING)
        var done = false
        try {
            FileOutputStream(temp).use { it.write(text.encodeToByteArray()); it.fd.sync() }
            if (!temp.renameTo(target)) throw IOException("cannot put ${target.name} in place")
            done = true
        } finally {
            if (!done) temp.delete()
        }
        kept.remove(target.path)
        reads.remove(target.path)
        // not the record, which is no layout: forgetting the list for it left KeyboardPicker.offers empty till relisted
        if (CustomLayoutFiles.idOf(target.name) != null) CustomKeyboards.changed(dir)
    }

    /** Settings under its keys' names stay. */
    @Synchronized
    fun delete(id: String, dir: File = dir()): Boolean {
        val file = File(dir, CustomLayoutFiles.fileName(id))
        kept.remove(file.path)
        reads.remove(file.path)
        return (file.delete() || !file.exists()).also { CustomKeyboards.changed(dir) }
    }

    @Throws(IOException::class)
    fun export(id: String, out: OutputStream, dir: File = dir()) {
        File(dir, CustomLayoutFiles.fileName(id)).inputStream().use { it.copyTo(out) }
    }

    /** Into [out], what to put in [to]: each restorable layout replaces the phone's of its id, others stay; a new id only below the limit. Record merged. Returns the names of those left out. */
    @Throws(IOException::class)
    fun restore(from: File, to: File, versionName: String?, out: File = to): List<String> {
        if (!from.isDirectory) return emptyList()
        val left = mutableListOf<String>()
        val appVersion = LayoutImport.appVersion(versionName)
        val phone = to.list().orEmpty().mapNotNull(CustomLayoutFiles::idOf).toMutableSet()
        val files = from.listFiles().orEmpty().filter { it.isFile }
        for (name in CustomLayoutFiles.restoredNames(files.map { it.name })) {
            val id = CustomLayoutFiles.idOf(name)!!
            val bytes = File(from, name).takeIf { it.length() <= CustomLayoutFiles.MAX_BYTES }?.readBytes()
            val room = id in phone || phone.size < CustomLayoutFiles.MAX_LAYOUTS
            if (room && bytes != null && CustomLayoutFiles.restorable(name, bytes, ::layoutOf) { SceneFiles.layoutCheck(it, appVersion, strict = false).orNull() }) {
                save(id, bytes.decodeToString(), out)
                phone += id
            } else {
                Timber.w("layout %s of the backup not restored, the phone holds %d", name, phone.size)
                left += bytes?.let(CustomLayoutFiles::decode)?.let { layoutOf(it)?.let(LayoutImport::installed)?.name }.orEmpty().ifBlank { id }
            }
        }
        val converted = File(from, CustomLayoutFiles.CONVERTED).takeIf { it.isFile && it.length() <= CustomLayoutFiles.MAX_CONVERTED_BYTES }
        if (converted != null) {
            val mine = File(to, CustomLayoutFiles.CONVERTED)
            val phoneRecord = mine.takeIf { it.isFile && it.length() <= CustomLayoutFiles.MAX_CONVERTED_BYTES }?.readText()
            putInPlace(File(out, mine.name), CustomLayoutFiles.mergeConverted(phoneRecord, converted.readBytes().let(CustomLayoutFiles::decode)))
        }
        return left
    }

    @Synchronized
    fun record(dir: File = dir()): CustomLayoutFiles.Record =
        CustomLayoutFiles.record(
            File(dir, CustomLayoutFiles.CONVERTED).takeIf { it.isFile && it.length() <= CustomLayoutFiles.MAX_CONVERTED_BYTES }
                ?.readBytes()?.let(CustomLayoutFiles::decode),
        )

    @Synchronized
    @Throws(IOException::class)
    fun recordConverted(lines: List<String>, dir: File = dir()) {
        val mine = File(dir, CustomLayoutFiles.CONVERTED)
        val record = mine.takeIf { it.isFile && it.length() <= CustomLayoutFiles.MAX_CONVERTED_BYTES }?.readBytes()?.let(CustomLayoutFiles::decode)
        putInPlace(mine, CustomLayoutFiles.mergeConverted(record, (listOf(CustomLayoutFiles.CURRENT) + lines).joinToString("\n")))
    }

    /** A layout's or the record, not one half written. */
    fun backedUp(file: File): Boolean = CustomLayoutFiles.idOf(file.name) != null || file.name == CustomLayoutFiles.CONVERTED

    /** [file]'s, or all: read again when next asked. */
    internal fun forgetRead(file: File? = null) {
        if (file == null) reads.clear() else reads.remove(file.path)
    }

    @VisibleForTesting
    @Synchronized
    internal fun forgetAll() {
        kept.clear()
        forgetRead()
    }
}
