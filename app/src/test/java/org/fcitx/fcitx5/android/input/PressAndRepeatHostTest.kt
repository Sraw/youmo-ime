/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.text.InputType
import android.view.KeyEvent
import android.view.inputmethod.EditorInfo
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.data.clipboard.db.ClipboardEntry
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** 按键 z, 重复上屏 and the cursor's commands on a key's swipe, through a real host. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN-w393dp-h851dp-port-440dpi")
class PressAndRepeatHostTest {

    @get:Rule
    val prefs = PrefsRule()

    @get:Rule(order = 1)
    val host = HostKeyboardRule("press-repeat")

    private val h get() = host.h
    private val text get() = h.field.text.toString()

    private fun slots(vararg slots: Pair<String, SwipeSlot>) {
        val all = slots.fold(SwipeSlots.Default) { s, (key, slot) -> s.with("full/$key", up = false, slot) }
        prefs.set(AppPrefs.getInstance().internal.keySwipes, all.serialize())
    }

    private fun repeats() = slots("w" to SwipeSlot.Command(KeyCommand.RepeatCommit))

    private fun down(key: String) {
        val k = h.key(key)
        h.swipe(k, 0f, k.height * 1.3f)
        host.synced()
    }

    private fun up(key: String) {
        val k = h.key(key)
        h.swipe(k, 0f, -k.height * 1.3f)
        host.synced()
    }

    private fun type(keys: String) {
        keys.forEach { h.tap(h.key(it.toString())) }
        host.synced()
    }

    private fun commit(keys: String, word: String) {
        type(keys)
        h.pick(word)
        host.until("$word typed") { text.endsWith(word) }
        host.synced()
    }

    private fun into(what: String, wanted: String) = host.until(what) { text == wanted }

    @Test
    @Uat("KB-489")
    fun aDigitSwipedOrPickedGoesInAfterTheFirstCandidate() {
        host.up()
        h.start()
        type("nihao")
        up("e")
        into("e's corner is no pick of the second candidate", "你好3")
        type("nihao")
        // 3, the first, is under the finger as the popup opens
        h.longPress(h.key("e"))
        into("nor is a long press's", "你好3你好3")
    }

    @Test
    @Uat("KB-491")
    fun aSwipeAsAnothersTapGoesOnWithWhatIsTyped() {
        slots("x" to SwipeSlot.Press('n'), "w" to SwipeSlot.Press('\''))
        host.up()
        h.start()
        down("x")
        type("ihao")
        assertEquals("nihao", host.preedit)
        h.pick("你好")
        into("the code of a tapped n", "你好")
        type("ni")
        down("w")
        assertEquals("ni'", host.preedit)
    }

    @Test
    @Uat("KB-491")
    fun aSwipeAsZLooksUpByPinyinInWubi() {
        slots("x" to SwipeSlot.Press('z'))
        host.up()
        h.start()
        h.service.postFcitxJob {
            setEnabledIme(arrayOf(InputMethodCatalog.PINYIN, InputMethodCatalog.WUBI))
            activateIme(InputMethodCatalog.WUBI)
        }
        host.until("wubi") { host.fcitx.inputMethodEntryCached.uniqueName == InputMethodCatalog.WUBI }
        h.relayout()
        type("z")
        val tapped = host.preedit to host.fcitx.inputPanelCached.auxUp.toString()
        h.tap(h.keyNamed("backspace"))
        host.synced()
        down("x")
        assertEquals("as z tapped", tapped, host.preedit to host.fcitx.inputPanelCached.auxUp.toString())
    }

    @Test
    @Uat("KB-492")
    fun theLastWordIsTypedAgainAndNothingWhileTyping() {
        repeats()
        host.up()
        h.start()
        down("w")
        assertEquals(listOf(h.service.getString(R.string.nothing_to_repeat)), h.noticeTexts())
        commit("nihao", "你好")
        h.tap(h.keyNamed("space"))
        host.synced()
        down("w")
        into("the word, not the space", "你好 你好")
        type("ni")
        prefs.set(AppPrefs.getInstance().keyboard.swipeGuardTyping, false)
        down("w")
        assertEquals("nothing, the guard off too", "你好 你好" to "ni", text to host.preedit)
    }

    @Test
    fun aPairIsAPairAgain() {
        slots("w" to SwipeSlot.Command(KeyCommand.RepeatCommit), "e" to SwipeSlot.Text("（"))
        host.up()
        h.start()
        down("e")
        into("a pair", "（）")
        down("w")
        into("one in the other, the cursor inside", "（（））")
        assertEquals(2, h.field.selectionStart)
    }

    @Test
    @Uat("KB-492")
    fun whatIsHiddenIsNotRepeatedAndPuttingAwayForgets() {
        val password = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
        fun after(first: () -> Unit) = {
            repeats()
            host.up()
            h.start()
            commit("nihao", "你好")
            first()
            h.start(fieldId = 9)
            host.synced()
            down("w")
            host.synced()
            if (h.noticeTexts().isEmpty()) text else "said"
        }
        assertRows(
            "another field" to { assertEquals("你好", after {}()) },
            "a password" to {
                assertEquals("你好", after {
                    h.start(inputType = password, fieldId = 2)
                    down("w")
                    assertEquals("nothing in a password", "", text)
                    type("a")
                    host.synced()
                }())
            },
            "incognito" to {
                assertEquals("你好", after {
                    h.start(imeOptions = EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING, fieldId = 3)
                    commit("ni", "你")
                }())
            },
            "a terminal" to {
                assertEquals("你好", after {
                    h.start(terminal = true, fieldId = 4)
                    down("w")
                    into("usable there", "你好")
                    up("e")
                }())
            },
            "put away" to { assertEquals("said", after { h.service.onWindowHidden(); h.service.onWindowShown() }()) },
        )
    }

    @Test
    @Uat("KB-492")
    fun aPasteIsRepeatedButNotAClipShownAsDots() {
        repeats()
        host.up()
        h.start()
        assertEquals(true, h.service.pasteText("剪贴"))
        into("pasted", "剪贴")
        h.service.pasteText("秘密", hidden = true)
        into("pasted", "剪贴秘密")
        down("w")
        into("the one shown", "剪贴秘密剪贴")
        val clip = ClipboardEntry.clipOf("口令", sensitive = true)
        assertEquals(true, clip.description.extras.getBoolean(ClipDescription.EXTRA_IS_SENSITIVE))
        h.service.getSystemService(ClipboardManager::class.java).setPrimaryClip(clip)
        h.service.paste()
        host.synced()
        down("w")
        host.until("not the password") { text.endsWith("剪贴") }
    }

    // read to be repeated alone: in a password's field, or a private one, the system says the clipboard was read
    @Test
    @Uat("KB-492")
    fun aPasteReadsTheClipboardOnlyWhereItIsKept() {
        repeats()
        host.up()
        fun reads(start: () -> Unit): Int {
            start()
            val before = PasteCount.reads
            h.service.getSystemService(ClipboardManager::class.java).setPrimaryClip(PasteCount())
            h.service.paste()
            host.synced()
            return PasteCount.reads - before
        }
        val password = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
        val plain = reads { h.start(fieldId = 2) }
        assertRows(
            "a password" to { assertEquals(plain - 1, reads { h.start(inputType = password, fieldId = 3) }) },
            "incognito" to { assertEquals(plain - 1, reads { h.start(imeOptions = EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING, fieldId = 4) }) },
        )
    }

    @Test
    @Uat("KB-492")
    fun aTalkIsRepeatedWhole() {
        repeats()
        host.up()
        h.start()
        h.service.voiceTalkBegan()
        h.service.commitVoice("今天")
        h.service.commitVoice("天气好")
        h.service.voiceTalkEnded()
        host.synced()
        down("w")
        into("both stretches", "今天天气好今天天气好")
    }

    // a terminal runs each line it is sent: a phrase's, a clip's or a talk's alike
    @Test
    @Uat("KB-492")
    fun linesAreNotRepeatedIntoATerminal() {
        repeats()
        host.up()
        val origins: List<Pair<String, () -> Unit>> = listOf(
            "a clip" to { h.service.pasteText(LINES) },
            "a phrase" to { h.service.commitOverEngine(LINES) },
            "a talk" to {
                h.service.voiceTalkBegan()
                h.service.commitVoice(LINES)
                h.service.voiceTalkEnded()
            },
        )
        for ((what, put) in origins) {
            h.start(inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE)
            put()
            into(what, LINES)
            h.start(terminal = true)
            down("w")
            h.waitFor("$what refused") { h.service.getString(R.string.paste_lines_in_terminal) in h.noticeTexts() }
            assertEquals(what, "", text)
        }
    }

    // past the field's end the key would move the focus to the app's next view
    @Test
    @Uat("KB-493")
    fun atTheFieldsEdgeTheCursorsKeyIsNotSent() {
        host.up()
        h.start(prefill = { it.setText("ab") })
        host.synced()
        h.field.setSelection(0)
        h.idle()
        fun moved(right: Boolean, keys: Int, at: Int) {
            h.service.moveCharacter(right)
            h.idle()
            assertEquals("right $right", keys to at, h.sentKeys.count { it.action == KeyEvent.ACTION_DOWN } to h.field.selectionEnd)
        }
        moved(right = false, keys = 0, at = 0)
        moved(right = true, keys = 1, at = 1)
        moved(right = true, keys = 2, at = 2)
        moved(right = true, keys = 2, at = 2)
        // an arrow drops a selection
        h.field.setSelection(0, 2)
        h.idle()
        moved(right = false, keys = 3, at = 0)
        h.field.setText("")
        h.idle()
        moved(right = false, keys = 3, at = 0)
        moved(right = true, keys = 3, at = 0)
        // an editor that never tells its text gets the key: it may hold some
        h.textNeverTold = true
        moved(right = false, keys = 4, at = 0)
        moved(right = true, keys = 5, at = 0)
    }

    @Test
    @Uat("KB-493")
    fun theCursorMovesOneStepAndTheFirstCandidateGoesInBeforeItUnguarded() {
        slots(
            "w" to SwipeSlot.Command(KeyCommand.CursorLeft), "e" to SwipeSlot.Command(KeyCommand.CursorRight),
            "r" to SwipeSlot.Command(KeyCommand.CursorUp), "t" to SwipeSlot.Command(KeyCommand.CursorDown),
        )
        host.up()
        h.start(inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE, prefill = {
            it.setText("ab\ncd")
            it.setSelection(5)
        })
        host.synced()
        fun at(n: Int, what: String) = host.until(what) { h.field.selectionStart == n && h.field.selectionEnd == n }
        down("w")
        at(4, "one left")
        down("r")
        at(1, "one line up")
        down("e")
        at(2, "one right")
        down("t")
        at(5, "one line down")
        type("ni")
        down("w")
        assertEquals("held back while typing", "ni", host.preedit)
        prefs.set(AppPrefs.getInstance().keyboard.swipeGuardTyping, false)
        down("w")
        host.until("committed, then one left") { text == "ab\ncd你" && h.field.selectionStart == 5 }
    }

    private companion object {
        const val LINES = "cd /\nls\n"
    }
}

/** A clip that counts its text's reads. */
private class PasteCount : ClipData("t", arrayOf("text/plain"), Item("公园")) {
    override fun getItemAt(index: Int): Item = super.getItemAt(index).also { reads++ }

    companion object {
        var reads = 0
    }
}
