/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data

import android.content.Context
import android.database.sqlite.SQLiteDatabase
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.core.dirsUnder
import org.fcitx.fcitx5.android.core.startedAgain
import org.fcitx.fcitx5.android.core.phoneStorage
import org.fcitx.fcitx5.android.data.clipboard.CLIPBOARD_DATABASE
import org.fcitx.fcitx5.android.data.clipboard.KeptFavorite
import org.fcitx.fcitx5.android.data.clipboard.KeptFavorites
import org.fcitx.fcitx5.android.data.clipboard.db.ClipboardEntry
import org.fcitx.fcitx5.android.data.layout.ThemeLayoutsToList
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.HeldStore
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.data.theme.ThemeSeparators
import org.fcitx.fcitx5.android.data.theme.deriveCustomBackground
import org.fcitx.fcitx5.android.data.theme.deriveCustomNoBackground
import org.fcitx.fcitx5.android.engine.learn.backup.RestoreStash
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupKind
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupLacks
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupWhy
import org.fcitx.fcitx5.android.uat.withoutLibrary
import org.fcitx.fcitx5.android.ui.main.settings.behavior.RestoreTexts
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.w3c.dom.Element
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException
import java.security.MessageDigest
import java.util.zip.ZipEntry
import java.util.zip.ZipFile
import java.util.zip.ZipInputStream
import java.util.zip.ZipOutputStream
import javax.xml.parsers.DocumentBuilderFactory

/**
 * What the current restore makes of each released version's backup, on an empty phone and on a full one, against
 * the committed record in `src/test/resources/backups/golden`. contract: the backups released versions wrote, which a
 * rewritten restore keeps reading as before.
 * `BACKUP_GOLDEN_RECORD=1` records it; `BACKUP_FULL_START_MAKE=1` remakes the full phones (`backups/full-start*`).
 */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class LegacyBackupGoldenTest {

    @get:Rule
    val folder = TemporaryFolder()

    private val realLayoutsRestored = ThemeLayoutsToList.restoredFile
    private val realSeparatorRestored = ThemeSeparators.restoredFile
    private val internal get() = AppPrefs.getInstance().internal

    @After
    fun asItWas() {
        ThemeLayoutsToList.restoredFile = realLayoutsRestored
        ThemeSeparators.restoredFile = realSeparatorRestored
        internal.addressCounts.setValue("")
        internal.rememberedAddresses.setValue("")
    }

    @Test
    fun everyReleasedBackupRestoresAsRecorded() {
        val changed = mutableListOf<String>()
        for (zip in resource("backups/legacy").listFiles { f -> f.name.endsWith(".zip") }!!.sorted()) {
            val version = zip.name.removeSuffix(".zip")
            for (start in listOf("empty", "full")) {
                val now = restore(zip, start)
                if (!matches("$version.$start", now)) changed += "$version.$start"
            }
        }
        assertEquals("differ from the record (BACKUP_GOLDEN_RECORD=1 records them)", emptyList<String>(), changed)
    }

    // the whole way, up to the start's migration in the Rust library, over a phone with swipes of its own
    @Test
    fun anOldBackupsSwipesAreAsThatVersionHadThem() {
        fun swipes(version: String, set: String, start: (AppPrefs) -> Unit): Map<String, Any?> {
            phoneStorage()
            val root = startFrom("full-start", folder.newFolder())
            UserDataManager.import(asOurs(resource("backups/legacy/$version.zip")) { it.replace("</map>", "$set</map>") }, dirsUnder(root)).getOrThrow()
            val name = "restored-${root.name}"
            File(root, "shared_prefs/${UserDataOrigin.preferencesFile(BuildConfig.APPLICATION_ID)}").copyTo(File(appContext.applicationInfo.dataDir, "shared_prefs/$name.xml"), overwrite = true)
            val restored = appContext.getSharedPreferences(name, Context.MODE_PRIVATE)
            start(AppPrefs(HeldStore(restored)))
            return restored.all.filterKeys { it in SWIPES }.also { appContext.deleteSharedPreferences(name) }
        }
        val set = """<string name="swipe_layers">SymbolDownOnly</string><string name="key_shortcuts">full/q&#9;text:你好&#10;fn/space.up&#9;none</string>""" +
            """<string name="punctuation_position">BottomRight</string><string name="shortcut_mark_position">TopLeft</string>"""
        // 乱序17, newer, starts with the 26 keys' swipes
        val copied = "\n#copied\tlayouts\n#copied\tluan17\n#copied\tstroke\n#copied\tstroke0"
        // the symbol down, its mark at the top right still
        val default = mapOf("key_swipes" to "@1\tfirst-down$copied", "swipe_up_position" to "TopLeft", "swipe_down_position" to "TopRight")
        for ((backup, want) in listOf(
            ("v0.3.2" to "") to default,
            ("v0.4.0" to "") to default,
            ("v0.5.0" to "") to default,
            ("v0.5.0" to set) to mapOf(
                "key_swipes" to "@1\tfirst-down$copied\nfull/q.up\ttext:你好\nfn/space.up\tnone\nluan17/q.up\ttext:你好",
                "swipe_up" to false, "swipe_up_position" to "TopLeft", "swipe_down_position" to "BottomRight",
            ),
        )) {
            val (version, stored) = backup
            assertEquals("$backup", want, swipes(version, stored) { it.dropRetired() })
            assertEquals("$backup, its first start without the library", want, swipes(version, stored) { withoutLibrary(it::dropRetired); it.dropRetired() })
        }
    }

    @Test
    fun theFullPhoneExportsAsRecorded() {
        val root = startFrom("full-start", folder.newFolder())
        val bytes = ByteArrayOutputStream().also { oldBackup(it, dirsUnder(root)) }
        val names = ZipInputStream(bytes.toByteArray().inputStream()).use { zip ->
            generateSequence { zip.nextEntry }.map { it.name }.toList()
        }
        assertTrue(matches("export-entries", names.sorted().joinToString("\n", postfix = "\n")))
    }

    /** What a phone in use has besides: switched-off files, an empty directory, youmo-backup's own, English blocked. */
    private fun fullPhone() = startFrom("full-start", folder.newFolder()).also { root ->
        fun put(path: String, text: String) = File(root, path).apply { parentFile!!.mkdirs() }.writeText(text)
        put("external/data/data/quickphrase.d/关.mb.disable", "a 甲\n")
        put("external/data/pinyin/dictionaries/冻.txt.gz", "gz")
        put("external/data/pinyin/dictionaries/关.txt.gz.disable", "gz")
        put("external/notes/a.txt", "a")
        put("external/.youmo-probe-1", "x")
        put("files/host-config/conf/punctuation.conf", "Enabled=False\n")
        put("engine/words.en.blocked", "teh\n")
        put("engine/words.added", "ci 词\n")
        File(root, "external/empty").mkdirs()
        // the start's read as no theme and no layout
        put("external/theme/v4/tide/theme.xml", File("../lib/keyboard-scene/src/commonMain/themes/deep-blue.xml").readText().replaceFirst("name=\"deep-blue\"", "name=\"tide\""))
        put("files/layouts/tide-18.xml", File("../lib/keyboard-scene/src/commonMain/layouts/number.xml").readText().replaceFirst("id=\"number\"", "id=\"tide-18\" based-on=\"number\""))
    }

    private val fxlb get() = resource("backups/full-start/engine/${RestoreStash.DIR}/1700000000000/${RestoreStash.BACKUP}").readBytes()

    // from-app.json's files are in no directory of the app's: one without any
    private val custom get() = ThemeManager.BuiltinThemes.first().deriveCustomNoBackground("自制")

    private fun newBackup(dirs: UserDataManager.Dirs, learning: ByteArray?): ByteArray = ByteArrayOutputStream().also { out ->
        val favorites = KeptFavorites(items = listOf(KeptFavorite("收藏", "text/plain", false, 5), KeptFavorite("hunter2", "text/plain", true, 6)))
        val summary = PortableBackup.export({ out }, 1000, learning, favorites, dirs, listOf(custom))
        assertEquals(emptyList<BackupLacks>(), summary.lacks)
    }.toByteArray()

    private fun files(zip: ByteArray): Map<String, String> = ZipInputStream(zip.inputStream()).use { from ->
        generateSequence { from.nextEntry }.filter { !it.isDirectory }.associate { it.name to from.readBytes().toString(Charsets.ISO_8859_1) }
    }

    // what 0.7.2's leaves out of 0.7.1's, whole: one more is the user's to decide
    private val leftOut = Regex("metadata\\.json|databases/clbdb.*")

    @Test
    fun theNewBackupHasEveryFileTheOldHadButTheClipboard() {
        phoneStorage()
        val dirs = dirsUnder(fullPhone())
        for (learning in listOf(fxlb, null)) {
            val old = files(ByteArrayOutputStream().also { oldBackup(it, dirs, learning) }.toByteArray()).filterKeys { !leftOut.matches(it) }
            val new = files(newBackup(dirs, learning))
            assertTrue("no password of the clipboard's", new.values.none { "hunter2" in it })
            fun json(name: String) = Json.parseToJsonElement(new.getValue(name).toByteArray(Charsets.ISO_8859_1).decodeToString()).jsonObject
            assertEquals(Json.parseToJsonElement("""{"items":[{"text":"收藏","time":5}],"v":1}"""), json("clipboard/favorites.json"))
            val packs = json("youmo-backup.json").getValue("items").jsonArray
                .map { it.jsonObject }.filter { it["kind"]?.jsonPrimitive?.content == "theme" }
            assertEquals(listOf("自制"), packs.mapNotNull { it["from_custom"]?.jsonPrimitive?.content })
            val packed = packs.filter { "from_custom" !in it }.associate { it.getValue("path").jsonPrimitive.content to it.getValue("name").jsonPrimitive.content }
            val asOld = new.mapNotNull { (name, bytes) ->
                val pack = packed.keys.firstOrNull { name.startsWith(it) }
                when {
                    name.startsWith("android/") -> name.removePrefix("android/")
                    name.startsWith("data/quickphrase.d/") -> "external/data/$name"
                    name.startsWith("data/") || name.startsWith("config/") -> "external/$name"
                    name.startsWith("layouts/") -> name
                    name == "words/learning.fxlb" -> RestoreStash.BACKUP
                    name.startsWith("words/") -> name.replace("words/", "engine/")
                    pack != null -> "external/theme/v4/${packed[pack]}/${name.removePrefix(pack)}"
                    else -> null
                }?.let { it to bytes }
            }
            assertEquals("each once", asOld.size, asOld.toMap().size)
            assertEquals(old.toSortedMap(), asOld.toMap().toSortedMap())
        }
    }

    @Test
    fun theNewBackupRestoresAsTheOldOneWithoutItsClipboard() {
        phoneStorage()
        val dirs = dirsUnder(fullPhone())
        val old = ByteArrayOutputStream().also { bytes ->
            ZipInputStream(ByteArrayOutputStream().also { oldBackup(it, dirs, fxlb) }.toByteArray().inputStream()).use { from ->
                ZipOutputStream(bytes).use { to ->
                    generateSequence { from.nextEntry }.filter { !it.name.startsWith("databases/clbdb") }.forEach { to.putNextEntry(ZipEntry(it.name)); from.copyTo(to) }
                }
            }
        }.toByteArray()
        val new = newBackup(dirs, fxlb)
        for (start in listOf("empty", "full-start-alt")) {
            val (byOld, byNew) = listOf<(UserDataManager.Dirs) -> Unit>(
                { UserDataManager.import(old.inputStream(), it).getOrThrow() },
                { assertTrue(UserDataManager.read(new.inputStream(), it).run { preview.androidSame && preview.skip.isEmpty() && !restore().stillPending }) },
            ).map { restore ->
                val root = folder.newFolder()
                if (start == "empty") ownRecords(root) else startFrom(start, root)
                val waiting = File(root, "engine/${RestoreStash.DIR}").list().orEmpty().toSet()
                restore(dirsUnder(root))
                startedAgain()
                filesUnder(root, waiting).associate { (path, f) -> path to if (path.endsWith("preferences.xml")) prefsLines(f).toString() else sha256(f) }
            }
            assertTrue("$start: the favourites wait to be merged", "databases/favorites-to-merge.json" in byNew)
            assertEquals(start, byOld, byNew - "databases/favorites-to-merge.json")
        }
    }

    @Test
    fun nothingIsLeftOfABackupMadeOrFailed() {
        phoneStorage()
        val dirs = dirsUnder(fullPhone())
        File(dirs.data, "pinyin/customphrase").writeText("a,1=新\n".repeat(17 shl 17))
        val gone = ThemeManager.BuiltinThemes.first().deriveCustomBackground("gone", "none.png", "none.png")
        val lacks = PortableBackup.export({ ByteArrayOutputStream() }, 0, null, KeptFavorites(), dirs, listOf(gone)).lacks
        assertEquals(listOf(BackupKind.CUSTOM_PHRASE to BackupWhy.TOO_BIG), lacks.map { it.kind to it.why })
        assertTrue(RestoreTexts.lacks(appContext, lacks), "customphrase" in RestoreTexts.lacks(appContext, lacks))
        assertTrue(runCatching { PortableBackup.export({ throw IOException("no place") }, 0, null, KeptFavorites(), dirs, emptyList()) }.exceptionOrNull() is IOException)
        assertEquals(emptyList<String>(), backupsBeingWritten(appContext).list().orEmpty().toList())
    }

    @Test
    fun makeTheFullPhones() {
        assumeTrue(System.getenv("BACKUP_FULL_START_MAKE") == "1")
        makeFull("v0.6.3", "full-start")
        // for v0.6.3's own restore, which would lay it over itself
        makeFull("v0.6.1-beta2", "full-start-alt")
    }

    // where it lies, the tests running in the module's directory: AGP leaves hidden files (layouts/.converted) off the classpath
    private fun resource(path: String) = File("src/test/resources/$path").also { check(it.exists()) { "$path: none" } }

    private fun matches(name: String, now: String): Boolean {
        if (System.getenv("BACKUP_GOLDEN_RECORD") == "1") {
            // the tests run in the module's directory
            File("src/test/resources/backups/golden/$name.txt").apply { parentFile!!.mkdirs() }.writeText(now)
            return true
        }
        val committed = javaClass.classLoader!!.getResource("backups/golden/$name.txt")?.readText()
        return committed == now
    }

    // under the root, not the app's no_backup, which other tests read
    private fun ownRecords(root: File) {
        ThemeLayoutsToList.restoredFile = { File(root, "no_backup/theme-layouts-restored") }
        ThemeSeparators.restoredFile = { File(root, "no_backup/theme-separator-restored") }
    }

    private fun startFrom(start: String, root: File): File {
        resource("backups/$start").copyRecursively(root)
        // git has none: those makeTheFullPhones left where it ran
        root.walkBottomUp().filter { it != root && it.isDirectory && it.list()!!.isEmpty() }.forEach { it.delete() }
        ownRecords(root)
        val prefs = prefsOf(File(root, "shared_prefs/${UserDataOrigin.preferencesFile(BuildConfig.APPLICATION_ID)}"))
        // keepAddressBook reads the app's own prefs, which on the phone are the start's
        internal.addressCounts.setValue(prefs[internal.addressCounts.key].orEmpty())
        internal.rememberedAddresses.setValue(prefs[internal.rememberedAddresses.key].orEmpty())
        return root
    }

    private fun restore(zip: File, start: String): String {
        phoneStorage()
        val root = folder.newFolder()
        if (start == "full") {
            startFrom(if (zip.name == "v0.6.3.zip") "full-start-alt" else "full-start", root)
        } else {
            ownRecords(root)
            internal.addressCounts.setValue("")
            internal.rememberedAddresses.setValue("")
        }
        val waiting = File(root, "engine/${RestoreStash.DIR}").list().orEmpty().toSet()
        val marker = importedUserDataMarker(appContext).apply { delete() }
        val result = UserDataManager.import(asOurs(zip), dirsUnder(root))
        startedAgain()
        return buildString {
            result.fold(
                { appendLine("restored ${it.packageName} ${it.versionCode} ${it.versionName}") },
                { appendLine("refused ${it.message}") },
            )
            appendLine("marker ${marker.exists()}")
            for ((path, file) in filesUnder(root, waiting)) {
                if (path.startsWith("shared_prefs/") && path.endsWith(".xml")) {
                    appendLine(path)
                    // not the bytes: the transformer's output differs between JDKs
                    prefsLines(file).forEach { appendLine("  $it") }
                } else {
                    appendLine("$path ${sha256(file)}")
                }
            }
        }
    }

    // the stash a restore makes is named by the time; the start's own waiting one keeps its name
    // without youmo-backup's own, the undo's snapshot among them
    private fun filesUnder(root: File, waiting: Set<String>) = root.walkTopDown().onEnter { !it.name.startsWith(".youmo-") }.filter { !it.name.startsWith(".youmo-") }.filter { it.isFile }.map { file ->
        val path = file.relativeTo(root).invariantSeparatorsPath
        val stash = "engine/${RestoreStash.DIR}/"
        val normal = if (path.startsWith(stash)) {
            val name = path.removePrefix(stash).substringBefore('/')
            if (name in waiting) path else stash + "<new>" + path.removePrefix(stash + name)
        } else path
        normal to file
    }.sortedBy { it.first }.toList()

    private fun sha256(file: File) = MessageDigest.getInstance("SHA-256").digest(file.readBytes()).joinToString("") { "%02x".format(it) }

    private fun prefsElements(file: File): List<Element> {
        val doc = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(file)
        return doc.documentElement.childNodes.let { nodes -> (0 until nodes.length).map(nodes::item) }.filterIsInstance<Element>()
    }

    private fun valueOf(e: Element) = when (e.tagName) {
        "string" -> e.textContent
        "set" -> e.getElementsByTagName("string").let { s -> (0 until s.length).map { s.item(it).textContent }.sorted().toString() }
        else -> e.getAttribute("value")
    }

    // one line each, as a value may hold newlines
    private fun prefsLines(file: File) = prefsElements(file).map { "${it.tagName} ${it.getAttribute("name")}=${valueOf(it).replace("\n", "\\n")}" }.sorted()

    private fun prefsOf(file: File) = prefsElements(file).associate { it.getAttribute("name") to valueOf(it) }

    /** A release's backup made this build's own: the test runs as another package, which the import would refuse. */
    private fun asOurs(zip: File, prefs: (String) -> String = { it }) = ByteArrayOutputStream().also { bytes ->
        val released = "io.github.sraw.youmo"
        ZipFile(zip).use { from ->
            ZipOutputStream(bytes).use { to ->
                for (entry in from.entries()) {
                    val name = if (entry.name == "shared_prefs/${released}_preferences.xml") {
                        "shared_prefs/${UserDataOrigin.preferencesFile(BuildConfig.APPLICATION_ID)}"
                    } else entry.name
                    to.putNextEntry(ZipEntry(name))
                    val data = from.getInputStream(entry).readBytes()
                    to.write(
                        when {
                            name == "metadata.json" -> data.decodeToString().replace("\"$released\"", "\"${BuildConfig.APPLICATION_ID}\"").encodeToByteArray()
                            name.startsWith("shared_prefs/") -> prefs(data.decodeToString()).encodeToByteArray()
                            else -> data
                        },
                    )
                }
            }
        }
    }.toByteArray().inputStream()

    /** [source] restored to an empty phone, then what a phone in use has that no backup brings. */
    private fun makeFull(source: String, name: String) {
        phoneStorage()
        val root = folder.newFolder(name)
        ownRecords(root)
        internal.addressCounts.setValue("")
        internal.rememberedAddresses.setValue("")
        UserDataManager.import(asOurs(resource("backups/legacy/$source.zip")), dirsUnder(root)).getOrThrow()
        File(root, "databases/$CLIPBOARD_DATABASE.imported").delete()
        val stash = File(root, "engine/${RestoreStash.DIR}")
        stash.listFiles()!!.single().renameTo(File(stash, "1700000000000"))
        fun put(path: String, text: String) = File(root, path).apply { parentFile!!.mkdirs() }.writeText(text)
        put("files/host-config/conf/pinyin.conf", "[Fuzzy]\nVE_UE=False\n")
        put("external/data/pinyin/commonwords.txt", "澜境花园\n")
        put("external/data/pinyin/rarechars.txt", "囧\n")
        put("external/data/voice/writing.txt", "星舰\t氪金星舰\n")
        put("external/data/data/quickphrase.d/x.mb", "yx someone@example.com\n")
        put("external/data/punctuation/punc.mb.zh_CN", ", ，\n")
        put("external/theme/v4/tide/theme.xml", "<theme name=\"tide\"/>\n")
        put("files/layouts/tide-18.xml", "<keyboard id=\"tide-18\"/>\n")
        put("engine/pinyin.log", "氪金星舰\n")
        put("engine/words.blocked", "量子\n")
        put("no_backup/theme-layouts-restored", "list\ntide\n")
        put("no_backup/theme-separator-restored", "tide\n")
        put("recently_used/symbol", "★\n※\n")
        val prefsFile = File(root, "shared_prefs/${UserDataOrigin.preferencesFile(BuildConfig.APPLICATION_ID)}")
        prefsFile.writeText(
            prefsFile.readText().replace(
                "</map>",
                "    <string name=\"${internal.addressCounts.key}\">3\t北京市海淀区澜境花园</string>\n" +
                    "    <string name=\"${internal.rememberedAddresses.key}\">北京市海淀区澜境花园</string>\n</map>",
            ),
        )
        val out = File("src/test/resources/backups/$name").apply { deleteRecursively() }
        val db = File(root, "databases/$CLIPBOARD_DATABASE")
        fun clip(db: SQLiteDatabase, text: String, pinned: Int, sensitive: Int) = db.execSQL(
            "INSERT INTO ${ClipboardEntry.TABLE_NAME}(text, pinned, timestamp, type, deleted, sensitive) VALUES(?, ?, 1700000000000, 'text/plain', 0, ?)",
            arrayOf<Any>(text, pinned, sensitive),
        )
        SQLiteDatabase.openDatabase(db.path, null, SQLiteDatabase.OPEN_READWRITE).use {
            clip(it, "example-password-123", 0, 1)
            it.enableWriteAheadLogging()
            it.rawQuery("PRAGMA wal_autocheckpoint=0", null).use { c -> c.moveToFirst() }
            clip(it, "最近复制的澜境花园", 0, 0)
            clip(it, "收藏的 someone@example.com", 1, 0)
            // open: the last two only in the log, as on a phone whose clipboard has not closed it
            root.copyRecursively(out)
        }
        File(out, "databases/$CLIPBOARD_DATABASE-shm").delete()
        check(File(out, "databases/$CLIPBOARD_DATABASE-wal").length() > 32) { "no frames in the log" }
        // a journal whose first byte is 0 is not hot: SQLite does not play it back
        File(out, "databases/$CLIPBOARD_DATABASE-journal").writeBytes(ByteArray(512))
    }

    private companion object {
        // 0.6's, and the older ones it drops
        val SWIPES = setOf(
            "key_swipes", "swipe_up", "swipe_down", "swipe_up_position", "swipe_down_position",
            "swipe_symbol_behavior", "swipe_layers", "key_shortcuts", "punctuation_position", "shortcut_mark_position",
        )
    }
}
