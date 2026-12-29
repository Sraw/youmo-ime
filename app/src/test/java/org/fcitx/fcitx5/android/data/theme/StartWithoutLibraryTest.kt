/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.theme

import android.content.SharedPreferences
import androidx.core.content.edit
import androidx.preference.PreferenceManager
import java.io.ByteArrayOutputStream
import java.io.File
import java.util.concurrent.Executor
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.layout.CustomKeyboards
import org.fcitx.fcitx5.android.data.layout.CustomLayouts
import org.fcitx.fcitx5.android.data.layout.ThemeLayoutsToList
import org.fcitx.fcitx5.android.uat.withoutLibrary
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowToast

/** The engine library does not load at one start: nothing of the user's themes is written, dropped or renamed for it, and the next start does all this one left. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class StartWithoutLibraryTest : ThemePackFixture() {

    private val prefs get() = PreferenceManager.getDefaultSharedPreferences(appContext)
    private val before get() = PreferenceManager.getDefaultSharedPreferences(appContext.createDeviceProtectedStorageContext())
    private val noBackup get() = appContext.noBackupFilesDir
    private val slots = ThemeManager.prefs.run { listOf(normalModeTheme, lightModeTheme, darkModeTheme) }

    private val realBackground = ThemeLayoutsToList.background
    private val realMain = ThemeLayoutsToList.mainThread
    private var stored: Map<String, *> = emptyMap<String, Any>()
    private var storedBefore: Map<String, *> = emptyMap<String, Any>()

    @Before
    fun atOnce() {
        stored = HashMap(prefs.all)
        storedBefore = HashMap(before.all)
        ThemeLayoutsToList.background = Executor { it.run() }
        ThemeLayoutsToList.mainThread = Executor { it.run() }
    }

    @After
    fun asFound() {
        ThemeLayoutsToList.background = realBackground
        ThemeLayoutsToList.mainThread = realMain
        clear()
        prefs.put(stored)
        before.put(storedBefore)
        ThemeLookMigration.monetLook = null
        forget()
    }

    private fun SharedPreferences.put(all: Map<String, *>) = edit(commit = true) {
        clear()
        all.forEach { (k, v) ->
            @Suppress("UNCHECKED_CAST")
            when (v) {
                is Boolean -> putBoolean(k, v)
                is Int -> putInt(k, v)
                is Long -> putLong(k, v)
                is Float -> putFloat(k, v)
                is String -> putString(k, v)
                is Set<*> -> putStringSet(k, v as Set<String>)
            }
        }
    }

    private fun clear() {
        dir.deleteRecursively()
        CustomLayouts.dir().deleteRecursively()
        noBackup.listFiles()!!.filter { it.name.startsWith("theme-") }.forEach { it.delete() }
    }

    private fun forget() {
        ThemePackFiles.forgetListings()
        ThemeFilesManager.forgetSwept()
        CustomLayouts.forgetAll()
        CustomKeyboards.forget()
    }

    // an upgrade from 0.5: themes of 1.0 and 3.0, one in a file of another name, packs of 0.6.0, one replacing a 3.0
    // theme when the app was killed, one that never drew its first frame, and the key style settings of then
    private fun upgrade() {
        clear()
        prefs.put(stored)
        dir.mkdirs()
        File(dir, "old.json").writeText(OLD.replace("NAME", "old"))
        File(dir, "elsewhere.json").writeText(OLD.replace("NAME", "named"))
        File(dir, "mine.json").writeText(CustomThemeSerializer.write(TestThemes.TransparentDark.deriveCustomNoBackground("mine")))
        File(dir, "later.json").writeText("""{"version":"9.0","name":"later"}""")
        val qwerty = File("../lib/keyboard-scene/src/commonTest/data/qwerty-060.xml").readText()
        for (name in listOf("mine", "crash")) {
            val at = File(packs, name).apply { mkdirs() }
            File(at, "theme.xml").writeText(nord.replace("name=\"nord\"", "name=\"$name\""))
            File(at, "layouts").mkdirs()
            File(at, "layouts/qwerty.xml").writeText(qwerty)
        }
        File(packs, "broken").mkdirs()
        File(packs, "broken/theme.xml").writeText("<theme")
        ThemeFilesManager.replacingFile().writeText("mine\n")
        File(noBackup, "theme-pack-drawing").writeText("crash")
        prefs.edit(commit = true) {
            slots.zip(listOf("old", "mine", "crash#dark")).forEach { (slot, name) -> putString(slot.key, name) }
            putBoolean("key_border", false)
            putInt("key_radius", 10)
        }
        before.put(prefs.all.filterKeys { it !in ThemeLookMigration.KEYS })
        ThemeLookMigration.monetLook = null
        ThemeManager.syncToDeviceEncryptedStorage()
        before.edit(commit = true) { slots.forEach { putString(it.key, prefs.getString(it.key, null)) } }
        forget()
        ShadowToast.reset()
    }

    // what a process does at its start, and once the phone is unlocked
    private fun start() {
        forget()
        ThemeSeparators.addSeparatorsOnce()
        ThemeManager.refreshThemes()
        ThemeManager.consultPackCrash()
        ThemeManager.init(appContext.resources.configuration)
        ThemeManager.syncToDeviceEncryptedStorage()
    }

    // a copy of a built-in theme is named by chance, a pack's layouts are listed with the time
    private fun String.unnamed() = replace(Regex("@\\d{13}\\b"), "@<time>").replace(Regex("[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}"), "<uuid>")

    private fun left(): Map<String, Map<String, String>> = mapOf(
        "settings" to prefs.all.entries.associate { it.key to it.value.toString().unnamed() },
        "settings before the unlock" to before.all.entries.associate { it.key to it.value.toString().unnamed() },
        "themes" to files(dir),
        "layouts" to files(CustomLayouts.dir()),
        "marks" to files(noBackup),
    )

    private fun files(root: File) = tree(root).entries.associate { (k, v) -> k.unnamed() to v.unnamed() }

    @Test
    fun nothingIsDoneToTheUsersThemesAndTheNextStartDoesItAll() {
        upgrade()
        start()
        val always = left()
        // by name: files of one second are listed in any order
        val listed = ThemeManager.getAllThemes().map { it.name.unnamed() }.sorted()
        assertTrue("$listed", listed.containsAll(listOf("old", "named", "mine#dark", "crash#dark")))
        assertFalse("replaced by its pack", "mine" in listed)
        assertFalse("key_border" in always.getValue("settings"))
        assertTrue("id=\"apostrophe\"" in always.getValue("themes").getValue("v4/mine/layouts/qwerty.xml"))

        upgrade()
        val was = left()
        withoutLibrary {
            start()
            assertEquals(was, left())
            // the four built-in ones all the same, and one of them in use
            assertEquals(BuiltinThemeFiles.FILES.map { it.first }, ThemeManager.getAllThemes().map { (it as Theme.Builtin).file }.distinct())
            assertTrue(ThemeManager.activeTheme is Theme.Builtin)
            assertNull("no file said to be broken", ShadowToast.getLatestToast())
            // the system's dark mode turned, the list opened
            ThemeManager.onSystemPlatteChange(appContext.resources.configuration)
            ThemeManager.refreshThemes()
            assertEquals(was, left())
        }
        start()
        assertEquals(always, left())
        assertEquals(listed, ThemeManager.getAllThemes().map { it.name.unnamed() }.sorted())
    }

    @Test
    fun whatNeedsTheEngineIsSaidToAndTakesNothing() {
        val theme = TestThemes.TransparentDark.deriveCustomNoBackground("t")
        ThemeManager.saveTheme(theme)
        val was = tree(dir)
        val json = zip("t.json" to CustomThemeSerializer.write(theme))
        val said = appContext.getString(R.string.engine_unavailable_here)
        withoutLibrary {
            for (bytes in listOf(json, sample(), zip("theme.xml" to "<theme"))) {
                assertEquals(said, open(bytes).exceptionOrNull()!!.localizedMessage)
            }
            assertEquals(said, ThemeFilesManager.exportTheme(theme, ByteArrayOutputStream()).exceptionOrNull()!!.localizedMessage)
            ShadowToast.reset()
            assertFalse(ThemeManager.saveTheme(theme))
            assertEquals(said, ShadowToast.getTextOfLatestToast())
        }
        assertEquals(was, tree(dir))
        assertEquals(emptyList<String>(), unpacking.list().orEmpty().toList())
    }

    // those there are listed again at the next start, not unpacked anew
    @Test
    fun theAppsOwnPacksStayUnpacked() {
        val root = BuiltinPacks.dir(appContext)
        val was = tree(root)
        assertTrue(was.isNotEmpty())
        withoutLibrary {
            assertTrue(BuiltinPacks.unpack(root) { BuiltinPacks.open(appContext, it) })
            assertEquals(emptyList<Theme.Pack>(), BuiltinPacks.list(root, ThemeManager.BuiltinThemes))
            val empty = File(root.parentFile, "none")
            assertFalse(BuiltinPacks.unpack(empty) { BuiltinPacks.open(appContext, it) })
            assertFalse(empty.exists())
        }
        assertEquals(was, tree(root))
    }

    private companion object {
        val OLD = listOf(
            "backgroundColor", "barColor", "keyboardColor", "keyBackgroundColor", "keyTextColor", "altKeyBackgroundColor", "altKeyTextColor",
            "accentKeyBackgroundColor", "accentKeyTextColor", "keyPressHighlightColor", "keyShadowColor", "spaceBarColor", "dividerColor",
            "clipboardEntryColor",
        ).withIndex().joinToString(",", """{"name":"NAME","isDark":true,"backgroundImage":null,""", ""","version":"1.0"}""") { (i, c) -> "\"$c\":${-1 - i}" }
    }
}
