/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.theme

import org.fcitx.fcitx5.android.scene.SceneConsts
import org.fcitx.fcitx5.android.uat.Pixels
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.layout.CustomLayouts
import org.fcitx.fcitx5.android.data.layout.ThemeLayoutsToList
import org.fcitx.fcitx5.android.engine.rs.SkinCodec
import org.fcitx.fcitx5.android.engine.rs.SkinPicture
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSkin
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSkinNote
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSkinTold
import org.fcitx.fcitx5.android.input.theme.ThemeAssetLimits
import org.fcitx.fcitx5.android.scene.layout.LayoutCheck
import org.fcitx.fcitx5.android.scene.theme.SoundKey
import org.fcitx.fcitx5.android.uat.SkinUatSamples
import org.fcitx.fcitx5.android.uat.SkinUatSamples.Spoil
import org.fcitx.fcitx5.android.uat.SkinUatSamples.keys
import org.fcitx.fcitx5.android.uat.SkinUatSamples.qwertyRows
import org.fcitx.fcitx5.android.ui.main.settings.layout.LayoutTexts
import org.fcitx.fcitx5.android.ui.main.settings.theme.ThemePackDialogs
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File
import java.io.IOException
import java.util.concurrent.CountDownLatch

/** Another input method's skin converted and taken as a 4.0 pack; skins made here (none third-party in the repo). */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class)
class ThemeSkinImportTest : ThemePackFixture() {
    private val realCodec = ThemeFilesManager.skinCodec

    // a skin's pictures are real ones, another theme's the fixture's
    @Before
    fun realPictures() {
        val faked = ThemeFilesManager.probe
        ThemeFilesManager.probe = object : ThemeFilesManager.AssetProbe {
            override fun imageSize(file: File) = real.imageSize(file) ?: faked.imageSize(file)
            override fun fontReads(file: File) = real.fontReads(file) || faked.fontReads(file)
        }
    }

    @After
    fun realCodec() {
        ThemeFilesManager.skinCodec = realCodec
    }

    // the app's codec, [first] run before each picture
    private fun watched(first: () -> Unit) {
        ThemeFilesManager.skinCodec = object : SkinCodec by realCodec {
            override fun picture(file: File, mostPixels: Long): SkinPicture? {
                first()
                return realCodec.picture(file, mostPixels)
            }
        }
    }

    private fun img(p: Pixels): ByteArray = SkinUatSamples.png(p)

    private fun skinZip(vararg files: Pair<String, ByteArray>): ByteArray = SkinUatSamples.zip(files.toMap())

    private val qwertyKeys: String = keys(qwertyRows)

    // a key face (6 px transparent margin), a panel picture, colours, a click; [keys] its 26 keys' board
    private fun baidu(name: String = "Sea Breeze", keys: String? = null, nine: String? = null): ByteArray {
        val face = Pixels(162, 180).also { it.paste(Pixels.filled(150, 168, 0xFFFFFFFF.toInt()), 6, 6) }
        val letters = keys ?: "qwertyuiopasdfghjklzxcvbnm".mapIndexed { i, c ->
            "[KEY$i]\nVIEW_RECT=${(i % 10) * 108},${i / 10 * 150},108,150\nBACK_STYLE=1\nFORE_STYLE=3\nCENTER=$c\n"
        }.joinToString("") + "[KEY90]\nBACK_STYLE=2\nFORE_STYLE=3\nCENTER=F38\n"
        return skinZip(
            "Info.txt" to "Name=$name\nAuthor=Ann\n".toByteArray(),
            "demo.png" to img(Pixels.filled(300, 200, 0xFF336699.toInt())),
            "res/keys.png" to img(face),
            "res/keys.til" to "[IMG1]\nSOURCE_RECT=0,0,162,180\nINNER_RECT=30,30,102,120\n".toByteArray(),
            "res/panel.png" to img(Pixels.filled(108, 60, 0xFFDDE4EE.toInt())),
            "res/panel.til" to "[IMG1]\nSOURCE_RECT=0,0,108,60\n".toByteArray(),
            "res/click.wav" to SkinUatSamples.wav(60),
            "port/res/default.css" to "[STYLE1]\nNM_IMG=keys,1\nHL_COLOR=cccccc\n[STYLE2]\nNM_COLOR=aabbcc\n[STYLE3]\nNM_COLOR=222222\n[STYLE4]\nNM_IMG=panel,1\n[STYLE7]\nPRESS_SOUND_PATH=click.wav\n".toByteArray(),
            "port/gen.ini" to "[PANEL]\nSIZE=1080,600\nBACK_STYLE=4\nSOUND_STYLE=7\n[CAND]\nVIEW_RECT=0,0,1080,126\n".toByteArray(),
            "port/cand1.cnd" to "[CAND]\nFORE_STYLE=3\n".toByteArray(),
            "port/py_26.ini" to letters.toByteArray(),
            *listOfNotNull(nine?.let { "port/py_9.ini" to it.toByteArray() }).toTypedArray(),
        )
    }

    private fun skin(bytes: ByteArray, name: String = "sea.bds") = ThemeFilesManager.openSkin(bytes.inputStream(), name, ThemeManager.getAllThemes())

    private fun skinRefusal(bytes: ByteArray, name: String = "sea.bds") = skin(bytes, name).exceptionOrNull()!!.message

    @Test
    fun aBaiduSkinIsShownAsAPackThenTaken() {
        val pack = skin(baidu()).getOrThrow()
        val staged = pack.staged
        assertEquals("Sea Breeze", staged.name)
        assertEquals("Ann", staged.theme.meta!!.author)
        assertEquals(mapOf(SoundKey.LETTER to "sound-letter.wav"), staged.theme.sounds)
        assertTrue(RsSkinNote.LAYOUT in pack.notes.keys)
        assertTrue(pack.fromSkin)
        // the key face cut to its body
        assertEquals(150 to 168, real.imageSize(File(staged.from, "l-key-n.png")))
        assertTrue(File(staged.from, "board.png").isFile)
        assertTrue(File(staged.from, "preview.png").isFile)
        // what did not carry over, told with what it is
        val text = ThemePackDialogs.confirmText(appContext, pack)
        assertTrue(text, text.contains(appContext.getString(R.string.theme_pack_skin_notes)))
        assertTrue(text, text.contains(appContext.getString(R.string.theme_pack_skin_note_layout)))
        pack.commit().getOrThrow()
        assertTrue(File(packs, "Sea Breeze/theme.xml").isFile)
        assertFalse(unpacking.listFiles().orEmpty().any { it.isDirectory && it.list().orEmpty().isNotEmpty() })
    }

    @Test
    fun aSkinWithoutANameIsNamedAsItsFile() {
        assertEquals("my skin", skin(baidu(name = ""), "my skin.bdi").getOrThrow().staged.name)
    }

    @Test
    fun whatIsNoSkinIsRefusedWithWhy() {
        fun s(id: Int, vararg args: String) = appContext.getString(id, *args)
        assertEquals(s(R.string.exception_skin_not_zip), skinRefusal("hello".toByteArray()))
        assertEquals(s(R.string.exception_skin_sogou_encrypted), skinRefusal("Skin\u0003\u0000xxxx".toByteArray(), "pc.ssf"))
        assertEquals(s(R.string.exception_skin_unsafe_name, "../evil.ini"), skinRefusal(skinZip("../evil.ini" to byteArrayOf(1))))
        assertEquals(s(R.string.exception_skin_sogou_pc), skinRefusal(skinZip("skin.ini" to "[x]".toByteArray()), "pc.ssf"))
        assertEquals(s(R.string.exception_skin_unknown), skinRefusal(skinZip("a.txt" to "x".toByteArray())))
        assertEquals(s(R.string.exception_skin_no_keyboard), skinRefusal(skinZip("port/gen.ini" to "[PANEL]".toByteArray())))
        assertEquals(s(R.string.exception_skin_unpacked_too_big), skinRefusal(skinZip("a.png" to ByteArray(8 shl 20))))
        assertEquals(s(R.string.exception_theme_entries, "5000"), skinRefusal(SkinUatSamples.zip((0..5000).associate { "$it" to ByteArray(0) })))
        assertEquals(s(R.string.exception_skin_too_big, "64"), skinRefusal(ByteArray((64 shl 20) + 1)))
        // nothing left unpacked by a refusal
        assertFalse(unpacking.listFiles().orEmpty().any { it.list().orEmpty().isNotEmpty() })
    }

    @Test
    @Uat("ST-406")
    fun aSkinSpoiledAgainstUnpackingImportsAsItsPlainCopy() {
        fun files(bytes: ByteArray) = skin(bytes).getOrThrow().let { pack -> tree(pack.staged.from).also { pack.discard() } }
        val whole = SkinUatSamples.baidu()
        val plain = files(SkinUatSamples.zip(whole))
        for (how in Spoil.entries - Spoil.ENCRYPTED) assertEquals("$how", plain, files(SkinUatSamples.spoiled(whole, how)))
        val encrypted = SkinUatSamples.spoiled(whole, Spoil.ENCRYPTED)
        assertEquals(appContext.getString(R.string.exception_skin_encrypted), skinRefusal(encrypted))
    }

    @Test
    fun aFullStorageIsSaidAsSuchAndLeavesNothing() {
        val full = appContext.getString(R.string.theme_not_saved)
        // the next picture has nowhere to go
        ThemeFilesManager.skinCodec = object : SkinCodec by realCodec {
            override fun picture(file: File, mostPixels: Long) = realCodec.picture(file, mostPixels).also { file.delete() && file.mkdir() }
        }
        assertEquals(full, skinRefusal(baidu()))
        ThemeFilesManager.skinCodec = object : SkinCodec by realCodec {
            override fun unseal(sealed: File, into: File, key: ByteArray, iv: ByteArray): Boolean = throw IOException("write failed: ENOSPC")
        }
        assertEquals(full, skinRefusal(SkinUatSamples.sogouSealed(SkinUatSamples.sogou()), "a.ssf"))
        assertEquals(emptyList<String>(), unpacking.list().orEmpty().toList())
    }

    @Test
    fun aConversionPastItsTimeOrLetGoStopsAtItsNextImage() {
        var decoded = 0
        watched { decoded++ }
        val broken = appContext.getString(R.string.exception_skin_not_zip)
        val was = SkinImport.maxMillis
        try {
            SkinImport.maxMillis = 0
            assertEquals(broken, skinRefusal(baidu()))
            assertEquals(0, decoded)
        } finally {
            SkinImport.maxMillis = was
        }
        Thread.currentThread().interrupt()
        try {
            assertEquals(broken, skinRefusal(baidu()))
        } finally {
            Thread.interrupted()
        }
        assertEquals(0, decoded)
        assertFalse(unpacking.listFiles().orEmpty().any { it.list().orEmpty().isNotEmpty() })
        assertEquals("Sea Breeze", skin(baidu()).getOrThrow().staged.name)
    }

    @Test
    fun aCancelledImportStopsAndLeavesNoPack() = runBlocking {
        val themes = ThemeManager.getAllThemes()
        fun open() = ThemeFilesManager.openSkin(baidu().inputStream(), "sea.bds", themes)
        // parked as a long conversion is, till the import is let go
        fun park(started: CountDownLatch) {
            started.countDown()
            try {
                Thread.sleep(10_000)
            } catch (e: InterruptedException) {
                Thread.currentThread().interrupt()
            }
        }
        var decoded = 0
        val started = CountDownLatch(1)
        watched { if (decoded++ == 0) park(started) }
        var refusal: String? = null
        val stopped = launch(Dispatchers.Default) { ThemeFilesManager.opening { open().also { refusal = it.exceptionOrNull()?.message }.getOrThrow() } }
        started.await()
        stopped.cancelAndJoin()
        assertEquals(appContext.getString(R.string.exception_skin_not_zip), refusal)
        assertEquals(1, decoded)
        // one made after it was let go: removed, as no one will take it
        ThemeFilesManager.skinCodec = realCodec
        val late = CountDownLatch(1)
        var made = false
        val ignored = launch(Dispatchers.Default) {
            ThemeFilesManager.opening {
                park(late)
                Thread.interrupted()
                open().getOrThrow().also { made = true }
            }
        }
        late.await()
        ignored.cancelAndJoin()
        assertTrue(made)
        assertFalse(unpacking.listFiles().orEmpty().any { it.list().orEmpty().isNotEmpty() })
    }

    @Test
    fun aSkinsKeysComeOutAsTheAppsLayout() {
        ThemeFilesManager.versionName = "0.6.3"
        val pack = skin(baidu(keys = qwertyKeys)).getOrThrow()
        assertEquals(listOf("qwerty.xml"), pack.staged.layouts)
        assertFalse(RsSkinNote.LAYOUT in pack.notes || RsSkinNote.LAYOUT_SOME in pack.notes)
        val text = ThemePackDialogs.confirmText(appContext, pack)
        assertTrue(text, text.contains(appContext.resources.getQuantityString(R.plurals.theme_pack_skin_layouts, 1, 1, "Sea Breeze · 26 键")))
        pack.commit(withLayouts = true).getOrThrow()
        assertTrue(File(packs, "Sea Breeze/layouts/qwerty.xml").readText().contains("""id="shift""""))
    }

    @Test
    fun aSkinsBoardsLackingKeysAreListedAsTheUsersOwnAndTold() {
        ThemeFilesManager.versionName = "0.6.3"
        val noBackspace = keys(qwertyRows.map { (x, ks) -> x to ks.filter { it.first != "F36" } })
        // nine keys named by a letter each, an emoji key where 0 is
        val nine = keys(
            listOf(
                173 to listOf("'" to 238, "b" to 238, "e" to 238, "F36" to 193),
                173 to listOf("h" to 238, "k" to 238, "n" to 238, "F40" to 193),
                173 to listOf("q" to 238, "u" to 238, "x" to 238, "F7" to 193),
                0 to listOf("F1" to 173, "F6" to 151, "F7" to 100, "F38" to 462, "F39" to 194),
            ),
        )
        val pack = skin(baidu(keys = noBackspace, nine = nine)).getOrThrow()
        assertEquals(listOf("nine.xml", "qwerty.xml"), pack.staged.layouts.sorted())
        val report = pack.staged.layoutReport
        assertEquals(2, report.listed.size)
        assertTrue(report.unused.toString(), report.unused.isEmpty())
        val ctx = appContext
        val text = ThemePackDialogs.confirmText(ctx, pack)
        fun lacks(board: String, vararg args: String) =
            ctx.getString(R.string.theme_pack_skin_note_layout_lacks, board, LayoutTexts.finding(ctx, LayoutCheck.Finding(0, "lacks", args.toList())))
        assertTrue(text, text.contains(lacks("九键", "digits", "0")))
        assertTrue(text, text.contains(lacks("26 键", "backspace")))
        // said once, with why, in the skin's notes
        assertTrue(text, report.listed.none { text.contains(ctx.getString(R.string.theme_pack_layouts_lacks, it)) })
        pack.commit(withLayouts = true).getOrThrow()
        val dir = File(ctx.cacheDir, "skin-layouts").apply { deleteRecursively(); mkdirs() }
        try {
            val made = ThemeLayoutsToList.run(ThemeFilesManager.listPacks().first { it.file == "Sea Breeze" }, dir)!!
            assertEquals(setOf("nine", "qwerty"), made.map { it.board }.toSet())
            assertEquals(
                mapOf("nine" to listOf(listOf("digits", "0")), "qwerty" to listOf(listOf("backspace"))),
                made.associate { m -> m.board to m.done.problems.filter { it.key == "lacks" }.map { it.args } },
            )
            // in 外观 → 布局
            assertEquals(made.map { it.done.id }.toSet(), CustomLayouts.list(dir).map { it.id }.toSet())
        } finally {
            CustomLayouts.forgetAll()
            dir.deleteRecursively()
        }
    }

    @Test
    fun aFormatToldApartByItsNameIsNotRead() {
        val unread = object : java.io.InputStream() {
            override fun read(): Int = error("read")
        }
        val text = ThemeFilesManager.openSkin(unread, "theme.apk", ThemeManager.getAllThemes()).exceptionOrNull()!!.message
        assertEquals(appContext.getString(R.string.exception_skin_unsupported, appContext.getString(R.string.skin_format_apk)), text)
        val cang = appContext.getString(R.string.exception_skin_unsupported, appContext.getString(R.string.skin_format_cang))
        assertEquals(cang, skinRefusal(skinZip("t/jsonnet/main.jsonnet" to "{}".toByteArray()), "t.zip"))
    }

    @Test
    fun aSkinThatRunsOutOfMemoryOrStackIsRefused() {
        watched { throw OutOfMemoryError() }
        assertEquals(appContext.getString(R.string.exception_skin_unpacked_too_big), skinRefusal(baidu()))
        watched { throw StackOverflowError() }
        assertEquals(appContext.getString(R.string.exception_skin_not_zip), skinRefusal(baidu()))
        assertFalse(unpacking.listFiles().orEmpty().any { it.list().orEmpty().isNotEmpty() })
    }

    @Test
    fun aTrimeThemeAndAFlorisBoardOneInAZip() {
        val yaml = "name: Ink\nauthor: Cy\npreset_color_schemes:\n  default: {back_color: 0x223344, key_back_color: 0xFFFFFF, key_text_color: 0x000000}\n"
        val trime = skin(yaml.toByteArray(), "ink.trime.yaml").getOrThrow()
        assertEquals("Ink", trime.staged.name)
        assertEquals("Cy", trime.staged.theme.meta!!.author)
        val flex = skinZip(
            "extension.json" to """{"themes":[{"id":"moss","label":"Moss"}]}""".toByteArray(),
            "stylesheets/moss.json" to """{"window":{"background":"#e0f0e0"},"key":{"background":"#ffffff"}}""".toByteArray(),
        )
        // a download: a folder holding the .flex
        val pack = skin(skinZip("moss-main/README.md" to byteArrayOf(1), "moss-main/moss.flex" to flex), "moss-main.zip").getOrThrow()
        assertEquals("Moss", pack.staged.name)
        val text = ThemePackDialogs.confirmText(appContext, pack)
        assertTrue(text, text.contains(appContext.getString(R.string.theme_pack_skin_note_panels)))
    }

    @Test
    fun aZipOfNoSkinIsAThemeToRename() {
        val zip = skinZip("Ocean.json" to "{}".toByteArray())
        assertEquals(appContext.getString(R.string.exception_theme_filename, "Ocean.zip"), skinRefusal(zip, "Ocean.zip"))
        // under a skin's own extension: no skin
        assertEquals(appContext.getString(R.string.exception_skin_unknown), skinRefusal(zip, "Ocean.flex"))
    }

    // upstream fcitx5-android's export: a 2.1 `<name>.json` with the picture's two files, a .zip renamed to .theme
    @Test
    fun anUpstreamThemeIsImported() {
        val names = listOf(
            "backgroundColor", "barColor", "keyboardColor", "keyBackgroundColor", "keyTextColor", "candidateTextColor",
            "candidateLabelColor", "candidateCommentColor", "altKeyBackgroundColor", "altKeyTextColor", "accentKeyBackgroundColor",
            "accentKeyTextColor", "keyPressHighlightColor", "keyShadowColor", "popupBackgroundColor", "popupTextColor",
            "spaceBarColor", "dividerColor", "clipboardEntryColor", "genericActiveBackgroundColor", "genericActiveForegroundColor",
        )
        val colours = names.mapIndexed { i, n -> "\"$n\":${0xFF102030.toInt() + i}" }.joinToString(",")
        val json = """{"name":"Ocean","isDark":true,"backgroundImage":{"croppedFilePath":"ocean-cropped.png",""" +
            """"srcFilePath":"ocean-src.png","brightness":60,"cropRect":{"bottom":1600,"left":0,"right":1080,"top":0},""" +
            """"cropRotation":0},$colours,"version":"2.1"}"""
        val zip = skinZip(
            "ocean-cropped.png" to "1080x1600".toByteArray(),
            "ocean-src.png" to "1080x2400".toByteArray(),
            "Ocean.json" to json.toByteArray(),
        )
        val opened = open(zip).getOrThrow() as ThemeFilesManager.Opened.Json
        val (created, theme, migrated) = opened.imported
        assertTrue(created)
        assertTrue(migrated)
        assertEquals("Ocean", theme.name)
        assertTrue(theme.isDark)
        // 2.1's own candidate colours kept (not the 2.0 → 2.1 step's, from the key text)
        assertEquals(0xFF102030.toInt() + 5, theme.candidateTextColor)
        assertEquals(0xFF102030.toInt() + 7, theme.candidateCommentColor)
        assertEquals(0xFF102030.toInt() + 13, theme.keyShadowColor)
        assertEquals(60, theme.look.picture!!.brightness)
    }

    // the Baidu skin with the app's 26 keys, what comes of it changed by [change]
    private fun changed(change: (File, RsSkin) -> RsSkin): ThemeFilesManager.Opened.Pack =
        ThemeFilesManager.converted(ThemeManager.getAllThemes()) { folder ->
            change(folder, SkinImport.convert(baidu(keys = qwertyKeys).inputStream(), "sea.bds", folder) { false })
        }

    private fun withLayout() = changed { _, skin -> skin }

    // "line 3: no such colour" tells one who gave a skin nothing
    @Test
    fun aThemeRefusedOfASkinIsSaidOfTheSkin() {
        val e = runCatching {
            changed { folder, skin ->
                File(folder, "theme.xml").apply { writeText(readText().replace("<style", "<style what")) }
                skin
            }
        }.exceptionOrNull()!!
        assertEquals(appContext.getString(R.string.exception_skin_unusable), e.message)
        assertFalse(unpacking.listFiles().orEmpty().any { it.list().orEmpty().isNotEmpty() })
    }

    @Test
    fun aSkinsLayoutsAreLeftOutUnlessTaken() {
        ThemeFilesManager.versionName = "0.6.3"
        val pack = withLayout()
        assertTrue(pack.fromSkin)
        assertEquals(listOf("qwerty.xml"), pack.staged.layouts)
        val text = ThemePackDialogs.confirmText(appContext, pack)
        assertTrue(text, text.contains(appContext.resources.getQuantityString(R.plurals.theme_pack_skin_layouts, 1, 1, "Sea Breeze · 26 键")))
        pack.commit(withLayouts = false).getOrThrow()
        assertFalse(File(packs, "Sea Breeze/layouts").exists())
        assertTrue(File(packs, "Sea Breeze/theme.xml").readText().contains("""min-app="0.6.0""""))
        withLayout().commit(withLayouts = true).getOrThrow()
        assertTrue(File(packs, "Sea Breeze/layouts/qwerty.xml").isFile)
        assertTrue(File(packs, "Sea Breeze/theme.xml").readText().contains("""min-app="0.6.3""""))
        assertFalse(unpacking.listFiles().orEmpty().any { it.isDirectory && it.list().orEmpty().isNotEmpty() })
    }

    @Test
    fun notesAreToldWithWhatTheyCount() {
        ThemeFilesManager.versionName = "0.6.3"
        val notes = listOf(
            RsSkinNote.LAYOUT_SOME to listOf("nine"), RsSkinNote.TOOLBAR_ICONS to listOf("3"), RsSkinNote.INCLUDES to emptyList(), RsSkinNote.NO_DARK to emptyList(),
            RsSkinNote.LAYOUT_LACKS to listOf("nine\tdigits\t0", "qwerty\tshift"),
        ).map { (note, args) -> RsSkinTold(note, args) }
        val text = ThemePackDialogs.confirmText(appContext, changed { _, skin -> skin.copy(notes = notes) })
        // what a board lacks, one line each, as a user's own layout is told it
        val noZero = appContext.getString(R.string.layout_lacks_digits, "0")
        assertTrue(text, text.contains("· " + appContext.getString(R.string.theme_pack_skin_note_layout_lacks, "九键", noZero)))
        assertTrue(text, text.contains("· " + appContext.getString(R.string.theme_pack_skin_note_layout_lacks, "26 键", appContext.getString(R.string.layout_lacks_shift))))
        assertTrue(text, text.contains(appContext.getString(R.string.theme_pack_skin_note_layout_some, "九键")))
        assertTrue(text, text.contains(appContext.getString(R.string.theme_pack_skin_note_toolbar_icons_count, 3)))
        assertTrue(text, text.contains(appContext.getString(R.string.theme_pack_skin_note_includes)))
        assertTrue(text, text.contains(appContext.getString(R.string.theme_pack_skin_note_no_dark)))
    }

    @Test
    fun everyNoteIsSaid() {
        val withArguments = setOf(RsSkinNote.LAYOUT_SOME, RsSkinNote.LAYOUT_EXTRA, RsSkinNote.LAYOUT_LACKS, RsSkinNote.TOOLBAR_ICONS, RsSkinNote.INCLUDES)
        assertEquals(RsSkinNote.entries.toSet() - withArguments, ThemePackDialogs.SKIN_NOTES.keys)
    }

    @Test
    fun theConvertersShareOfAPackIsThePacks() {
        fun share(of: String) = SceneConsts.number("skin/theme.rs", of).toLong()
        assertEquals(ThemeAssetLimits.MAX_ENTRIES.toLong(), share("MAX_PACK_ENTRIES"))
        assertEquals(ThemeAssetLimits.MAX_TOTAL_BYTES, share("MAX_PACK_BYTES"))
        assertEquals(ThemeAssetLimits.MAX_THEME_XML_BYTES, share("MAX_THEME_XML_BYTES"))
    }

    @Test
    @Uat("ST-101")
    fun aSkinNamedAsABuiltInThemeIsToldApart() {
        assertEquals("nord（皮肤）", skin(baidu(name = "nord")).getOrThrow().staged.name)
        assertEquals("sea", skin(baidu(name = "sea")).getOrThrow().staged.name)
        for (old in BuiltinThemeFiles.LEGACY.keys) {
            val name = skin(baidu(name = old)).getOrThrow().staged.name
            assertTrue(old, name == old || name == "$old（皮肤）")
        }
    }
}
