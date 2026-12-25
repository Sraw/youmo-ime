/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.net.Uri
import android.os.Looper
import android.text.SpannableString
import android.view.View
import android.view.inputmethod.BaseInputConnection
import android.widget.EditText
import android.widget.TextView
import androidx.appcompat.app.AlertDialog
import androidx.appcompat.widget.Toolbar
import androidx.preference.Preference
import androidx.preference.PreferenceFragmentCompat
import androidx.preference.PreferenceGroup
import androidx.preference.TwoStatePreference
import androidx.recyclerview.widget.RecyclerView
import com.google.android.material.floatingactionbutton.FloatingActionButton
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.core.ShuangpinNames
import org.fcitx.fcitx5.android.data.pinyin.CustomPhraseManager
import org.fcitx.fcitx5.android.data.pinyin.customphrase.PinyinCustomPhrase
import org.fcitx.fcitx5.android.engine.learn.Code
import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.learn.control.ListedItem
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.fcitx.fcitx5.android.engine.shuangpinKeys
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.ui.common.DynamicListAdapter
import org.fcitx.fcitx5.android.ui.main.settings.PinyinCustomPhraseFragment
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.ui.main.settings.UserWordsFragment
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowToast
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.time.Duration
import java.util.concurrent.CountDownLatch

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class WordsPagesUatTest : SettingsPageUat() {

    private fun preferences(group: PreferenceGroup): List<Preference> =
        (0 until group.preferenceCount).flatMap { i ->
            val p = group.getPreference(i)
            listOf(p) + ((p as? PreferenceGroup)?.let(::preferences) ?: emptyList())
        }.filter { it.isVisible }

    private fun words(vararg w: UserWord) {
        api.userWords.clear()
        api.userWords.addAll(w)
    }

    @Test
    @Uat("WD-30")
    fun searchDeleteSeveralAndTakeThemBack() {
        val lan = UserWord("澜境花园", "lan jing hua yuan", UserWord.Kind.ADDED)
        val you = UserWord("幽默", "you mo", UserWord.Kind.ADDED)
        words(lan, you)
        var removed = emptyList<UserWord>()
        api.learned = { op ->
            when (op) {
                is LearningOp.RemoveWords -> { removed = op.words; api.userWords.removeAll(op.words.toSet()); LearningResult.Done(9) }
                is LearningOp.Undo -> { api.userWords.addAll(removed); LearningResult.Done() }
                else -> LearningResult.Done()
            }
        }
        open(SettingsRoute.UserWordList(UserWord.Kind.ADDED.name))
        until("listed") { "澜境花园" in shown() && "幽默" in shown() }
        val search = KeyboardHarness.all(activity.window.decorView).filterIsInstance<EditText>().first()
        search.setText("lan")
        until("lan") { "澜境花园" in shown() && "幽默" !in shown() }
        search.setText("幽")
        until("幽") { "幽默" in shown() && "澜境花园" !in shown() }
        search.setText("")
        until("all") { "澜境花园" in shown() && "幽默" in shown() }
        clickable(view("澜境花园")).performLongClick()
        idle()
        clickable(view("幽默")).performClick()
        idle()
        val confirm = deleteSelected()
        val message = KeyboardHarness.all(confirm.window!!.decorView).filterIsInstance<TextView>().map { it.text.toString() }.toList()
        assertTrue(message.toString(), activity.resources.getQuantityString(R.plurals.confirm_delete_words, 2, 2) in message)
        confirm.getButton(AlertDialog.BUTTON_POSITIVE).performClick()
        until("deleted") { "澜境花园" !in shown() && "幽默" !in shown() }
        val said = activity.resources.getQuantityString(R.plurals.learning_removed, 2, 2)
        until("said") { said in shown() }
        view(s(R.string.learning_undo)).performClick()
        until("back") { "澜境花园" in shown() && "幽默" in shown() }
        assertTrue(api.calls.toString(), "learning(Undo(token=9))" in api.calls)
    }

    private fun deleteSelected(): AlertDialog {
        val menu = shadowOf(activity).optionsMenu
        val delete = (0 until menu.size()).map { menu.getItem(it) }.first { it.title.toString() == s(R.string.delete_selected) }
        delete.javaClass.getMethod("invoke").invoke(delete)
        idle()
        return dialog()
    }

    // a removal the record could not take back says so, as the chip's undo does
    @Test
    @Uat("WD-46")
    fun anUndoOfARemovalNotTakenBackSaysWhy() {
        // each row on a settings app of its own: the page and the snackbar an earlier row left otherwise
        fun undoSays(undone: LearningResult, saidId: Int) {
            st.close()
            st = SettingsHarness(api)
            api.calls.clear()
            words(UserWord("幽默", "you mo", UserWord.Kind.ADDED))
            api.learned = { op ->
                when (op) {
                    is LearningOp.RemoveWords -> { api.userWords.removeAll(op.words.toSet()); LearningResult.Done(9) }
                    is LearningOp.Undo -> undone
                    else -> LearningResult.Done()
                }
            }
            open(SettingsRoute.UserWordList(UserWord.Kind.ADDED.name))
            until("listed") { "幽默" in shown() }
            clickable(view("幽默")).performLongClick()
            idle()
            deleteSelected().getButton(AlertDialog.BUTTON_POSITIVE).performClick()
            until("said") { activity.resources.getQuantityString(R.plurals.learning_removed, 1, 1) in shown() }
            view(s(R.string.learning_undo)).performClick()
            val said = s(saidId)
            // the rows' toasts differ: an earlier row's is not taken for this one's
            until("not undone, said: $said") { ShadowToast.getTextOfLatestToast() == said }
            assertTrue(api.calls.toString(), "learning(Undo(token=9))" in api.calls)
        }
        assertRows(
            "failed: not undone, said so" to { undoSays(LearningResult.Failed, R.string.learning_undo_failed) },
            "and offered again" to {
                until("offered") { s(R.string.learning_undo) in shown() }
                api.calls.clear()
                view(s(R.string.learning_undo)).performClick()
                until("asked again") { "learning(Undo(token=9))" in api.calls }
            },
            "let go of once no longer offered" to {
                until("offered") { s(R.string.learning_undo) in shown() }
                assertFalse(api.calls.toString(), "learning(UndoGone(token=9))" in api.calls)
                until("gone") {
                    shadowOf(Looper.getMainLooper()).idleFor(Duration.ofSeconds(4))
                    "learning(UndoGone(token=9))" in api.calls
                }
            },
            "no longer to be taken back: said so" to { undoSays(LearningResult.Unavailable, R.string.learning_undo_gone) },
        )
    }

    @Test
    @Uat("WD-21", "WD-58")
    fun theUsersWordsListsCountsAndDays() {
        val today = (System.currentTimeMillis() / 86_400_000L).toInt()
        words(
            UserWord("汪小明", "wang xiao ming", UserWord.Kind.LEARNED, count = 2f, lastUsed = today, order = 1),
            UserWord("鲸喵屿", "jing miao yu", UserWord.Kind.LEARNED, count = 2f, lastUsed = today, order = 2),
            UserWord("是", "shi", UserWord.Kind.BLOCKED),
        )
        open(SettingsRoute.UserWords)
        val prefs = preferences((page as PreferenceFragmentCompat).preferenceScreen)
        assertEquals(
            listOf(s(R.string.learning_use_habits), s(R.string.learning_auto_backup)),
            prefs.filterIsInstance<TwoStatePreference>().map { it.title.toString() },
        )
        val titles = prefs.map { it.title.toString() }
        for (kind in UserWord.Kind.entries) {
            assertTrue("${kind.name} in $titles", s(UserWordsFragment.title(kind)) in titles)
        }
        open(SettingsRoute.UserWordList(UserWord.Kind.LEARNED.name))
        until("listed") { "汪小明" in shown() }
        val detail = shown()[shown().indexOf("汪小明") + 1]
        assertTrue(detail, "2" in detail && ":" !in detail.substringAfter("wang xiao ming"))
        val menu = shadowOf(activity).optionsMenu
        val recent = (0 until menu.size()).map { menu.getItem(it) }.first { it.title.toString() == s(R.string.learning_sort_recent) }
        recent.javaClass.getMethod("invoke").invoke(recent)
        until("recent first") { shown().indexOf("鲸喵屿") in 0 until shown().indexOf("汪小明") }
        open(SettingsRoute.UserWordList(UserWord.Kind.BLOCKED.name))
        until("blocked") { "是" in shown() }
    }

    @Test
    @Uat("WD-124")
    fun theLongUnusedAloneAreListedAndPicked() {
        val today = (System.currentTimeMillis() / 86_400_000L).toInt()
        fun learned(text: String, pinyin: String, lastUsed: Int, idle: Int) =
            UserWord(text, pinyin, UserWord.Kind.LEARNED, count = 2f, lastUsed = lastUsed, idle = idle)
        val old = learned("汪小明", "wang xiao ming", today - 90, 61)
        words(old, learned("鲸喵屿", "jing miao yu", today, 0), learned("澜境花园", "lan jing hua yuan", UserWord.NEVER, UserWord.NEVER))
        var removed = emptyList<UserWord>()
        api.learned = { op ->
            if (op is LearningOp.RemoveWords) { removed = op.words; api.userWords.removeAll(op.words.toSet()) }
            LearningResult.Done()
        }
        open(SettingsRoute.UserWordList(UserWord.Kind.LEARNED.name))
        until("listed") { "澜境花园" in shown() }
        val menu = shadowOf(activity).optionsMenu
        val unused = (0 until menu.size()).map { menu.getItem(it) }.first { it.title.toString() == s(R.string.learning_filter_unused) }
        unused.javaClass.getMethod("invoke").invoke(unused)
        until("one of three") { "汪小明" in shown() && "鲸喵屿" !in shown() && "澜境花园" !in shown() }
        clickable(view("汪小明")).performLongClick()
        idle()
        deleteSelected().getButton(AlertDialog.BUTTON_POSITIVE).performClick()
        until("none left, of two") { s(R.string.learning_filter_unused_none, 2) in shown() }
        assertEquals(listOf(old), removed)
    }

    private fun listedPage(what: LearningOp.Listed, items: List<ListedItem>) {
        api.learned = { op -> if (op is LearningOp.ListItems && op.what == what) LearningResult.Listed(items) else LearningResult.Done() }
        open(SettingsRoute.LearnedItems(what.name))
        until("listed") { st.titles().containsAll(items.map { it.text }) }
    }

    private fun said(text: String) = st.pref(text).summary.toString()

    @Test
    @Uat("PY-94")
    fun aPinOnTheFourteenKeysSaysSoAndShowsItsLetters() {
        val keys = NineKeyLetters.G14.typings("shi").single()
        listedPage(LearningOp.Listed.PINS, listOf(ListedItem(Code(Kinds.keys(NineKeyLetters.G14.tag()), keys), "", "时")))
        assertEquals(s(R.string.learning_pinned_detail, "as gh ui", s(R.string.learning_kind_keys14)), said("时"))
    }

    @Test
    @Uat("SP-19")
    fun aPinOnTheEighteenKeysSaysSoWithItsSchemeAndLetters() {
        val keys18 = "${NineKeyLetters.G18.key('u')}${NineKeyLetters.G18.key('i')}"
        listedPage(
            LearningOp.Listed.PINS,
            listOf(
                ListedItem(Code(shuangpinKeys("Ziranma", NineKeyLetters.G18.tag()), keys18), "", "时"),
                ListedItem(Code(Kinds.shuangpin("Ziranma"), "ui"), "", "使"),
            ),
        )
        val ziranma = ShuangpinNames.of(activity, "Ziranma")!!
        val keyboard18 = s(R.string.learning_kind_with_scheme, s(R.string.learning_kind_shuangpin_keys18), ziranma)
        assertEquals(s(R.string.learning_pinned_detail, "u io", keyboard18), said("时"))
        val full = s(R.string.learning_kind_with_scheme, s(R.string.learning_kind_shuangpin), ziranma)
        assertEquals(s(R.string.learning_pinned_detail, "ui", full), said("使"))
    }

    @Test
    @Uat("WD-70")
    fun aDemotedWordIsCountedListedAndTakenBack() {
        var listed = listOf(ListedItem(Code(Kinds.FULL, "shi"), "", "是", "shi", demoted = true))
        api.learned = { op ->
            when (op) {
                LearningOp.Overview -> LearningResult.Overview(0, 0, 0, 0, 0, true, demoted = listed.size)
                is LearningOp.ListItems -> LearningResult.Listed(if (op.what == LearningOp.Listed.DEMOTED) listed else emptyList())
                is LearningOp.RemoveItems -> {
                    listed = listed - op.items.toSet()
                    LearningResult.Done()
                }
                else -> LearningResult.Done()
            }
        }
        open(SettingsRoute.UserWords)
        val titles = st.titles()
        assertEquals(titles.toString(), titles.indexOf(s(R.string.my_words_pinned)) + 1, titles.indexOf(s(R.string.my_words_demoted)))
        open(SettingsRoute.LearnedItems(LearningOp.Listed.DEMOTED.name))
        until("listed") { "是" in st.titles() }
        assertEquals(s(R.string.learning_demoted_detail, "shi", s(R.string.learning_kind_full)), said("是"))
        st.pref("是").performClick()
        idle()
        val undo = dialog().getButton(AlertDialog.BUTTON_POSITIVE)
        assertEquals(s(R.string.learning_undemote), undo.text.toString())
        undo.performClick()
        until("taken back") { "是" !in st.titles() }
        assertTrue(api.calls.toString(), api.calls.any { it.startsWith("learning(RemoveItems") && "是" in it })
    }

    @Test
    @Uat("PY-72")
    fun aPredictionTurnedOffListedUnderBlockedAndTakenBack() {
        var listed = listOf(ListedItem(null, "你好", "啊"))
        api.learned = { op ->
            when (op) {
                LearningOp.Overview -> LearningResult.Overview(0, 0, 0, 0, listed.size, true)
                is LearningOp.ListItems -> LearningResult.Listed(if (op.what == LearningOp.Listed.NO_PREDICT) listed else emptyList())
                is LearningOp.RemoveItems -> {
                    listed = listed - op.items.toSet()
                    LearningResult.Done()
                }
                else -> LearningResult.Done()
            }
        }
        open(SettingsRoute.UserWords)
        val titles = st.titles()
        val blocked = titles.indexOf(s(UserWordsFragment.title(UserWord.Kind.BLOCKED)))
        assertEquals(titles.toString(), blocked + 1, titles.indexOf(s(R.string.my_words_no_predict)))
        open(SettingsRoute.UserWordList(UserWord.Kind.BLOCKED.name))
        val row = s(R.string.learning_no_predict_entry, 1)
        until("the row on top") { row in shown() }
        view(row).performClick()
        until("listed") { "啊" in st.titles() }
        assertEquals(s(R.string.learning_no_predict_detail, "你好"), said("啊"))
        st.pref("啊").performClick()
        idle()
        val again = dialog().getButton(AlertDialog.BUTTON_POSITIVE)
        assertEquals(s(R.string.learning_suggest_again), again.text.toString())
        again.performClick()
        until("taken back") { "啊" !in st.titles() }
        assertTrue(api.calls.toString(), api.calls.any { it.startsWith("learning(RemoveItems") && "你好" in it })
    }

    @Test
    @Uat("EN-04", "EN-26")
    fun anEnglishWordNoLongerCorrectedIsMarkedAndCorrectedAgainOnATap() {
        api.englishWords += UserWord("teh", "", UserWord.Kind.LEARNED, count = 1f, neverCorrected = true)
        api.learned = { op ->
            if (op is LearningOp.RestoreCorrection) {
                api.englishWords.replaceAll { if (it.text in op.texts) it.copy(neverCorrected = false) else it }
            }
            LearningResult.Done()
        }
        open(SettingsRoute.UserWordList(UserWord.Kind.LEARNED.name, english = true))
        until("listed") { "teh" in shown() }
        assertEquals(s(R.string.english_word_learned), shown()[shown().indexOf("teh") + 1])
        act("teh", R.string.english_restore_correction)
        until("corrected again") { shown().getOrNull(shown().indexOf("teh") + 1).let { it != null && it != s(R.string.english_word_learned) } }
        assertTrue(api.calls.toString(), "learning(RestoreCorrection(texts=[teh]))" in api.calls)
    }

    @Test
    @Uat("WD-133")
    fun englishWordsForgottenAreTakenBack() {
        val teh = UserWord("teh", "", UserWord.Kind.LEARNED, count = 3f, neverCorrected = true)
        api.englishWords += teh
        api.learned = { op ->
            when (op) {
                is LearningOp.ForgetEnglish -> { api.englishWords.removeAll { it.text in op.texts }; LearningResult.Done(9) }
                is LearningOp.Undo -> { api.englishWords += teh; LearningResult.Done() }
                else -> LearningResult.Done()
            }
        }
        open(SettingsRoute.UserWordList(UserWord.Kind.LEARNED.name, english = true))
        until("listed") { "teh" in shown() }
        act("teh", R.string.forget_word)
        until("forgotten") { "teh" !in shown() && activity.resources.getQuantityString(R.plurals.learning_removed, 1, 1) in shown() }
        view(s(R.string.learning_undo)).performClick()
        until("back") { "teh" in shown() }
        assertTrue(api.calls.toString(), "learning(Undo(token=9))" in api.calls)
    }

    private fun wordDialog(text: String, pinyin: String) {
        val d = dialog()
        val (t, p) = KeyboardHarness.all(d.window!!.decorView).filterIsInstance<EditText>().toList()
        t.setText(text)
        p.setText(pinyin)
        d.getButton(AlertDialog.BUTTON_POSITIVE).performClick()
        idle()
    }

    private fun act(word: String, action: Int) {
        clickable(view(word)).performClick()
        idle()
        val l = dialog().listView
        val items = (0 until l.adapter.count).map { l.adapter.getItem(it).toString() }
        val at = items.indexOf(s(action))
        assertTrue(items.toString(), at >= 0)
        l.performItemClick(null, at, at.toLong())
        idle()
    }

    private fun addedCount(): String {
        open(SettingsRoute.UserWords)
        val title = UserWordsFragment.title(UserWord.Kind.ADDED)
        until("counted") { !st.pref(title).summary.isNullOrEmpty() }
        return st.pref(title).summary.toString()
    }

    @Test
    @Uat("WD-03", "WD-127")
    fun aWordAddedByHandListedCountedEditedDeleted() {
        api.learned = { op ->
            when {
                op is LearningOp.RemoveWords -> api.userWords.removeAll(op.words.toSet())
                op is LearningOp.EditWord && op.pinyin.contains(' ') -> {
                    api.userWords.remove(op.word)
                    api.userWords += UserWord(op.text, op.pinyin, UserWord.Kind.ADDED)
                }
            }
            if (op is LearningOp.EditWord && !op.pinyin.contains(' ')) LearningResult.Unavailable else LearningResult.Done()
        }
        assertEquals(activity.resources.getQuantityString(R.plurals.word_count, 0, 0), addedCount())
        open(SettingsRoute.UserWordList(UserWord.Kind.ADDED.name))
        KeyboardHarness.all(activity.window.decorView).filterIsInstance<FloatingActionButton>().single().performClick()
        idle()
        wordDialog("澜境花园", "lan jing hua yuan")
        until("listed") { "澜境花园" in shown() }
        assertTrue(api.calls.toString(), "addUserWord(澜境花园, lan jing hua yuan)" in api.calls)
        assertEquals(activity.resources.getQuantityString(R.plurals.word_count, 1, 1), addedCount())
        open(SettingsRoute.UserWordList(UserWord.Kind.ADDED.name))
        until("listed") { "澜境花园" in shown() }
        act("澜境花园", R.string.edit)
        val fields = KeyboardHarness.all(dialog().window!!.decorView).filterIsInstance<EditText>().map { it.text.toString() }.toList()
        assertEquals(listOf("澜境花园", "lan jing hua yuan"), fields)
        wordDialog("澜境公园", "lan jing gong yuan")
        until("edited") { "澜境公园" in shown() && "澜境花园" !in shown() }
        assertTrue(api.calls.toString(), api.calls.any { it.startsWith("learning(EditWord(") && "text=澜境公园, pinyin=lan jing gong yuan" in it })
        act("澜境公园", R.string.edit)
        wordDialog("澜境公园", "lan")
        val pinyin = KeyboardHarness.all(dialog().window!!.decorView).filterIsInstance<EditText>().toList()[1]
        assertEquals(s(R.string.word_pinyin_invalid), pinyin.error?.toString())
        dialog().getButton(AlertDialog.BUTTON_NEGATIVE).performClick()
        idle()
        assertEquals(listOf("lan jing gong yuan"), api.userWords.map { it.pinyin })
        act("澜境公园", R.string.delete)
        until("deleted") { "澜境公园" !in shown() }
        assertTrue(api.userWords.toString(), api.userWords.isEmpty())
    }

    private fun phraseDialog(key: String?, order: String?, phrase: String?, button: Int = AlertDialog.BUTTON_POSITIVE) {
        val d = dialog()
        val fields = KeyboardHarness.all(d.window!!.decorView).filterIsInstance<EditText>().toList()
        listOf(key, order, phrase).zip(fields).forEach { (v, f) -> if (v != null) f.setText(v) }
        d.getButton(button).performClick()
        idle()
    }

    // the page left: it saves then, and the engine reads it again
    private fun phrasesSaved(): List<String> {
        open(SettingsRoute.About)
        until("saved") { "reloadEngine()" in api.calls }
        api.calls.clear()
        return CustomPhraseManager.load().map { "${it.key},${it.order}=${it.value}" }
    }

    private fun tapPhrase(text: String) {
        open(SettingsRoute.PinyinCustomPhrase)
        until("listed") { shown().any { text in it } }
        clickable(KeyboardHarness.all(activity.window.decorView).first { it.isShown && it is TextView && text in it.text }).performClick()
        idle()
    }

    @Test
    @Uat("WD-18", "WD-35")
    fun aCustomPhraseAddedEditedOnItsRowAndDeleted() {
        CustomPhraseManager.save(emptyList())
        // the file read off the main thread slowed, as a busy JVM makes it: the add button works only once the read lands
        val load = PinyinCustomPhraseFragment.load
        PinyinCustomPhraseFragment.load = { Thread.sleep(SLOW_READ_MS); load() }
        try {
            open(SettingsRoute.PinyinCustomPhrase)
            val add = KeyboardHarness.all(activity.window.decorView).filterIsInstance<FloatingActionButton>().single()
            // hidden and not yet armed till the read lands, as a user sees it
            until("the add button") { add.isShown }
            add.performClick()
            idle()
            // the key field's filter makes capitals lowercase as typed; a capital being composed keeps its composing span on the
            // letter made lowercase, else one that composes and then appends would type the letters twice
            val key = KeyboardHarness.all(dialog().window!!.decorView).filterIsInstance<EditText>().first()
            key.setText("DZ")
            val typed = SpannableString("Xx").also { BaseInputConnection.setComposingSpans(it) }
            key.text.replace(2, 2, typed, 0, 1)
            assertEquals("dzx", key.text.toString())
            assertEquals(2 to 3, BaseInputConnection.getComposingSpanStart(key.text) to BaseInputConnection.getComposingSpanEnd(key.text))
            key.text.delete(2, 3)
            phraseDialog(null, "1", "北京市海淀区")
            assertEquals(listOf("dz,1=北京市海淀区"), phrasesSaved())
            tapPhrase("北京市海淀区")
            val filled = KeyboardHarness.all(dialog().window!!.decorView).filterIsInstance<EditText>().map { it.text.toString() }.toList()
            assertEquals(listOf("dz", "1", "北京市海淀区"), filled)
            phraseDialog(null, null, "上海市")
            assertEquals(listOf("dz,1=上海市"), phrasesSaved())
            tapPhrase("上海市")
            assertEquals(s(R.string.delete), dialog().getButton(AlertDialog.BUTTON_NEUTRAL).text.toString())
            phraseDialog(null, null, null, AlertDialog.BUTTON_NEUTRAL)
            assertEquals(emptyList<String>(), phrasesSaved())
        } finally {
            PinyinCustomPhraseFragment.load = load
            CustomPhraseManager.save(emptyList())
        }
    }

    // the page could be edited while its file was still being read, what was added then never saved; import and export
    // wait for the read (an export before it wrote an empty file)
    @Test
    @Uat("WD-37")
    fun nothingIsAddedToTheCustomPhrasesBeforeTheirFileIsRead() {
        CustomPhraseManager.save(listOf(PinyinCustomPhrase("bj", 1, "北京")))
        val read = CountDownLatch(1)
        val load = PinyinCustomPhraseFragment.load
        PinyinCustomPhraseFragment.load = { read.await(); load() }
        try {
            open(SettingsRoute.PinyinCustomPhrase)
            idle()
            val fab = KeyboardHarness.all(activity.window.decorView).filterIsInstance<FloatingActionButton>().single()
            assertNotEquals(View.VISIBLE, fab.visibility)
            val menu = KeyboardHarness.all(activity.window.decorView).filterIsInstance<Toolbar>().first().menu
            fun usable() = listOf(R.string.import_file, R.string.export_file).map { id ->
                (0 until menu.size()).map(menu::getItem).single { it.title.toString() == s(id) }.isEnabled
            }
            assertEquals(listOf(false, false), usable())
            val file = Uri.parse("content://phrases.test/import.txt")
            shadowOf(activity.contentResolver).registerInputStream(file, ByteArrayInputStream("bj,1=北京\nsh,1=上海\n".toByteArray()))
            (page as PinyinCustomPhraseFragment).importPhrases(file)
            val exportTo = Uri.parse("content://phrases.test/export.txt")
            val exported = ByteArrayOutputStream()
            shadowOf(activity.contentResolver).registerOutputStream(exportTo, exported)
            (page as PinyinCustomPhraseFragment).exportPhrases(exportTo)
            idle()
            read.countDown()
            until("listed") { shown().any { "上海" in it } }
            until("said") { s(R.string.import_phrases_done, 1) in shown() }
            until("addable") { fab.visibility == View.VISIBLE }
            until("importable") { usable() == listOf(true, true) }
            until("exported") { "bj,1=北京" in exported.toString(Charsets.UTF_8) }
            assertEquals(listOf("bj,1=北京", "sh,1=上海"), phrasesSaved())
        } finally {
            read.countDown()
            PinyinCustomPhraseFragment.load = load
            CustomPhraseManager.save(emptyList())
        }
    }

    // a file of hundreds of thousands of phrases was read and written whole at each change: an import fills to the
    // limit and says how many were left out
    @Test
    @Uat("WD-37a")
    fun anImportFillsTheCustomPhrasesToTheirLimitAndSaysTheRest() {
        val max = PinyinCustomPhraseFragment.MAX_PHRASES
        // one with a digit is not a phrase's line, and the page would read none
        CustomPhraseManager.save((1 until max).map { PinyinCustomPhrase("k", 1, "词$it") })
        try {
            open(SettingsRoute.PinyinCustomPhrase)
            idle()
            val file = Uri.parse("content://phrases.test/many.txt")
            shadowOf(activity.contentResolver).registerInputStream(file, ByteArrayInputStream("aa,1=甲\nbb,1=乙\ncc,1=丙\n".toByteArray()))
            (page as PinyinCustomPhraseFragment).importPhrases(file)
            val said = s(R.string.import_over_limit, s(R.string.import_phrases_done, 1), 2, max)
            until("said") { said in shown() }
            // the limit is the import's alone: one more added through + past it is kept
            KeyboardHarness.all(activity.window.decorView).filterIsInstance<FloatingActionButton>().single().performClick()
            idle()
            phraseDialog("zz", "1", "乙乙")
            val saved = phrasesSaved()
            assertEquals(max + 1, saved.size)
            assertTrue("zz,1=乙乙" in saved)
        } finally {
            CustomPhraseManager.save(emptyList())
        }
    }

    // one turned off and then edited stays off, and no row is dragged: 候选位置 orders them
    @Test
    @Uat("WD-136")
    fun aCustomPhraseTurnedOffStaysOffWhenEdited() {
        val off = PinyinCustomPhrase("dz", 1, "北京市").copyEnabled(false)
        CustomPhraseManager.save(listOf(off))
        try {
            tapPhrase("北京市")
            phraseDialog(null, null, "上海市")
            assertFalse(KeyboardHarness.all(activity.window.decorView).filterIsInstance<RecyclerView>().map { it.adapter }.filterIsInstance<DynamicListAdapter<*>>().single().enableOrder)
            open(SettingsRoute.About)
            until("saved") { "reloadEngine()" in api.calls }
            assertEquals(listOf(PinyinCustomPhrase("dz", 1, "上海市").copyEnabled(false)), CustomPhraseManager.load().toList())
        } finally {
            CustomPhraseManager.save(emptyList())
        }
    }
}

private const val SLOW_READ_MS = 300L
