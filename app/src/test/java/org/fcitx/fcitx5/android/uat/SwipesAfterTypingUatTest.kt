/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.content.ClipData
import android.content.ClipboardManager
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.FcitxKeyMapping
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.keyboard.KeyMarkPosition
import org.fcitx.fcitx5.android.input.sent
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * Every kind of swipe on a key, on settings as 0.7.2 left them (custom slots, flipped, copied layouts), also on keys no
 * finger touched before a letter was tapped while typing: the typing guard then looks over the keys shown, and the
 * scene makes each key's handle, its swipes attached, inside that tap's call to the swipe door.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class SwipesAfterTypingUatTest {

    @get:Rule
    val prefs = PrefsRule()

    private var made: KeyboardHarness? = null

    @After
    fun close() {
        made?.close()
    }

    private fun KeyboardHarness.typed(pinyin: String) {
        api.inputPanelCached = HostEvent.InputPanel(
            if (pinyin.isEmpty()) FormattedText.Empty else FormattedText(arrayOf(pinyin), intArrayOf(0), pinyin.length),
            FormattedText.Empty, FormattedText.Empty,
        )
        emit(api.inputPanelCached)
    }

    // a finger's tap, its place told: the guard is asked at its down
    private fun KeyboardHarness.tapAt(label: String) {
        val k = key(label)
        touch(k, at(k), at(k, 0f, 0f, 16))
        idle()
    }

    private fun KeyboardHarness.swipe(label: String, dx: Float, dy: Float) {
        val k = key(label)
        swipe(k, k.width * dx, k.height * dy)
        idle()
    }

    private fun KeyboardHarness.selection() = field.selectionStart to field.selectionEnd

    private fun KeyboardHarness.clip(): ClipboardManager = service.getSystemService(ClipboardManager::class.java)

    private var sentBefore = 0

    private class Row(val name: String, val run: KeyboardHarness.() -> Unit, val shows: KeyboardHarness.() -> String, val expected: String)

    private val rows = listOf(
        Row("j 下滑 自定文字", { swipe("j", 0f, 1.3f) }, { field.text.toString() }, "hello现在几点了"),
        Row("k 下滑 自定文字", { swipe("k", 0f, 1.3f) }, { field.text.toString() }, "hello用中文回复"),
        Row("a 下滑 全选", { swipe("a", 0f, 1.3f) }, { "${selection()}" }, "(0, 5)"),
        Row("x 下滑 剪切", { swipe("a", 0f, 1.3f); swipe("x", 0f, 1.3f) }, { "${field.text}|${clip().primaryClip?.getItemAt(0)?.text}" }, "|hello"),
        Row("c 下滑 复制", { swipe("a", 0f, 1.3f); swipe("c", 0f, 1.3f) }, { "${clip().primaryClip?.getItemAt(0)?.text}" }, "hello"),
        Row("v 下滑 粘贴", { clip().setPrimaryClip(ClipData.newPlainText(null, "好")); swipe("v", 0f, 1.3f) }, { field.text.toString() }, "hello好"),
        Row("n 下滑 光标到开头", { swipe("n", 0f, 1.3f) }, { "${selection()}" }, "(0, 0)"),
        Row("m 下滑 光标到结尾", { field.setSelection(0); idle(); swipe("m", 0f, 1.3f) }, { "${selection()}" }, "(5, 5)"),
        // the long press's first goes to the engine as a key, as the tap's
        Row("q 上滑 长按首选", { sentBefore = sent().size; swipe("q", 0f, -1.3f) }, { "${sent().size - sentBefore}" }, "1"),
        Row("g 左滑 自定文字", { swipe("g", -1.3f, 0f) }, { field.text.toString() }, "hello左"),
        Row("t 右滑 自定文字", { swipe("t", 1.3f, 0f) }, { field.text.toString() }, "hello右"),
        Row("空格 左滑 移光标", { api.calls.clear(); keyNamed("space").let { swipe(it, -it.width * 0.6f, 0f) } }, { "${sent().any { "sym=${FcitxKeyMapping.FcitxKey_Left}," in it }}" }, "true"),
        Row("⌫ 左滑 删除", { keyNamed("backspace").let { swipe(it, -it.height * 1.5f, 0f) } }, { "${field.text.length < 5}" }, "true"),
    )

    private fun table(typedFirst: Boolean): List<String> = rows.map { row ->
        made?.close()
        val h = KeyboardHarness(TestThemes.PixelLight).also { made = it }.start()
        h.clip().setPrimaryClip(ClipData.newPlainText(null, ""))
        h.field.setText("hello")
        h.field.setSelection(5)
        h.idle()
        if (typedFirst) {
            // h not typing yet, m while typing: the guard looks over the keys shown at m's down
            h.tapAt("h")
            h.typed("h")
            h.tapAt("m")
            h.typed("hm")
            h.typed("")
            h.field.setText("hello")
            h.field.setSelection(5)
            // no pause: the swipe straight after the pick
            h.idle()
        }
        h.(row.run)()
        "${row.name}: ${h.(row.shows)()}"
    }

    @Test
    @Uat("KB-378")
    fun everySwipeRunsOnKeysFirstAskedForWhileTyping() {
        prefs.set(
            AppPrefs.getInstance().internal.keySwipes,
            "@1\tfirst-up\n#copied\tluan17\n#copied\tstroke\n#copied\tstroke0\nfull/n.down\tfield_start\nfull/m.down\tfield_end\n" +
                "full/l.down\tswipe_select\nfull/j.down\ttext:现在几点了\nfull/k.down\ttext:用中文回复\nfn/period.up\tfirst\n" +
                "full/g.left\ttext:左\nfull/t.right\ttext:右",
        )
        with(AppPrefs.getInstance().keyboard) {
            prefs.set(swipeDownPosition, KeyMarkPosition.BottomRight)
            prefs.set(swipeLeft, true)
            prefs.set(swipeRight, true)
            prefs.set(swipeGuardTyping, true)
        }
        val expected = rows.map { "${it.name}: ${it.expected}" }
        assertEquals("no typing first", expected, table(typedFirst = false))
        assertEquals("letters tapped while typing first", expected, table(typedFirst = true))
    }
}
