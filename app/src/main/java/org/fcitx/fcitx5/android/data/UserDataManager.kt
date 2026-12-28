/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2025 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data

import android.content.ClipDescription
import android.content.Context
import android.os.Environment
import androidx.annotation.VisibleForTesting
import kotlinx.serialization.Serializable
import kotlinx.serialization.Transient
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.backup.RestorePlan
import org.fcitx.fcitx5.android.core.HostConfigDir
import org.fcitx.fcitx5.android.core.KotlinHost
import org.fcitx.fcitx5.android.data.clipboard.CLIPBOARD_DATABASE
import org.fcitx.fcitx5.android.data.clipboard.KeptFavorite
import org.fcitx.fcitx5.android.data.clipboard.KeptFavorites
import org.fcitx.fcitx5.android.data.clipboard.keepFavoritesToMerge
import org.fcitx.fcitx5.android.data.layout.CustomLayouts
import org.fcitx.fcitx5.android.data.layout.ThemeLayoutsToList
import org.fcitx.fcitx5.android.data.pinyin.CommonWordsManager
import org.fcitx.fcitx5.android.data.pinyin.ImportedDictionaries
import org.fcitx.fcitx5.android.data.pinyin.RareCharsManager
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.punctuation.PunctuationMaps
import org.fcitx.fcitx5.android.data.theme.BuiltinPacks
import org.fcitx.fcitx5.android.data.theme.BuiltinThemeFiles
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.data.theme.ThemePackFiles
import org.fcitx.fcitx5.android.data.theme.ThemeSeparators
import org.fcitx.fcitx5.android.data.voice.VoiceWritingManager
import org.fcitx.fcitx5.android.engine.learn.LearningFiles
import org.fcitx.fcitx5.android.engine.learn.backup.RestoreStash
import org.fcitx.fcitx5.android.engine.rs.RustClipFolders
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupBuiltIn
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupCaps
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupKind
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupPending
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupPlatform
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupPreview
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupRoom
import org.fcitx.fcitx5.android.engine.rs.ffi.mergedInputMethods
import org.fcitx.fcitx5.android.host.ConfigHome
import org.fcitx.fcitx5.android.host.HandwritingRetire
import org.fcitx.fcitx5.android.host.Profile
import org.fcitx.fcitx5.android.input.layout.CustomLayoutFiles
import org.fcitx.fcitx5.android.pack.OpenedFile
import org.fcitx.fcitx5.android.utils.ZipEnd
import org.fcitx.fcitx5.android.utils.appContext
import org.fcitx.fcitx5.android.utils.errorRuntime
import org.fcitx.fcitx5.android.utils.extract
import org.fcitx.fcitx5.android.utils.withTempDir
import org.w3c.dom.Element
import timber.log.Timber
import java.io.EOFException
import java.io.File
import java.io.FileFilter
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.util.zip.ZipException
import java.util.zip.ZipInputStream
import javax.xml.parsers.DocumentBuilderFactory
import javax.xml.transform.TransformerFactory
import javax.xml.transform.dom.DOMSource
import javax.xml.transform.stream.StreamResult

object UserDataManager {

    private val json = Json { prettyPrint = true }

    @Serializable
    data class Metadata(
        val packageName: String,
        val versionCode: Long,
        val versionName: String,
        val exportTime: Long,
        /** The names of its layouts not restored. */
        @Transient val layoutsLeft: List<String> = emptyList(),
    )

    internal class Dirs(
        val sharedPrefs: File,
        val dataBases: File,
        val external: File,
        val recentlyUsed: File,
        val engine: File,
        // where the host reads them; a backup has them under external/ by their old names
        val config: File,
        val data: File = File(external, ConfigHome.DATA.old),
        val theme: File = File(external, ConfigHome.THEME.old),
        // unsettled, an export would take a stand-in and a restore write where the next start does not read: both refuse
        val settled: Boolean = true,
        val layouts: File = File(engine.parentFile, CustomLayouts.DIR),
        // what renames within one mount: the App's files, then the external storage, null while it is away
        val volumes: List<File?> = listOf(engine.parentFile),
    ) {
        val moved get() = listOf(ConfigHome.CONFIG.old to config, ConfigHome.DATA.old to data, ConfigHome.THEME.old to theme)
    }

    // internal for ClipboardManagerReopenTest; made at each use, as this object outlives a test's app
    internal val appDirs
        get() = listOf(ConfigHome.CONFIG, ConfigHome.DATA, ConfigHome.THEME).map(HostConfigDir::inUse).let { (config, data, theme) ->
            Dirs(
                File(appContext.applicationInfo.dataDir, "shared_prefs"),
                File(appContext.applicationInfo.dataDir, "databases"),
                // external storage away: under the cache
                appContext.getExternalFilesDir(null) ?: File(appContext.cacheDir, "external.away"),
                appContext.filesDir.resolve(RecentlyUsed.DIR_NAME),
                appContext.filesDir.resolve("engine"),
                config.dir,
                data.dir,
                theme.dir,
                settled = config.writable && data.writable && theme.writable,
                layouts = CustomLayouts.dir(appContext),
                volumes = listOf(appContext.filesDir, appContext.getExternalFilesDir(null)),
            )
        }

    fun import(src: InputStream) = import(src, appDirs)

    // zip bomb and entry-count guards: the end record refuses too many entries first, the unpack counts again as it may lie.
    // Only a zip (head checked), at most [maxBytes] and half the free room, as unpacking takes as much again
    @VisibleForTesting
    internal fun extractWithinRoom(
        src: InputStream,
        tempDir: File,
        room: Long = tempDir.usableSpace,
        maxEntries: Int = MAX_BACKUP_ENTRIES,
        maxBytes: Long = MAX_BACKUP_BYTES,
    ): List<File> {
        val copy = File(tempDir.parentFile, "${tempDir.name}$COPY_SUFFIX")
        try {
            dropStaleCopies(tempDir.parentFile)
            val copied = src.use { input ->
                val head = ByteArray(ZIP_HEAD.size).let { it.copyOf(readUpTo(input, it)) }
                if (!head.contentEquals(ZIP_HEAD) && !head.contentEquals(EMPTY_ZIP_HEAD)) errorRuntime(R.string.exception_user_data_not_a_backup)
                copy.outputStream().use { out ->
                    out.write(head)
                    copyWithin(input, out, head.size.toLong(), maxBytes, room / 2)
                }
            }
            val entries = ZipEnd.entries(copy) ?: errorRuntime(R.string.exception_user_data_not_a_backup)
            if (entries > maxEntries) errorRuntime(R.string.exception_user_data_too_many_entries)
            return ZipInputStream(copy.inputStream()).use {
                it.extract(tempDir) { count, size, total ->
                    if (count > maxEntries) errorRuntime(R.string.exception_user_data_too_many_entries)
                    if (copied + total + size > room) errorRuntime(R.string.exception_user_data_no_room)
                }
            }
        } finally {
            copy.delete()
        }
    }

    private fun readUpTo(input: InputStream, into: ByteArray): Int {
        var n = 0
        while (n < into.size) {
            val read = input.read(into, n, into.size - n)
            if (read < 0) break
            n += read
        }
        return n
    }

    // stops at the chunk past [maxBytes] or [room], unwritten
    private fun copyWithin(input: InputStream, out: OutputStream, from: Long, maxBytes: Long, room: Long): Long {
        var size = from
        val buffer = ByteArray(DEFAULT_BUFFER_SIZE)
        while (true) {
            val n = input.read(buffer)
            if (n < 0) return size
            size += n
            if (size > maxBytes) errorRuntime(R.string.exception_user_data_too_big)
            if (size > room) errorRuntime(R.string.exception_user_data_no_room)
            out.write(buffer, 0, n)
        }
    }

    // copies of restores killed midway, an hour old
    private fun dropStaleCopies(dir: File?) {
        val before = System.currentTimeMillis() - STALE_COPY_MS
        dir?.listFiles { f -> f.isFile && f.name.endsWith(COPY_SUFFIX) && f.lastModified() < before }?.forEach { it.delete() }
    }

    // a zip's first local header; an empty zip's whole end record
    private val ZIP_HEAD = byteArrayOf(0x50, 0x4b, 0x03, 0x04)
    private val EMPTY_ZIP_HEAD = byteArrayOf(0x50, 0x4b, 0x05, 0x06)
    private const val COPY_SUFFIX = ".restore.zip"
    private const val STALE_COPY_MS = 60 * 60 * 1000L

    private const val MAX_BACKUP_BYTES = 2L shl 30

    // a phone's backup is a few thousand files (mostly pack images)
    private const val MAX_BACKUP_ENTRIES = 100_000

    internal fun import(src: InputStream, dirs: Dirs) = runCatching {
        if (!dirs.settled) errorRuntime(R.string.user_data_not_settled)
        // the start's pack listing ended first; its switch is dropped below once the backup passed its checks
        ThemeLayoutsToList.awaitStart(restoring = true)
        withTempDir { tempDir ->
            // closed before anything is copied: nothing may fail the import once the engine's is in
            val extracted = extractWithinRoom(src, tempDir)
            val metadataFile = extracted.find { it.name == "metadata.json" }
                ?: errorRuntime(R.string.exception_user_data_metadata)
            val metadata = json.decodeFromString<Metadata>(metadataFile.readText())
            val origin = UserDataOrigin.of(
                metadata.packageName, BuildConfig.APPLICATION_ID, BuildConfig.APPLICATION_ID_ROOT
            ) ?: errorRuntime(R.string.exception_user_data_package_name_mismatch)
            // checked before anything is copied, so a refusal leaves the phone as it was
            val tooOld = origin == UserDataOrigin.Own && metadata.versionCode < FIRST_WITH_THE_RECORD
            if (tooOld || (origin is UserDataOrigin.Legacy && isBeforeTheRecord(tempDir))) errorRuntime(R.string.exception_user_data_too_old)
            if (origin is UserDataOrigin.Legacy) {
                val prefs = File(tempDir, "shared_prefs")
                val legacy = File(prefs, origin.preferences)
                // else copied under a name this app does not read: every setting at its default
                if (legacy.exists() && !legacy.renameTo(File(prefs, origin.renamed))) {
                    throw IOException("cannot rename ${legacy.name}")
                }
            }
            val layoutsLeft = mutableListOf<String>()
            restore(tempDir, origin == UserDataOrigin.Own, metadata.versionCode, dirs, layoutsLeft)
            metadata.copy(layoutsLeft = layoutsLeft)
        }
    }

    /** [staged], a backup's settings, with the phone's address entries, for the backup's learning to be merged into; null: left as they are. */
    private fun withPhonesAddressBook(staged: File, made: File): File? {
        val internal = AppPrefs.getInstance().internal
        val phone = listOf(internal.addressCounts, internal.rememberedAddresses).associate { it.key to it.getValue() }
        val doc = runCatching {
            DocumentBuilderFactory.newInstance().apply {
                isExpandEntityReferences = false
                // a prefs file has no DOCTYPE: refused where the parser knows the feature
                runCatching { setFeature("http://apache.org/xml/features/disallow-doctype-decl", true) }
            }.newDocumentBuilder().parse(staged)
        }.getOrElse {
            Timber.w(it, "Imported settings unreadable: the address book left the backup's")
            return null
        }
        val root = doc.documentElement
        root.childNodes.let { nodes -> (0 until nodes.length).map(nodes::item) }
            .filterIsInstance<Element>().filter { it.getAttribute("name") in phone }
            .forEach { root.removeChild(it) }
        for ((key, value) in phone) {
            if (value.isEmpty()) continue
            root.appendChild(doc.createElement("string").apply {
                setAttribute("name", key)
                textContent = value
            })
        }
        TransformerFactory.newInstance().newTransformer().transform(DOMSource(doc), StreamResult(made.apply { parentFile!!.mkdirs() }))
        return made
    }

    private val plan by lazy { RestorePlan(CLIPBOARD_DATABASE, FOLLOWED, PunctuationMaps.EDITED) }

    // run with the commit's locks held
    @VisibleForTesting
    internal var committing: () -> Unit = {}

    /** The unpacked old backup at [unpacked] put in place: all of it, now or at a later start, or where this throws nothing. */
    private fun restore(unpacked: File, own: Boolean, versionCode: Long, dirs: Dirs, layoutsLeft: MutableList<String>) = PhoneBackup(dirs).restoring({ begin(it) }) {
        val old = File(home(), OLD)
        if (!unpacked.renameTo(old)) {
            // the cache may be apart from the files: once more the room
            if (unpacked.walkTopDown().sumOf { it.length() } > home().usableSpace) errorRuntime(R.string.exception_user_data_no_room)
            if (!unpacked.copyRecursively(old)) throw IOException("cannot stage the backup")
        }
        val themes = File(old, RestorePlan.THEME)
        // a backup's stamps are no check of this app's
        ThemePackFiles.dropStamps(themes)
        val packs = ThemePackFiles.folder(themes).listFiles(FileFilter { it.isDirectory && !it.name.startsWith(".") }).orEmpty()
        val all = old.walkTopDown().onEnter { it.parentFile != ThemePackFiles.folder(themes) || it.name.startsWith(".") }.filter { it != old }.toList()
        val path = { f: File -> f.toRelativeString(old) }
        val backup = RestorePlan.Contents(
            all.filter { it.isFile }.associate { path(it) to "$OLD/${path(it)}" },
            all.filter { it.isDirectory }.map(path).toSet(),
            packs.associate { it.name to "$OLD/${path(it)}" },
        )
        commit(byTheOldRules(backup, listOf(File(old, CustomLayouts.DIR)), own, versionCode, dirs, layoutsLeft), dirs)
    }

    /** Read and checked, not yet restored; [discard]ed or left for an hour it is gone. */
    internal class Read(val preview: BackupPreview, private val phone: PhoneBackup, private val restoring: PhoneBackup.Restoring, private val dirs: Dirs) {

        /** Each minute, while the user is asked. */
        fun heartbeat() = phone.backups.heartbeat(restoring.owner)

        fun discard() = phone.backups.discard(restoring.owner)

        /** All of it, now or at a later start, or where this throws nothing. */
        fun restore(): BackupPending = phone.orDiscard(restoring) { UserDataManager.run { restoreRead(preview.androidSame, dirs) } }
    }

    /** Whether [src] is 0.7.2's kind of backup, any platform's, not an old one, [import]'s; with no first entry to read it is refused as neither. */
    fun isPortable(src: InputStream): Boolean = ZipInputStream(src).use { zip ->
        val first = runCatching { zip.nextEntry }.getOrElse {
            // a provider's failure says nothing of the file
            if (it is IOException && it !is ZipException && it !is EOFException) throw it
            null
        }
        (first ?: errorRuntime(R.string.exception_user_data_not_a_backup)).name == OpenedFile.BACKUP_MANIFEST
    }

    /** A new backup checked, nothing of the phone's touched. */
    internal fun read(src: InputStream, dirs: Dirs = appDirs): Read = withTempDir { dir ->
        if (!dirs.settled) errorRuntime(R.string.user_data_not_settled)
        val file = File(dir, "backup")
        src.use { input -> file.outputStream().use { copyWithin(input, it, 0, MAX_BACKUP_BYTES, dir.usableSpace / 2) } }
        val phone = PhoneBackup(dirs)
        phone.restoring({ inspect(file.path, phoneCaps(dirs), it) }) { Read(it, phone, this, dirs) }
    }

    private fun PhoneBackup.Restoring.restoreRead(androidSame: Boolean, dirs: Dirs): BackupPending {
        ThemeLayoutsToList.awaitStart(restoring = true)
        val made = mutableListOf<RestorePlan.Step>()
        make(made, RestorePlan.DATABASES, RestorePlan.FAVORITES) { file -> backupsFavorites()?.let { keepFavoritesToMerge(dirs.dataBases, it, file.parentFile!!) } }
        val staged = staged()
        val packs = staged.filter { (path, file) -> path.startsWith(THEMES) && '/' !in path.removePrefix(THEMES) && file.isDirectory }
            .associate { (path, dir) -> ThemePackFiles.read(File(dir, ThemePackFiles.THEME_XML).readText()).name to path }
        if (!androidSame) {
            // its settings name their layouts already: listed, not switched
            recordLayouts(made, packs.keys, switch = false)
            return commit(made, dirs, prefsReplaced = false)
        }
        val own = UserDataOrigin.preferencesFile(appContext.packageName)
        val entries = staged.mapNotNull { (path, file) -> oldPath(path.removePrefix("${PhoneBackup.STAGING}/"))?.let { Triple(it, path, file) } }
        val files = entries.filter { it.third.isFile }.associate { it.first to it.second }.toMutableMap()
        // a build of another package's (a debug one's): under its own name this one does not read it
        if ("${RestorePlan.PREFS}/$own" !in files) {
            files.keys.firstOrNull { it.startsWith("${RestorePlan.PREFS}/${BuildConfig.APPLICATION_ID_ROOT}") && it.endsWith(UserDataOrigin.preferencesFile("")) }
                ?.let { files["${RestorePlan.PREFS}/$own"] = files.remove(it)!! }
        }
        val backup = RestorePlan.Contents(files, entries.filter { it.third.isDirectory }.map { it.first }.toSet(), packs)
        val layouts = listOf("", "android/").map { File(home(), "${PhoneBackup.STAGING}/$it${CustomLayouts.DIR}") }
        // those of its layouts left out were told of before it began ([Read.preview])
        return commit(made + byTheOldRules(backup, layouts, own = true, FIRST_WITH_SEPARATOR, dirs, mutableListOf()), dirs)
    }

    // where a 0.7.1 backup had it; null: none of its files (the settings again, the learning already stashed, a pack's)
    private fun oldPath(path: String): String? = when {
        path.startsWith("android/") -> path.removePrefix("android/")
        path.startsWith("data/quickphrase.d") -> "${RestorePlan.DATA}/$path"
        path.startsWith("data/") || path == "config" || path.startsWith("config/") -> "${RestorePlan.EXTERNAL}/$path"
        path.startsWith("${CustomLayouts.DIR}/") -> path
        // the 辅助码 table and the 双拼 schemes, items of their own, where the old rules put the engine's files
        path == "${RestorePlan.ENGINE}/auxcode.txt" || path.startsWith("${RestorePlan.ENGINE}/shuangpin") -> path
        else -> null
    }

    private fun PhoneBackup.Restoring.backupsFavorites(): KeptFavorites? {
        val file = File(home(), "${PhoneBackup.STAGING}/clipboard/favorites.json").takeIf { it.isFile } ?: return null
        val json = Json.parseToJsonElement(file.readText()).jsonObject
        // a name no folder may have, half a character in it too, is none: a favourite is not lost for its folder
        fun folder(name: JsonElement?) = (name as? JsonPrimitive)?.takeIf { it.isString && Charsets.UTF_8.newEncoder().canEncode(it.content) }
            ?.let { RustClipFolders.name(it.content).name }
        val items = json.getValue("items").jsonArray.map { it.jsonObject }.map {
            KeptFavorite(
                it.getValue("text").jsonPrimitive.content, ClipDescription.MIMETYPE_TEXT_PLAIN, false,
                it.getValue("time").jsonPrimitive.long, folder(it["folder"]).orEmpty(),
            )
        }
        val folders = (json["folders"] as? JsonArray).orEmpty().mapNotNull(::folder) + items.map { it.folder }.filter { it.isNotEmpty() }
        return KeptFavorites(folders.distinct(), items)
    }

    /** What Android restores: all of it, each of its editors' files cleared where the writer had cleared it. */
    internal fun phoneCaps(dirs: Dirs): BackupCaps {
        fun builtIn(id: String, here: String, versions: List<Theme>) = BackupBuiltIn(id, here, versions.any { !it.isDark }, versions.any { it.isDark })
        val themes = BuiltinThemeFiles.FILES.map { (id) -> builtIn(id, id, ThemeManager.BuiltinThemes.filter { it.file == id }) }
        // in FILES' order, by the names their files give them
        val packs = BuiltinPacks.list(BuiltinPacks.dir(appContext), ThemeManager.BuiltinThemes).groupBy { it.file }
        val builtinPacks = if (packs.size == BuiltinPacks.FILES.size) BuiltinPacks.FILES.zip(packs.entries) { (id), (name, versions) -> builtIn(id, name, versions) } else emptyList()
        val shared = runCatching { Environment.isExternalStorageEmulated(dirs.external) }.getOrDefault(true)
        return BackupCaps(
            BackupPlatform.ANDROID, BuildConfig.VERSION_NAME.substringBefore('-'), BackupKind.entries,
            listOf(BackupKind.CUSTOM_PHRASE, BackupKind.COMMON_WORDS, BackupKind.RARE_CHARS, BackupKind.VOICE_WRITING, BackupKind.QUICK_PHRASE, BackupKind.FCITX_CONFIG),
            themes + builtinPacks, KotlinHost.available.toList(),
            dirs.volumes.mapIndexedNotNull { i, v -> v?.let { BackupRoom(it.path, it.usableSpace, if (shared) 0u else i.toUInt()) } },
        )
    }

    private fun PhoneBackup.Restoring.commit(steps: List<RestorePlan.Step>, dirs: Dirs, prefsReplaced: Boolean = true): BackupPending {
        // every pack rechecked at the next listing
        ThemePackFiles.dropStamps(dirs.theme)
        prepare(steps + layoutsListedOver(steps, dirs))
        RestoreAtStart.remember(appContext, dirs)
        Restores.noteClipboard(appContext)
        // reset at the next start, not here, where AppPrefs would write its copy over the imported one
        if (prefsReplaced) importedUserDataMarker(appContext).createNewFile()
        // made after the copy it would write the phone's over the backup's; dropped only after the checks
        ThemeLayoutsToList.dropStart()
        // as every writer of the sources, else a conversion could take a text of one side and a gzip of the other
        return AppPrefs.getInstance().held {
            synchronized(ImportedDictionaries) {
                committing()
                commit()
            }
        }
    }

    // the start after lists the packs' boards over the phone's layouts of packs so named: put in place as they are, for an undo to have them
    private fun PhoneBackup.Restoring.layoutsListedOver(steps: List<RestorePlan.Step>, dirs: Dirs): List<RestorePlan.Step> {
        val packs = File(home(), "$MADE/${PhoneBackup.RECORDS}/${Restores.packs(appContext).name}").takeIf { it.isFile }?.readLines() ?: return emptyList()
        val placed = steps.filter { it.root == RestorePlan.LAYOUTS }.map { it.rel } + File(home(), "${PhoneBackup.STAGING}/${CustomLayouts.DIR}").list().orEmpty()
        val names = CustomLayouts.record(dirs.layouts).made.filter { it.file in packs }.map { CustomLayoutFiles.fileName(it.id) } + CustomLayoutFiles.CONVERTED
        return buildList {
            names.distinct().filter { it !in placed && File(dirs.layouts, it).isFile }.forEach { name ->
                make(this, RestorePlan.LAYOUTS, name) { File(dirs.layouts, name).copyTo(it) }
            }
        }
    }

    private fun PhoneBackup.Restoring.byTheOldRules(backup: RestorePlan.Contents, layouts: List<File>, own: Boolean, versionCode: Long, dirs: Dirs, layoutsLeft: MutableList<String>): List<RestorePlan.Step> {
        val made = mutableListOf<RestorePlan.Step>()
        stash(plan.stash(backup))
        // the clipboard's history is the backup's, its favourites both; one not kept fails the restore
        if (CLIPBOARD_DATABASE in backup.under(RestorePlan.DATABASES)) {
            make(made, RestorePlan.DATABASES, RestorePlan.FAVORITES) { keepFavoritesToMerge(dirs.dataBases, it.parentFile!!) }
            // the next open may start over what will not pass; without the marker the file is kept as the user's
            make(made, RestorePlan.DATABASES, CLIPBOARD_DATABASE + RestorePlan.IMPORTED) { it.createNewFile() }
        }
        // merged at the next start; the phone's kept for 退回恢复前
        val prefs = UserDataOrigin.preferencesFile(appContext.packageName)
        val staged = backup.files["${RestorePlan.PREFS}/$prefs"]
        if (staged != null && stashed(RestoreStash.BACKUP).isFile) {
            make(made, RestorePlan.PREFS, prefs) { withPhonesAddressBook(File(home(), staged), it) }
        }
        // choices switched where the record has no CURRENT line
        if (own && backup.packs.isNotEmpty()) {
            val record = CustomLayouts.record(layouts.last())
            recordLayouts(made, backup.packs.keys.filter { it !in record.packNames }, switch = !record.current)
            // this app's pre-0.6.1 backups get 分词 for their packs at the next start
            if (versionCode < FIRST_WITH_SEPARATOR) record(made, ThemeSeparators.restoredFile().name) { ThemeSeparators.restoredBeforeSeparator(backup.packs.keys, it) }
        }
        val laidOut = File(home(), "$MADE/${CustomLayouts.DIR}")
        runCatching { layouts.forEach { layoutsLeft += CustomLayouts.restore(it, dirs.layouts, ThemePackFiles.minAppVersion(BuildConfig.VERSION_NAME), laidOut) } }
            .onFailure { Timber.w(it, "layouts not restored") }
        laidOut.list().orEmpty().forEach { made += RestorePlan.Step("$MADE/${CustomLayouts.DIR}/$it", RestorePlan.LAYOUTS, it) }
        make(made, RestorePlan.CONFIG, PhoneSettings.PROFILE) { mergedProfile(backup.files["${RestorePlan.CONFIG}/${PhoneSettings.PROFILE}"]?.let { File(home(), it) }, File(dirs.config, PhoneSettings.PROFILE), it) }
        val places = made.map { it.root to it.rel }.toSet()
        return made + plan.steps(backup, ::phone).filter { it.root to it.rel !in places }
    }

    /** The backup's profile with the input methods in use merged; the phone's where the backup's says none; nothing where the backup's goes as it is. */
    private fun mergedProfile(backup: File?, phone: File, to: File) {
        if (!phone.isFile) return
        // 0.6.0's handwriting is changed to pinyin at the next start
        val available = KotlinHost.available + HandwritingRetire.OLD
        fun load(file: File) = Profile.loadOrNull(file.readText(), available)
        val theirs = backup?.let(::load) ?: return run { phone.copyTo(to) }
        val mine = load(phone)?.currentGroup() ?: return
        val group = theirs.currentGroup()
        val merged = mergedInputMethods(group.inputMethods, mine.inputMethods)
        if (merged != group.inputMethods) to.writeText(theirs.with(group.withInputMethods(merged, available)).text())
    }

    // what [write] writes, if anything, put at [rel]
    private fun PhoneBackup.Restoring.make(made: MutableList<RestorePlan.Step>, root: String, rel: String, write: (File) -> Unit) {
        val file = File(home(), "$MADE/$root/$rel")
        file.parentFile!!.mkdirs()
        write(file)
        if (file.exists()) made += RestorePlan.Step("$MADE/$root/$rel", root, rel)
    }

    // in 外观 → 布局 at the next start
    private fun PhoneBackup.Restoring.recordLayouts(made: MutableList<RestorePlan.Step>, packs: Collection<String>, switch: Boolean) {
        if (packs.isEmpty()) return
        record(made, ThemeLayoutsToList.restoredFile().name) { ThemeLayoutsToList.restored(packs, switch, it) }
        record(made, Restores.packs(appContext).name) { it.writeText(packs.joinToString("\n")) }
    }

    // best effort: a pack without its layouts listed is no reason to restore nothing
    private fun PhoneBackup.Restoring.record(made: MutableList<RestorePlan.Step>, name: String, write: (File) -> Unit) {
        runCatching { make(made, PhoneBackup.RECORDS, name, write) }.onFailure { Timber.w(it, "theme packs restored not recorded in %s", name) }
    }

    private const val THEMES = "${PhoneBackup.STAGING}/themes/"
    private const val OLD = "old"
    private const val MADE = "made"

    // 0.3.0 or before: learning in old logs alone, which only 0.4 converted
    private fun isBeforeTheRecord(zip: File): Boolean {
        val engine = File(zip, "engine")
        if (File(zip, RestoreStash.BACKUP).isFile || File(engine, LearningFiles.LOG).isFile) return false
        return engine.list().orEmpty().any(RestorePlan::isOldLog)
    }

    // 0.3.1's lowest-ABI code (Versions.calculateVersionCode: release × 10 + ABI)
    private const val FIRST_WITH_THE_RECORD = 2130L

    // 0.6.1's code, an ABI's (5130 + 1-4): the first whose packs were given 分词
    @VisibleForTesting
    internal const val FIRST_WITH_SEPARATOR = 5130L

    // custom phrases, 常用词, 生僻字屏蔽, 语音写法, quick phrases; punctuation maps are dropped whole
    private val FOLLOWED = listOf("pinyin/customphrase", CommonWordsManager.FILE, RareCharsManager.FILE, VoiceWritingManager.FILE, "data/quickphrase.d")
}

/** Outside the object, which the app's start must not make. */
fun importedUserDataMarker(context: Context) = File(context.noBackupFilesDir, "user_data_imported")