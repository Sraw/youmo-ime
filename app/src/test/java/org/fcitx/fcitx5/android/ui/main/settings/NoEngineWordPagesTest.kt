/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.DialogInterface
import android.os.Looper
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import androidx.appcompat.app.AlertDialog
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.core.EngineBridge
import org.fcitx.fcitx5.android.core.EngineNotLoaded
import org.fcitx.fcitx5.android.core.EngineNotices
import org.fcitx.fcitx5.android.core.FakeHostApi
import org.fcitx.fcitx5.android.core.HostApi
import org.fcitx.fcitx5.android.core.phoneStorage
import org.fcitx.fcitx5.android.data.pack.TestShelves
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.runtime.ImportLayer
import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.fcitx.fcitx5.android.uat.SettingsHarness
import org.fcitx.fcitx5.android.until
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowDialog
import org.robolectric.shadows.ShadowToast
import java.io.IOException
import java.time.Duration

/** The word pages with no engine to read: each says why where its words go, never "no words" or "unlock first". */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class NoEngineWordPagesTest {

    private val api = FakeHostApi().apply { learned = { LearningResult.Unavailable } }

    // Rust's no-data doors throw an IOException that need not name the pack as its cause
    private val noData = object : HostApi by api {
        override suspend fun userWords(kind: UserWord.Kind): List<UserWord> = throw IOException("the text pack is Missing")

        override suspend fun importBatches(): List<ImportLayer.Batch> = throw IOException("the text pack is Missing")
    }

    private val st = SettingsHarness(api, host = noData)

    @Before
    fun unlocked() = phoneStorage()

    @After
    fun close() {
        st.close()
        TestShelves.use()
    }

    private fun idled() = shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(100))

    private fun field(v: View): EditText? = v as? EditText ?: (v as? ViewGroup)?.let { g -> (0 until g.childCount).firstNotNullOfOrNull { field(g.getChildAt(it)) } }

    @Test
    fun theWordListSaysWhyOnceAndASearchKeepsIt() {
        TestShelves.use(text = false)
        st.open(SettingsRoute.UserWordList(UserWord.Kind.ADDED.name))
        val why = st.s(R.string.engine_pack_first)
        until("said", { st.texts() }, step = ::idled) { why in st.texts() }
        // on the page, not toasted as well
        assertEquals(0, ShadowToast.shownToastCount())
        checkNotNull(field(st.page.requireView())).setText("n")
        repeat(10) { idled() }
        assertFalse(st.s(R.string.word_list_empty) in st.texts())
        until("still said", { st.texts() }, step = ::idled) { why in st.texts() }
    }

    // each door the table's pages call failing; the imports listed or not
    private var listed = false
    private val failing = object : HostApi by api {
        override suspend fun importBatches(): List<ImportLayer.Batch> =
            if (listed) listOf(ImportLayer.Batch(1, "a.txt", 20000, 3, 3)) else throw IOException("imported lists")

        override suspend fun dropImport(batch: Int): Int? = throw IOException("drop an import")

        override suspend fun userWordCounts(): Map<UserWord.Kind, Int> = throw IOException("user word counts")
    }

    // a page's rows show once the dictionaries are read off the main thread
    private fun SettingsHarness.click(key: String) {
        until("the row $key", step = ::idled) { preferences().any { it.key == key } }
        preferences().first { it.key == key }.performClick()
    }

    private fun SettingsHarness.dropTheImport() {
        until("the imported lists", step = ::idled) { ShadowDialog.getLatestDialog() is AlertDialog }
        (ShadowDialog.getLatestDialog() as AlertDialog).listView.performItemClick(null, 0, 0)
        idled()
        (ShadowDialog.getLatestDialog() as AlertDialog).getButton(DialogInterface.BUTTON_POSITIVE).performClick()
    }

    // a harness of its own: each row its packs, engine and toasts
    private fun toasted(expected: Int, route: SettingsRoute, text: Boolean = true, library: Boolean = true, act: SettingsHarness.() -> Unit) {
        TestShelves.use(text = text)
        ShadowToast.reset()
        ShadowDialog.reset()
        val maker = EngineBridge.engineMaker
        EngineNotices.sayer = EngineNotices.Sayer { _, _ -> true }
        val down = if (library) {
            null
        } else {
            EngineBridge.engineMaker = { throw UnsatisfiedLinkError("no libyoumo_engine_ffi.so") }
            EngineBridge().also { it.engines }
        }
        val h = SettingsHarness(api, host = failing)
        try {
            h.open(route)
            h.act()
            val want = h.s(expected)
            until("toasted", { ShadowToast.getTextOfLatestToast() }, step = ::idled) { ShadowToast.getTextOfLatestToast() == want }
        } finally {
            h.close()
            down?.close()
            EngineBridge.engineMaker = maker
            // close already clears down; a sound one made so later tests do not start with this one's loadFailed
            if (down != null) EngineBridge().run { engines; close() }
            EngineNotices.sayer = null
            EngineNotices.forgetToldOnce()
            listed = false
        }
    }

    @Test
    fun thePagesOfFilesTheLibraryReadsSayWhyAndAreLeft() {
        val words = CommonWordsFragment.load
        val phrases = PinyinCustomPhraseFragment.load
        val quick = QuickPhraseFragment.load
        val gone: () -> Nothing = { throw EngineNotLoaded(UnsatisfiedLinkError("no libyoumo_engine_ffi.so")) }
        CommonWordsFragment.load = gone
        PinyinCustomPhraseFragment.load = gone
        QuickPhraseFragment.load = gone
        fun left(route: SettingsRoute) = toasted(R.string.engine_unavailable_here, route) {
            until("left", step = ::idled) {
                page !is CommonWordsFragment && page !is PinyinCustomPhraseFragment && page !is QuickPhraseFragment
            }
        }
        try {
            assertRows(
                "常用词" to { left(SettingsRoute.CommonWords) },
                "自定义短语" to { left(SettingsRoute.PinyinCustomPhrase) },
                "快速输入" to { left(SettingsRoute.QuickPhrase()) },
            )
        } finally {
            CommonWordsFragment.load = words
            PinyinCustomPhraseFragment.load = phrases
            QuickPhraseFragment.load = quick
        }
    }

    // why, where there is no engine (no pack, no library); the page's own failure with the engine up and the phone unlocked
    @Test
    fun aFailingDoorToastsWhyOrThatItFailed() {
        val dict = SettingsRoute.PinyinDict()
        assertRows(
            "imported lists, no text pack" to { toasted(R.string.engine_pack_first, dict, text = false) { click("imported_lists") } },
            "imported lists, the engine up" to { toasted(R.string.dict_change_failed, dict) { click("imported_lists") } },
            "imported lists, no engine library" to {
                toasted(R.string.engine_unavailable_here, dict, library = false) { click("imported_lists") }
            },
            "an import dropped, the engine up" to {
                listed = true
                toasted(R.string.dict_change_failed, dict) {
                    click("imported_lists")
                    dropTheImport()
                }
            },
            "the learned cleared, the engine up" to {
                toasted(R.string.learning_clear_failed, SettingsRoute.UserWords) { click("learning_clear_learned") }
            },
        )
    }

    @Test
    fun theKeptBackupsSayWhyNotWithNoTextPack() {
        TestShelves.use(text = false)
        st.open(SettingsRoute.LearningBackups)
        val why = st.s(R.string.engine_pack_first)
        until("said", { st.titles() }, step = ::idled) { why in st.titles() }
    }
}
