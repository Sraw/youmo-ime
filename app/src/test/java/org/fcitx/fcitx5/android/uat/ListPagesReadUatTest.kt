/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.net.Uri
import android.os.Looper
import android.view.View
import android.widget.EditText
import android.widget.TextView
import androidx.appcompat.app.AlertDialog
import com.google.android.material.floatingactionbutton.FloatingActionButton
import com.google.android.material.snackbar.BaseTransientBottomBar
import com.google.android.material.snackbar.Snackbar
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.FakeHostApi
import org.fcitx.fcitx5.android.core.phoneStorage
import org.fcitx.fcitx5.android.data.pinyin.CommonWordsManager
import org.fcitx.fcitx5.android.data.pinyin.CustomPhraseManager
import org.fcitx.fcitx5.android.data.pinyin.customphrase.PinyinCustomPhrase
import org.fcitx.fcitx5.android.engine.phrase.CommonWords
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.ui.main.settings.CommonWordsFragment
import org.fcitx.fcitx5.android.ui.main.settings.PinyinCustomPhraseFragment
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.until as waitUntil
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowDialog
import org.robolectric.shadows.ShadowToast
import java.io.ByteArrayInputStream
import java.time.Duration

/**
 * A list page's read of its file once went in as a batch the user added: 「已添加 N 个项目 / 撤销」 offered on opening,
 * its undo deleting what was read. What is read is shown, not added (`DynamicListAdapter.showAll`).
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class ListPagesReadUatTest {

    @Before
    fun phone() = phoneStorage()

    private val api = FakeHostApi()
    private val st = SettingsHarness(api)
    private val activity get() = st.activity

    @After
    fun close() = st.close()

    private fun idle() = st.idle()

    private fun until(what: String, test: () -> Boolean) =
        waitUntil(what, { "; shown ${shown()}" }, step = { shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(100)) }, done = test)

    private fun s(id: Int, vararg args: Any) = st.s(id, *args)

    private fun shown(): List<String> = KeyboardHarness.all(activity.window.decorView)
        .filter { it.isShown && it is TextView }.map { (it as TextView).text.toString() }.toList()

    private fun dialog(): AlertDialog {
        until("a dialog showing") { ShadowDialog.getLatestDialog()?.isShowing == true }
        return ShadowDialog.getLatestDialog() as AlertDialog
    }

    private fun undoOffered() = shown().any { it == s(R.string.undo) }

    private fun undo() =
        KeyboardHarness.all(activity.window.decorView).first { it.isShown && it is TextView && it.text.toString() == s(R.string.undo) }.performClick()

    // the page left: it saves then, and the engine reads it again
    private fun <T> savedAs(read: () -> T): T {
        st.open(SettingsRoute.About)
        until("saved") { "reloadEngine()" in api.calls }
        api.calls.clear()
        return read()
    }

    @Test
    @Uat("WD-65")
    fun openingTheCustomPhrasesOffersNoUndoOfThePhrasesRead() {
        CustomPhraseManager.save(listOf(PinyinCustomPhrase("bj", 1, "北京")))
        try {
            st.open(SettingsRoute.PinyinCustomPhrase)
            until("listed") { shown().any { "北京" in it } }
            idle()
            assertTrue(shown().toString(), shown().none { it == s(R.string.added_n_items, 1) } && !undoOffered())
            // what the page does say of a phrase the user adds, so the snackbar would be seen were it shown
            KeyboardHarness.all(activity.window.decorView).filterIsInstance<FloatingActionButton>().single().performClick()
            idle()
            val d = dialog()
            val fields = KeyboardHarness.all(d.window!!.decorView).filterIsInstance<EditText>().toList()
            listOf("sh", "1", "上海").zip(fields).forEach { (v, f) -> f.setText(v) }
            d.getButton(AlertDialog.BUTTON_POSITIVE).performClick()
            until("said") { shown().any { it == s(R.string.added_x, "sh,1=上海") } }
            assertEquals(listOf("bj,1=北京", "sh,1=上海"), savedAs { CustomPhraseManager.load().map { "${it.key},${it.order}=${it.value}" } })
        } finally {
            CustomPhraseManager.save(emptyList())
        }
    }

    @Test
    @Uat("WD-65")
    fun anImportOfCommonWordsIsUndoneAloneAndOpeningOffersNoUndo() {
        CommonWordsManager.write(CommonWords.parse("米字旁[mi'zi'pang] 米 糸\n木字旁[mu'zi'pang] 木\n").words)
        try {
            st.open(SettingsRoute.CommonWords)
            until("read") { shown().any { it.startsWith("木字旁") } }
            idle()
            assertTrue(shown().toString(), !undoOffered())
            val file = Uri.parse("content://words.test/import.txt")
            shadowOf(activity.contentResolver).registerInputStream(file, ByteArrayInputStream("你好[ni'hao] 您好\n".toByteArray()))
            (st.page as CommonWordsFragment).importWords(file)
            dialog().getButton(AlertDialog.BUTTON_POSITIVE).performClick()
            until("imported") { shown().any { it.startsWith("你好 → 您好") } }
            idle()
            assertTrue(shown().toString(), s(R.string.common_words_import_done, 1, 0) in shown())
            undo()
            until("undone") { shown().none { it.startsWith("你好 → 您好") } }
            assertTrue(shown().toString(), shown().any { it.startsWith("木字旁") })
            shadowOf(activity.contentResolver).registerInputStream(file, ByteArrayInputStream("你好[ni'hao] 您好\n".toByteArray()))
            (st.page as CommonWordsFragment).importWords(file)
            dialog().getButton(AlertDialog.BUTTON_POSITIVE).performClick()
            until("imported again") { shown().any { it.startsWith("你好 → 您好") } }
            assertEquals(
                listOf("米字旁[mi'zi'pang] 米 糸", "木字旁[mu'zi'pang] 木", "你好[ni'hao] 您好"),
                savedAs { CommonWordsManager.load().words.map { it.toString() } },
            )
        } finally {
            CommonWordsManager.write(CommonWords.EMPTY)
        }
    }

    // the one bar says an import's count, its undo taking back this import's rows alone; an import adding none: a toast
    @Test
    @Uat("WD-37")
    fun anImportSaysItsCountOnTheUndoBarThatTakesBackOnlyIt() {
        CustomPhraseManager.save(listOf(PinyinCustomPhrase("bj", 1, "北京")))
        try {
            st.open(SettingsRoute.PinyinCustomPhrase)
            until("listed") { shown().any { "北京" in it } }
            val toasts = ShadowToast.shownToastCount()
            val file = Uri.parse("content://phrases.test/import.txt")
            shadowOf(activity.contentResolver).registerInputStream(file, ByteArrayInputStream("bj,1=北京\nsh,1=上海\n".toByteArray()))
            (st.page as PinyinCustomPhraseFragment).importPhrases(file)
            until("said") { s(R.string.import_phrases_done, 1) in shown() }
            assertTrue(shown().toString(), s(R.string.added_n_items, 1) !in shown())
            assertEquals(toasts, ShadowToast.shownToastCount())
            // its time read off the bar, which Robolectric never takes down on its own
            val text = KeyboardHarness.all(activity.window.decorView).first { it.isShown && it is TextView && it.text.toString() == s(R.string.import_phrases_done, 1) } as TextView
            assertTrue("max lines ${text.maxLines}", text.maxLines >= 3)
            // the bar's layout class is protected: reached by name
            val layoutClass = Class.forName("com.google.android.material.snackbar.BaseTransientBottomBar\$SnackbarBaseLayout")
            val layout = generateSequence(text as View) { it.parent as? View }.first(layoutClass::isInstance)
            val bar = layoutClass.getDeclaredField("baseTransientBottomBar").apply { isAccessible = true }.get(layout)
            // the duration set, not getDuration's: that is the accessibility manager's timeout for it
            val duration = BaseTransientBottomBar::class.java.getDeclaredField("duration").apply { isAccessible = true }.getInt(bar)
            assertEquals(Snackbar.LENGTH_LONG, duration)
            KeyboardHarness.all(activity.window.decorView).first { it.isShown && it is TextView && it.text.toString() == s(R.string.undo) }.performClick()
            until("undone") { shown().none { "上海" in it } }
            assertTrue(shown().toString(), shown().any { "北京" in it })
            val again = Uri.parse("content://phrases.test/again.txt")
            shadowOf(activity.contentResolver).registerInputStream(again, ByteArrayInputStream("bj,1=北京\n".toByteArray()))
            (st.page as PinyinCustomPhraseFragment).importPhrases(again)
            until("toast") { ShadowToast.getTextOfLatestToast() == s(R.string.import_phrases_done, 0) }
            // the page left: the undo took the import back whole, nothing to save, the file as it was
            st.open(SettingsRoute.About)
            idle()
            assertEquals(listOf("bj,1=北京"), CustomPhraseManager.load().map { "${it.key},${it.order}=${it.value}" })
        } finally {
            CustomPhraseManager.save(emptyList())
        }
    }
}
