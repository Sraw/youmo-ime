/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.content.DialogInterface
import android.content.Intent
import android.net.Uri
import android.os.Looper
import android.widget.TextView
import androidx.viewpager2.widget.ViewPager2
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.zipOf
import org.fcitx.fcitx5.android.data.layout.CustomKeyboards
import org.fcitx.fcitx5.android.data.layout.CustomLayouts
import org.fcitx.fcitx5.android.data.layout.ThemeLayoutsToList
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeFilesManager
import org.fcitx.fcitx5.android.data.theme.ThemeMakerTestdata
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.keyboard.forgetTheTestsLayouts
import org.fcitx.fcitx5.android.input.layout.CustomLayoutFiles
import org.fcitx.fcitx5.android.pack.PackManifest
import org.fcitx.fcitx5.android.ui.main.MainActivity
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.ui.main.settings.theme.ThemeFragment
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowDialog
import org.robolectric.shadows.ShadowToast
import java.io.ByteArrayInputStream
import java.io.File
import java.io.InputStream
import java.time.Duration
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** Themes and keyboard layouts another app opens with this one: asked about by 外观's own import. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class OpenedLooksUatTest : SettingsPageUat() {

    @get:Rule
    val folder = TemporaryFolder()

    private val dirWas = CustomKeyboards.dir
    private val realListed = ThemeLayoutsToList.listedFile
    private val realRestored = ThemeLayoutsToList.restoredFile
    private val realTrying = ThemeLayoutsToList.tryingFile

    @Before
    fun ours() {
        CustomKeyboards.dir = { File(folder.root, "layouts") }
        ThemeLayoutsToList.listedFile = { File(folder.root, "no_backup/listed") }
        ThemeLayoutsToList.restoredFile = { File(folder.root, "no_backup/restored") }
        ThemeLayoutsToList.tryingFile = { File(folder.root, "no_backup/trying") }
        emptyThemes()
    }

    @After
    fun asItWas() {
        forgetTheTestsLayouts(dirWas)
        ThemeLayoutsToList.listedFile = realListed
        ThemeLayoutsToList.restoredFile = realRestored
        ThemeLayoutsToList.tryingFile = realTrying
        CustomLayouts.forgetAll()
        AppPrefs.getInstance().keyboard.keyboardLayoutsOffered.setValue("")
        emptyThemes()
    }

    private fun emptyThemes() {
        ThemeFilesManager.themeDir.deleteRecursively()
        ThemeFilesManager.themeDir.mkdirs()
        ThemeFilesManager.listThemes()
        ThemeManager.refreshThemes()
    }

    private val nameless = Uri.parse("content://media/external/downloads/7")

    private fun intent(uri: Uri) =
        Intent(RuntimeEnvironment.getApplication(), MainActivity::class.java).setAction(Intent.ACTION_VIEW).setDataAndType(uri, "application/octet-stream")

    private fun answers(uri: Uri, input: () -> InputStream) =
        shadowOf(RuntimeEnvironment.getApplication().contentResolver).registerInputStreamSupplier(uri, input)

    private fun opened(bytes: ByteArray, uri: Uri = nameless) {
        answers(uri) { ByteArrayInputStream(bytes) }
        st.newIntent(intent(uri))
    }

    private fun theme(name: String) = ThemeMakerTestdata.file(name).readBytes()

    private fun layout(name: String) = ThemeMakerTestdata.maker("examples/layouts/$name").readBytes()

    private fun title() = ShadowDialog.getLatestDialog()?.takeIf { it.isShowing }
        ?.findViewById<TextView>(androidx.appcompat.R.id.alertTitle)?.text?.toString()

    private fun message() = dialog().findViewById<TextView>(android.R.id.message)?.text?.toString()

    private fun tap(button: Int) = dialog().getButton(button).performClick()

    private fun tab() = KeyboardHarness.all(activity.window.decorView).filterIsInstance<ViewPager2>().first().currentItem

    private fun own(): List<Theme> = ThemeManager.getAllThemes().filter { (it is Theme.Pack && !it.builtin) || it is Theme.Custom }

    private fun later() = shadowOf(Looper.getMainLooper()).idleFor(Duration.ofSeconds(2))

    @Test
    @Uat("ST-535")
    fun aThemePackIsShownAndComesInOnlyByTheUsersTap() {
        opened(theme("from-maker.theme"))
        until("外观") { page is ThemeFragment }
        assertEquals(0, tab())
        until("asked: ${title()}") { title() != null && title() != s(R.string.loading) }
        assertTrue("${title()} ${message()}", title() != s(R.string.import_error))
        tap(DialogInterface.BUTTON_NEGATIVE)
        later()
        assertEquals(emptyList<Theme>(), own())

        opened(theme("from-maker.theme"))
        until("asked again") { title() != null && title() != s(R.string.loading) }
        tap(DialogInterface.BUTTON_POSITIVE)
        until("in: ${title()}") { own().isNotEmpty() }

        // back on the page, and the page made anew: not asked again
        open(SettingsRoute.Packs)
        activity.onBackPressedDispatcher.onBackPressed()
        until("back") { page is ThemeFragment }
        st.recreate()
        later()
        assertEquals(null, title())
    }

    /** The app's own page imports one at once: another app's file is asked about first. */
    @Test
    @Uat("ST-535")
    fun anOlderThemeIsAskedAboutTooWhereAnotherAppOpensIt() {
        val uri = Uri.parse("content://downloads/files/mine.theme")
        opened(theme("from-app.theme"), uri)
        until("asked: ${title()}") { title() == s(R.string.theme_pack_import_title, "from-app") }
        assertTrue("${message()}", s(R.string.theme_pack_replaces) !in message().orEmpty())
        tap(DialogInterface.BUTTON_NEGATIVE)
        later()
        assertEquals(emptyList<Theme>(), own())

        opened(theme("from-app.theme"), uri)
        until("asked again") { title() == s(R.string.theme_pack_import_title, "from-app") }
        tap(DialogInterface.BUTTON_POSITIVE)
        until("in: ${title()}") { own().singleOrNull() is Theme.Custom }

        // the user's own of that name goes: said before it does
        later()
        opened(theme("from-app.theme"), uri)
        until("asked once more") { title() == s(R.string.theme_pack_import_title, "from-app") }
        assertTrue("${message()}", s(R.string.theme_pack_replaces) in message().orEmpty())
        tap(DialogInterface.BUTTON_NEGATIVE)
        later()
    }

    /** Turned while the question is up, or while the file is still read: asked again on the page made anew. */
    @Test
    @Uat("ST-537")
    fun aFileNotYetAnsweredIsAskedAboutAgainAfterATurn() {
        opened(layout("azerty.layout"))
        until("asked: ${title()}") { title() == s(R.string.layout_import_title, "AZERTY") }
        val first = dialog()
        st.recreate()
        until("asked again: ${title()}") { title() == s(R.string.layout_import_title, "AZERTY") && dialog() !== first }
        assertEquals(2, tab())
        tap(DialogInterface.BUTTON_NEGATIVE)
        later()
        st.recreate()
        later()
        assertEquals("answered: not again", null, title())

        opened(zipOf(PackManifest.NAME to "{}"), Uri.parse("content://media/external/downloads/10"))
        until("the pack asked about") { title() == s(R.string.packs) }
        val pack = dialog()
        st.recreate()
        until("asked again: ${title()}") { title() == s(R.string.packs) && dialog() !== pack }
        tap(DialogInterface.BUTTON_NEGATIVE)
    }

    /** 现在就用在, left up as another file opens: gone with its page, whatever comes next. */
    @Test
    @Uat("ST-537")
    fun theQuestionAfterAnImportGoesWithItsPage() {
        // the import saves to the app's folder, not the test's
        CustomKeyboards.dir = { CustomLayouts.dir() }
        CustomKeyboards.forget()
        opened(layout("azerty.layout"))
        until("asked: ${title()}") { title() == s(R.string.layout_import_title, "AZERTY") }
        tap(DialogInterface.BUTTON_POSITIVE)
        until("asked where to use it") {
            CustomLayouts.list().isNotEmpty() && ShadowDialog.getLatestDialog().isShowing &&
                title() !in listOf(s(R.string.loading), s(R.string.layout_import_title, "AZERTY"))
        }
        val use = dialog()
        opened(theme("from-maker.theme"), Uri.parse("content://media/external/downloads/11"))
        until("the theme asked about: ${title()}") { page is ThemeFragment && tab() == 0 && title() != null && dialog() !== use && title() != s(R.string.loading) }
        assertTrue("still over the next page", !use.isShowing)
    }

    @Test
    @Uat("ST-536")
    fun aLayoutIsAskedAboutOnItsTab() {
        opened(layout("azerty.layout"))
        until("外观") { page is ThemeFragment }
        assertEquals(2, tab())
        until("asked: ${title()}") { title() == s(R.string.layout_import_title, "AZERTY") }
        assertEquals(emptyList<String>(), CustomLayouts.list().map { it.name })
        tap(DialogInterface.BUTTON_POSITIVE)
        until("in") { CustomLayouts.list().map { it.name } == listOf("AZERTY") }
    }

    @Test
    @Uat("ST-537")
    fun aFileOnlyNamedAsOneIsRefusedByItsImport() {
        opened("no theme".toByteArray(), Uri.parse("content://downloads/files/a.theme"))
        until("the theme refused: ${title()}") { title() == s(R.string.import_error) }
        assertTrue(page is ThemeFragment)
        ShadowDialog.getLatestDialog().dismiss()

        opened(ByteArray(CustomLayoutFiles.MAX_BYTES.toInt() + 1) { ' '.code.toByte() }, Uri.parse("content://downloads/files/a.layout"))
        until("the layout refused: ${title()}") { title() == s(R.string.import_error) }
        assertEquals(s(R.string.layout_import_too_big), message())
        ShadowDialog.getLatestDialog().dismiss()

        // gone, or the other app's grant is: its own import says so
        val gone = Uri.parse("content://downloads/files/gone.theme")
        answers(gone) { throw SecurityException("no grant") }
        st.newIntent(intent(gone))
        until("not opened: ${title()}") { title() == s(R.string.import_error) }
        ShadowDialog.getLatestDialog().dismiss()
        assertEquals(emptyList<Theme>(), own())
        assertEquals(emptyList<CustomLayouts.Entry>(), CustomLayouts.list())

        val before = ShadowToast.shownToastCount()
        opened("<svg/>".toByteArray())
        until("neither") { ShadowToast.shownToastCount() > before }
        assertEquals(s(R.string.opened_file_not_importable), ShadowToast.getTextOfLatestToast())
    }

    @Test
    @Uat("ST-537")
    fun ofTwoOpenedQuicklyTheLastIsAskedAbout() {
        // the first still being read as the second comes
        val held = CountDownLatch(1)
        val slow = Uri.parse("content://media/external/downloads/8")
        answers(slow) {
            held.await(10, TimeUnit.SECONDS)
            ByteArrayInputStream(theme("from-maker.theme"))
        }
        st.newIntent(intent(slow))
        opened(layout("azerty.layout"))
        until("the layout asked about: ${title()}") { title() == s(R.string.layout_import_title, "AZERTY") }
        held.countDown()
        later()
        assertEquals(2, tab())
        assertEquals(s(R.string.layout_import_title, "AZERTY"), title())

        // asked about already: its question goes, for the next one's
        val first = dialog()
        opened(layout("k17.layout"), Uri.parse("content://media/external/downloads/9"))
        until("the next asked about: ${title()}") { title() != null && title() != s(R.string.loading) && dialog() !== first }
        assertTrue("the first still up", !first.isShowing)
        val pack = dialog()
        opened(zipOf(PackManifest.NAME to "{}"), Uri.parse("content://media/external/downloads/10"))
        until("the pack asked about") { title() == s(R.string.packs) }
        val asked = dialog()
        opened(theme("from-maker.theme"), Uri.parse("content://media/external/downloads/11"))
        until("the theme asked about: ${title()}") { page is ThemeFragment && tab() == 0 && title() != null && dialog() !== asked && title() != s(R.string.loading) }
        assertTrue("the pack's still up", !asked.isShowing)
        assertTrue("the layout's still up", !pack.isShowing)
    }

    @Test
    @Uat("ST-535")
    fun aLayoutStartsTheAppAndOneOpensOverAnotherPage() {
        answers(nameless) { ByteArrayInputStream(layout("azerty.layout")) }
        st = SettingsHarness(api, intent(nameless))
        until("asked at a cold start: ${title()}") { page is ThemeFragment && title() == s(R.string.layout_import_title, "AZERTY") }
        dialog().dismiss()
        activity.onBackPressedDispatcher.onBackPressed()
        idle()
        open(SettingsRoute.Theme)
        open(SettingsRoute.Clipboard)
        opened(theme("from-maker.theme"))
        until("asked over another page: ${title()}") { page is ThemeFragment && title() != null && title() != s(R.string.loading) }
    }
}
