/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 */
package org.fcitx.fcitx5.android.data

import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.KotlinHost
import org.fcitx.fcitx5.android.core.backupZip
import org.fcitx.fcitx5.android.core.phoneStorage
import org.fcitx.fcitx5.android.core.rawPrefs
import org.fcitx.fcitx5.android.core.zipOf
import org.fcitx.fcitx5.android.data.layout.ThemeLayoutsToList
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.BuiltinPacks
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.CANGJIE
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.ENGLISH
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.PINYIN
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.SHUANGPIN
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.STROKE
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.WUBI
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupFavorite
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupKind
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupLocal
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupNamedPath
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupOwn
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupPlatform
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupSkipReason
import org.fcitx.fcitx5.android.host.EngineOptions
import org.fcitx.fcitx5.android.host.HandwritingRetire
import org.fcitx.fcitx5.android.host.Profile
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeFalse
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.util.UUID

/** 0.7.2's backups restored on Android: its own by the old rules, another platform's item by item. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class PortableRestoreTest {

    @get:Rule
    val folder = TemporaryFolder()

    private val realRestored = ThemeLayoutsToList.restoredFile
    private val themeKey = "normal_mode_theme"

    @Before
    fun storage() {
        phoneStorage()
        ThemeLayoutsToList.restoredFile = { File(folder.root, "no_backup/theme-layouts-restored") }
    }

    @After
    fun asItWas() {
        ThemeLayoutsToList.restoredFile = realRestored
        importedUserDataMarker(FcitxApplication.getInstance()).delete()
        rawPrefs().edit().remove(themeKey).commit()
    }

    /** As on a phone: the external storage a volume of its own. */
    private fun phone(name: String, config: String = "files/host-config") = File(folder.root, name).let { root ->
        File(root, "files").mkdirs()
        File(root, "external").mkdirs()
        UserDataManager.Dirs(
            File(root, "shared_prefs"), File(root, "databases"), File(root, "external"), File(root, "files/recently_used"), File(root, "files/engine"),
            File(root, config), File(root, "files/host-data"), File(root, "files/host-theme"),
            layouts = File(root, "files/layouts"), volumes = listOf(File(root, "files"), File(root, "external")),
        )
    }

    private fun File.put(path: String, text: String) = File(this, path).apply { parentFile!!.mkdirs() }.writeText(text)

    private fun pack(name: String) = File("../lib/keyboard-scene/src/commonMain/themes/deep-blue.xml").readText().replaceFirst("name=\"deep-blue\"", "name=\"$name\"")

    // never into the trash, which a thread is deleting
    private fun tree(root: File): Map<String, String> {
        fun under(dir: File): List<File> = dir.listFiles().orEmpty().filter { !it.name.startsWith(".youmo-") }.flatMap { if (it.isDirectory) under(it) else listOf(it) }
        return under(root).associate { it.toRelativeString(root) to it.readText() }.toSortedMap()
    }

    /** [android]: the old entries' names, each with its file. */
    private fun written(from: UserDataManager.Dirs, platform: BackupPlatform = BackupPlatform.ANDROID, android: Map<String, File> = emptyMap(), settings: String = "{}", methods: List<String> = listOf(PINYIN)): File {
        val out = File(folder.root, "${UUID.randomUUID()}.youmobackup")
        val caps = UserDataManager.phoneCaps(from).let { if (platform == BackupPlatform.ANDROID) it else it.copy(platform = platform, owns = emptyList(), restores = it.restores - BackupKind.ANDROID) }
        PhoneBackup(from).backups.export(
            caps,
            BackupOwn(
                1, if (platform == BackupPlatform.ANDROID) BuildConfig.APPLICATION_ID else null, 1000, """{"v":1,"values":$settings}""",
                """{"v":1,"enabled":[${methods.joinToString { "\"$it\"" }}],"offered":["$PINYIN","$ENGLISH"]}""",
                listOf(BackupFavorite("收藏", 5, false, "")), emptyList(), emptyList(), android.map { (name, file) -> BackupNamedPath(name, file.path) },
            ),
            null, out.path,
        )
        return out
    }

    private fun undo(dirs: UserDataManager.Dirs) = PhoneBackup(dirs).run {
        assertNotNull(backups.undoInfo())
        settle(backups.undo(UUID.randomUUID().toString(), BackupLocal("", "")))
    }

    private fun androids(): Pair<UserDataManager.Dirs, Map<String, File>> {
        val old = phone("old")
        old.sharedPrefs.put(UserDataOrigin.preferencesFile("${BuildConfig.APPLICATION_ID_ROOT}.other"), "<map />")
        old.config.put("profile", "the backup's")
        old.data.put("pinyin/customphrase", "a,1=新\n")
        old.data.put("data/quickphrase.d/x.mb", "yx 邮箱\n")
        old.theme.put("v4/薄荷/theme.xml", pack("薄荷"))
        old.external.put("notes/a.txt", "the backup's")
        old.engine.put("words.added", "ci 词\n")
        val android = listOf(old.sharedPrefs to "shared_prefs", old.external to "external", old.engine to "engine").flatMap { (dir, name) ->
            dir.walkTopDown().filter { it.isFile }.map { "$name/${it.toRelativeString(dir)}" to it }
        } + ("external/config/profile" to File(old.config, "profile"))
        return old to android.toMap()
    }

    private fun inUse() = phone("new").apply {
        sharedPrefs.put(UserDataOrigin.preferencesFile(BuildConfig.APPLICATION_ID), "<map><string name=\"x\">y</string></map>")
        dataBases.put("clbdb", "the phone's")
        dataBases.put("clbdb-wal", "its log")
        config.put("conf/other.conf", "x")
        data.put("pinyin/customphrase", "a,1=旧\n")
        data.put("pinyin/commonwords.txt", "旧\n")
        theme.put("v4/mine/theme.xml", pack("mine"))
        external.put("notes/a.txt", "the phone's")
        external.put("notes/b.txt", "the phone's")
    }

    /** Backups an iPhone simulator made (iOS `BackupTests.testABackupSaysThatNoKeysWereCopied`): with no mark, as 0.8.0 writes, and as now. */
    @Test
    @Uat("ST-610")
    fun keysChangedOnAnIPhoneAreNotCopiedToTheKeysOf17AndStrokes() {
        for (made in listOf("ios-keys-unmarked", "ios-keys")) {
            rawPrefs().edit().remove("key_lists").remove("key_swipes").commit()
            try {
                val file = File("src/test/resources/backups/xplat/$made.youmobackup")
                assertFalse(UserDataManager.read(file.inputStream(), phone(made)).restore().stillPending)
                // as the next start does
                AppPrefs(rawPrefs()).dropRetired()
                for (key in listOf("key_lists", "key_swipes")) {
                    val text = rawPrefs().getString(key, null).orEmpty()
                    assertTrue("$made $key: $text", "full/h" in text && "t9/2" in text)
                    assertFalse("$made $key: $text", "luan17/" in text || "stroke/" in text)
                }
            } finally {
                rawPrefs().edit().remove("key_lists").remove("key_swipes").commit()
            }
        }
    }

    @Test
    fun androidsOwnGoesByTheOldRulesOnBothVolumesTheClipboardKeptAndIsUndone() {
        val (old, android) = androids()
        val phone = inUse()
        val root = File(folder.root, "new")
        val before = tree(root)
        val read = UserDataManager.read(written(old, android = android).inputStream(), phone)
        assertTrue(read.preview.androidSame)
        assertEquals("read alone, nothing changes", before, tree(root))
        assertFalse(read.restore().stillPending)
        val now = tree(root)
        assertEquals("the settings under this package's name", "<map />", now["shared_prefs/${UserDataOrigin.preferencesFile(BuildConfig.APPLICATION_ID)}"])
        assertEquals("the phone's" to "its log", now["databases/clbdb"] to now["databases/clbdb-wal"])
        assertTrue(now.getValue("databases/favorites-to-merge.json").contains("收藏"))
        assertEquals("the backup's" to null, now["files/host-config/profile"] to now["files/host-config/conf/other.conf"])
        assertEquals("a,1=新\n" to null, now["files/host-data/pinyin/customphrase"] to now["files/host-data/pinyin/commonwords.txt"])
        assertEquals("yx 邮箱\n", now["files/host-data/data/quickphrase.d/x.mb"])
        assertTrue("files/host-theme/v4/薄荷/theme.xml" in now && "files/host-theme/v4/mine/theme.xml" in now)
        assertEquals("the backup's" to "the phone's", now["external/notes/a.txt"] to now["external/notes/b.txt"])
        assertTrue(now.keys.any { it.startsWith("files/engine/learn.restore/") && it.endsWith("/words.added") })
        assertTrue(importedUserDataMarker(FcitxApplication.getInstance()).exists())
        assertFalse(undo(phone).stillPending)
        assertEquals(before, tree(root))
    }

    @Test
    @Uat("ST-371")
    fun theAuxCodeTableGoesOnceAsItsOwnItemAndABackupWithoutOneLeavesThePhones() {
        val (old, android) = androids()
        old.engine.put("auxcode.txt", "啊=kk\n")
        old.engine.put("auxcode.txt.7.0.part", "half an import")
        assertTrue(PortableBackup.picked(old, copied = false).none { it.first.startsWith("engine/auxcode.txt") })
        val beside = listOf("learn.log.kept", "learn.log.staged", "learn.order-notice", "learn.clearing")
        beside.forEach { old.engine.put(it, "this phone's") }
        assertTrue(PortableBackup.picked(old, copied = false).none { it.first.removePrefix("engine/") in beside })
        val phone = inUse()
        val table = File(phone.engine, "auxcode.txt")
        phone.engine.put("auxcode.txt", "啊=aa\n")
        val read = UserDataManager.read(written(old, android = android).inputStream(), phone)
        assertTrue(read.preview.androidSame)
        assertTrue(read.preview.restore.any { it.kind == BackupKind.AUX_CODE })
        read.restore()
        assertEquals("啊=kk\n", table.readText())
        assertFalse(undo(phone).stillPending)
        assertEquals("啊=aa\n", table.readText())

        File(old.engine, "auxcode.txt").delete()
        UserDataManager.read(written(old, android = android).inputStream(), phone).restore()
        assertEquals("啊=aa\n", table.readText())
    }

    @Test
    @Uat("ST-371")
    fun undoingARestoredAuxCodeTableOntoAPhoneWithoutOneDeletesIt() {
        val (old, android) = androids()
        old.engine.put("auxcode.txt", "啊=kk\n")
        val phone = inUse()
        val table = File(phone.engine, "auxcode.txt")
        assertFalse(table.exists())
        UserDataManager.read(written(old, android = android).inputStream(), phone).restore()
        assertEquals("啊=kk\n", table.readText())
        assertFalse(undo(phone).stillPending)
        assertFalse(table.exists())
    }

    // 17 MB: past what a restore takes
    @Test
    fun aSkippedItemLeavesThePhonesOwn() {
        val (old, android) = androids()
        File(old.data, "pinyin/customphrase").writeText("a,1=新\n".repeat(17 shl 17))
        val phone = inUse()
        val read = UserDataManager.read(written(old, android = android).inputStream(), phone)
        assertEquals(listOf(BackupKind.CUSTOM_PHRASE to BackupSkipReason.BAD_ITEM), read.preview.skip.map { it.kind to it.reason })
        read.restore()
        assertEquals("a,1=旧\n", File(phone.data, "pinyin/customphrase").readText())
        assertFalse("what it has not goes as before", File(phone.data, "pinyin/commonwords.txt").exists())
    }

    @Test
    fun anotherPlatformsIsRestoredItemByItemAndUndone() {
        val ios = phone("ios")
        ios.data.put("pinyin/customphrase", "a,1=新\n")
        val phone = inUse()
        val root = File(folder.root, "new")
        rawPrefs().edit().putString(themeKey, "我的#dark").commit()
        val before = tree(root)
        // ThemeManager did it for the first test's app
        BuiltinPacks.unpack(BuiltinPacks.dir(appContext)) { BuiltinPacks.open(appContext, it) }
        val themes = UserDataManager.phoneCaps(phone).themes
        val suya = themes.single { it.id == "suya" }.here
        val backup = written(ios, BackupPlatform.IOS, settings = """{"normal_mode_theme":"$suya#light","PageSize":9,"Fuzzy/V_U":true}""", methods = listOf(ENGLISH, PINYIN))
        val read = UserDataManager.read(backup.inputStream(), phone)
        assertFalse(read.preview.androidSame)
        assertFalse(read.restore().stillPending)
        assertEquals("$suya#light", rawPrefs().getString(themeKey, null))
        val options = EngineOptions().apply { load(File(phone.config, EngineOptions.PATH).readText()) }
        assertEquals("9" to "True", options["PageSize"] to options["Fuzzy/V_U"])
        assertEquals(listOf(ENGLISH, PINYIN), Regex("(?m)^Name=($ENGLISH|$PINYIN)$").findAll(File(phone.config, "profile").readText()).map { it.groupValues[1] }.toList())
        assertEquals("a,1=新\n", File(phone.data, "pinyin/customphrase").readText())
        assertTrue("not emptied there: no editor", File(phone.data, "pinyin/commonwords.txt").exists())
        assertFalse("its prefs are written, not replaced", importedUserDataMarker(FcitxApplication.getInstance()).exists())
        assertFalse(undo(phone).stillPending)
        assertEquals("我的#dark", rawPrefs().getString(themeKey, null))
        assertEquals(before, tree(root))
    }

    @Test
    @Uat("PR-153")
    fun theInputMethodsInUseStay() {
        val phone = inUse()
        val settings = PhoneSettings(rawPrefs(), phone.config)
        settings.writeInputMethods("""{"enabled":["$PINYIN","$SHUANGPIN","$ENGLISH"]}""")
        val profile = File(phone.config, "profile")
        val before = profile.readText()
        fun list() = Regex("(?m)^Name=((?:engine|keyboard)-.*)$").findAll(profile.readText()).map { it.groupValues[1] }.toList()
        val backup = written(phone("ios"), BackupPlatform.IOS, methods = listOf(ENGLISH))
        fun restore() = assertFalse(UserDataManager.read(backup.inputStream(), phone).restore().stillPending)
        restore()
        assertEquals(listOf(ENGLISH, PINYIN, SHUANGPIN), list())
        assertFalse(undo(phone).stillPending)
        assertEquals(before, profile.readText())
        restore()
        restore()
        assertEquals("the same file again", listOf(ENGLISH, PINYIN, SHUANGPIN), list())
    }

    private fun profile(vararg methods: String, default: String = ENGLISH, more: String = "") =
        "[Groups/0]\nName=默认\nDefault Layout=us\nDefaultIM=$default\n" +
            methods.withIndex().joinToString("") { (i, m) -> "[Groups/0/Items/$i]\nName=$m\nLayout=${if (i == 0) "dvorak" else ""}\n" } + more + "[GroupOrder]\n0=默认\n"

    private fun loaded(dirs: UserDataManager.Dirs) = Profile.load(File(dirs.config, "profile").readText(), KotlinHost.available + HandwritingRetire.OLD, "none")

    /** An Android's own backup, whose profile is [text]; none for null. */
    private fun androidBackup(name: String, text: String?, vararg more: Pair<String, String>): File {
        val old = phone(name)
        old.config.put("conf/other.conf", "its")
        if (text != null) old.config.put("profile", text)
        for ((path, its) in more) old.theme.put(path, its)
        return written(old, android = old.config.listFiles()!!.flatMap { f -> f.walkTopDown().filter { it.isFile } }.associateBy { "external/config/${it.toRelativeString(old.config)}" })
    }

    private fun restored(backup: File, phone: UserDataManager.Dirs) = UserDataManager.read(backup.inputStream(), phone).also { assertTrue(it.preview.androidSame) }.restore()

    @Test
    @Uat("PR-153")
    fun androidsOwnListIsMergedToo() {
        val another = "[Groups/1]\nName=B\nDefault Layout=us\nDefaultIM=\n[Groups/1/Items/0]\nName=$STROKE\nLayout=\n"
        val backup = androidBackup("old", profile(WUBI, CANGJIE, ENGLISH, more = another))
        val phone = inUse()
        phone.config.put("profile", profile(PINYIN, SHUANGPIN, ENGLISH, default = SHUANGPIN))
        val root = File(folder.root, "new")
        val before = tree(root)
        assertFalse(restored(backup, phone).stillPending)
        val merged = listOf(WUBI, CANGJIE, ENGLISH, PINYIN, SHUANGPIN)
        fun check(why: String) = loaded(phone).let { p ->
            assertEquals(why, merged to ENGLISH, p.current.items.map { it.name } to p.current.defaultInputMethod)
            assertEquals("$why: the rest is the backup's", listOf("dvorak", "", "") to listOf(STROKE), p.current.items.take(3).map { it.layout } to p.groups.single { it.name == "B" }.items.map { it.name })
        }
        check("once")
        assertFalse(undo(phone).stillPending)
        assertEquals(before, tree(root))
        repeat(2) { assertFalse(restored(backup, phone).stillPending) }
        check("the same file again")

        val new = phone("installed")
        new.config.put("profile", profile(PINYIN, ENGLISH))
        repeat(2) {
            assertFalse(restored(backup, new).stillPending)
            assertEquals("as installed, it gave way", merged.take(3), loaded(new).current.items.map { it.name })
        }
    }

    @Test
    @Uat("PR-153")
    fun aProfileThatSaysNoneLeavesThePhones() {
        val own = profile(PINYIN, SHUANGPIN, ENGLISH)
        for ((name, text) in listOf("none" to null, "unread" to "x", "later" to profile("engine-later"))) {
            val phone = phone("to-$name").apply { config.put("profile", own) }
            assertFalse(restored(androidBackup(name, text), phone).stillPending)
            assertEquals(name, own to "its", File(phone.config, "profile").readText() to File(phone.config, "conf/other.conf").readText())
        }
        val none = phone("to-first")
        assertFalse(restored(androidBackup("first", own), none).stillPending)
        assertEquals("the phone has none", own, File(none.config, "profile").readText())

        // 0.6.0's, for the next start to make 拼音
        val old = phone("to-060").apply { config.put("profile", profile(WUBI, ENGLISH)) }
        assertFalse(restored(androidBackup("060", profile(HandwritingRetire.OLD, ENGLISH)), old).stillPending)
        assertEquals(listOf(HandwritingRetire.OLD, ENGLISH, WUBI), loaded(old).current.items.map { it.name })
        assertEquals(listOf(PINYIN, ENGLISH, WUBI), loaded(old).retireHandwriting().profile.current.items.map { it.name })
    }

    // ConfigHome's NOT_MOVED: the configuration on the external storage still, another volume
    @Test
    @Uat("PR-153")
    fun aListOnTheExternalStorageIsMergedThere() {
        val phone = phone("new", "external/config").apply { config.put("profile", profile(PINYIN, SHUANGPIN, ENGLISH)) }
        val root = File(folder.root, "new")
        val before = tree(root)
        assertFalse(restored(androidBackup("old", profile(WUBI, ENGLISH)), phone).stillPending)
        assertEquals(listOf(WUBI, ENGLISH, PINYIN, SHUANGPIN), loaded(phone).current.items.map { it.name })
        assertFalse(undo(phone).stillPending)
        assertEquals(before, tree(root))
        // the phone's list left, and the backup's as it is
        assertFalse(restored(androidBackup("none", null), phone).stillPending)
        assertEquals(before["external/config/profile"], File(phone.config, "profile").readText())
        assertFalse(restored(androidBackup("same", profile(SHUANGPIN, PINYIN, ENGLISH)), phone).stillPending)
        assertEquals(profile(SHUANGPIN, PINYIN, ENGLISH), File(phone.config, "profile").readText())
    }

    @Test
    @Uat("PR-153")
    fun aBackupLeftWithEnglishAloneKeepsThePinyinInstalled() {
        val phone = phone("new").apply { config.put("profile", profile(PINYIN, ENGLISH)) }
        // 0.4's 九键拼音, gone since
        assertFalse(restored(androidBackup("old", profile("engine-t9", ENGLISH)), phone).stillPending)
        assertEquals(listOf(ENGLISH, PINYIN), loaded(phone).current.items.map { it.name })
    }

    @Test
    @Uat("PR-153")
    fun aRestoreBrokenOffHalfWayMergesTheListOnceItGoesOn() {
        val backup = androidBackup("old", profile(WUBI, ENGLISH), "v4/薄荷/theme.xml" to pack("薄荷"))
        val phone = inUse()
        phone.config.put("profile", profile(PINYIN, SHUANGPIN, ENGLISH))
        phone.theme.put("v4/薄荷/theme.xml", pack("薄荷") + "<!-- the phone's -->")
        val root = File(folder.root, "new")
        val before = tree(root)
        // a directory not writable moves nowhere
        val stuck = File(phone.theme, "v4/薄荷")
        stuck.setWritable(false)
        try {
            assumeFalse(File(stuck, "x").runCatching { createNewFile() }.getOrDefault(false))
            assertTrue(restored(backup, phone).stillPending)
        } finally {
            stuck.setWritable(true)
        }
        PhoneBackup(phone).run { assertFalse(settle(backups.recover()).stillPending) }
        assertEquals(listOf(WUBI, ENGLISH, PINYIN, SHUANGPIN), loaded(phone).current.items.map { it.name })
        assertFalse(undo(phone).stillPending)
        assertEquals(before, tree(root))
    }

    @Test
    @Uat("PR-104")
    fun aTablesAutoSelectFromBeforeTopOnNextTopsAsItDid() {
        val phone = inUse()
        val conf = File(phone.config, EngineOptions.PATH)
        conf.parentFile!!.mkdirs()
        conf.writeText(EngineOptions().apply { set("Wubi/AutoSelect", EngineOptions.TRUE); set("Wubi/TopOnNext", EngineOptions.TRUE) }.text())
        // this app's exports carry every engine key, so an older backup's settings, as a restore hands them over, go in here
        PhoneSettings(rawPrefs(), phone.config).writeSettings("""{"v":1,"values":{"Wubi/AutoSelect":false,"Erbi/AutoSelect":false,"Erbi/TopOnNext":true}}""")
        val options = EngineOptions().apply { load(conf.readText()) }
        assertEquals("False" to "False", options["Wubi/AutoSelect"] to options["Wubi/TopOnNext"])
        assertEquals("a backup of 0.7.3 has both", "False" to "True", options["Erbi/AutoSelect"] to options["Erbi/TopOnNext"])
    }

    @Test
    fun wholeSentencesGoesWithABackupAndOneWithoutItLeavesThePhones() {
        val phones = listOf("from", "to").map { phone(it) }
        val confs = phones.map { File(it.config, EngineOptions.PATH).apply { parentFile!!.mkdirs() } }
        confs[0].writeText(EngineOptions().apply { set("WubiPinyin/Sentence", EngineOptions.TRUE) }.text())
        val to = PhoneSettings(rawPrefs(), phones[1].config)
        fun on(group: String = "WubiPinyin") = EngineOptions().apply { load(confs[1].readText()) }["$group/Sentence"]
        to.writeSettings(PhoneSettings(rawPrefs(), phones[0].config).carried().settingsJson)
        assertEquals("each table's its own", "True" to "False", on() to on("Wubi"))
        to.writeSettings("""{"v":1,"values":{"Wubi/Hint":false}}""")
        assertEquals("a backup of 0.8.0", "True", on())
    }

    @Test
    fun settingsNotWrittenAreWrittenAtTheNextStart() {
        val phone = inUse()
        val conf = File(phone.config, EngineOptions.PATH)
        // the write fails: a directory in its place
        File(conf, "x").mkdirs()
        val pending = UserDataManager.read(written(phone("ios"), BackupPlatform.IOS, settings = """{"PageSize":9}""").inputStream(), phone).restore()
        assertEquals(true to "Io", pending.stillPending to pending.reason)
        conf.deleteRecursively()
        PhoneBackup(phone).run { assertFalse(settle(backups.recover()).stillPending) }
        assertEquals("9", EngineOptions().apply { load(conf.readText()) }["PageSize"])
    }

    @Test
    fun aBackupReadAndCancelledLeavesNothing() {
        val phone = inUse()
        val read = UserDataManager.read(written(phone("ios"), BackupPlatform.IOS).inputStream(), phone)
        read.heartbeat()
        read.discard()
        assertNull(File(folder.root, "new/files/.youmo-restore").list())
    }

    @Test
    fun anOldBackupIsNoNewOne() {
        assertTrue(UserDataManager.isPortable(written(phone("ios"), BackupPlatform.IOS).inputStream()))
        assertFalse(UserDataManager.isPortable(backupZip()))
    }

    // the kind is asked for before the user is: what is no backup of either gets no confirmation
    @Test
    fun whatHasNoFirstEntryIsNoBackupOfEitherKind() {
        val new = written(phone("ios"), BackupPlatform.IOS).readBytes()
        for (cut in listOf(ByteArray(0), "no zip".encodeToByteArray(), ByteArray(4096), new.copyOf(4), new.copyOf(40), zipOf())) {
            assertEquals("${cut.size}", appContext.getString(R.string.exception_user_data_not_a_backup), runCatching { UserDataManager.isPortable(cut.inputStream()) }.exceptionOrNull()?.message)
        }
        // its reading failed, which says nothing of what it is
        val gone = object : InputStream() {
            override fun read(): Int = throw IOException("offline")
        }
        assertEquals("offline", runCatching { UserDataManager.isPortable(gone) }.exceptionOrNull()?.message)
    }
}
