/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.broadcast

import android.text.InputType
import android.view.inputmethod.EditorInfo
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.input.broadcast.ReturnKeyDrawableComponent.Companion.appearanceFromEditorInfo
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** Icon, label and announcement all come from `EditorKeyPolicy.onReturn`, the decision the press uses. */
class ReturnKeyDescriptionTest {

    private fun appearance(block: EditorInfo.() -> Unit) =
        appearanceFromEditorInfo(EditorInfo().apply {
            inputType = InputType.TYPE_CLASS_TEXT
            block()
        })

    @Test
    fun eachEditorActionIsShownAndAnnouncedAsItself() {
        mapOf(
            EditorInfo.IME_ACTION_GO to (R.drawable.ic_baseline_arrow_forward_24 to R.string.a11y_key_action_go),
            EditorInfo.IME_ACTION_SEARCH to (R.drawable.ic_baseline_search_24 to R.string.a11y_key_action_search),
            EditorInfo.IME_ACTION_SEND to (R.drawable.ic_baseline_send_24 to R.string.a11y_key_action_send),
            EditorInfo.IME_ACTION_NEXT to (R.drawable.ic_baseline_keyboard_tab_24 to R.string.a11y_key_action_next),
            EditorInfo.IME_ACTION_DONE to (R.drawable.ic_baseline_done_24 to R.string.a11y_key_action_done),
            EditorInfo.IME_ACTION_PREVIOUS to (R.drawable.ic_baseline_keyboard_tab_reverse_24 to R.string.a11y_key_action_previous),
        ).forEach { (action, expected) ->
            val a = appearance { imeOptions = action }
            assertEquals("icon for action $action", expected.first, a.icon)
            assertEquals("label for action $action", expected.second, a.labelRes)
            assertNull(a.customLabel)
        }
    }

    /** 回车键直接发送 shows Send where the chat declares it; a hardware Return may still type a line, so it keeps Return. */
    @Test
    fun enterSendsShowsSendOnlyInAChat() {
        val sms = EditorInfo().apply {
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE or InputType.TYPE_TEXT_VARIATION_SHORT_MESSAGE
            imeOptions = EditorInfo.IME_ACTION_SEND or EditorInfo.IME_FLAG_NO_ENTER_ACTION
        }
        val short = EditorInfo().apply {
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE or InputType.TYPE_TEXT_VARIATION_SHORT_MESSAGE
        }
        // as QQ 9.3.75 declares its chat box (its own 回车发送 off) and a Qzone post
        val qq = EditorInfo().apply {
            inputType = 0xa0001
            imeOptions = 0x44000006
            packageName = "com.tencent.mobileqq"
        }
        val qzone = EditorInfo().apply {
            inputType = 0x20001
            imeOptions = 0x48000006
            packageName = "com.tencent.mobileqq"
        }
        val notes = EditorInfo().apply { inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE }
        assertEquals(R.string.a11y_key_action_send, appearanceFromEditorInfo(qq, enterSends = true).labelRes)
        assertEquals(ReturnKeyAppearance.Enter, appearanceFromEditorInfo(qq, enterSends = false))
        assertEquals(ReturnKeyAppearance.Enter, appearanceFromEditorInfo(qzone, enterSends = true))
        assertEquals(R.string.a11y_key_action_send, appearanceFromEditorInfo(sms, enterSends = true).labelRes)
        assertEquals(ReturnKeyAppearance.Enter, appearanceFromEditorInfo(short, enterSends = true))
        val labelled = EditorInfo().apply {
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE
            imeOptions = EditorInfo.IME_FLAG_NO_ENTER_ACTION
            actionLabel = "Post"
            actionId = EditorInfo.IME_ACTION_SEND
        }
        assertEquals("Post", appearanceFromEditorInfo(labelled, enterSends = true).customLabel)
        assertEquals(R.drawable.ic_baseline_send_24, appearanceFromEditorInfo(labelled, enterSends = true).icon)
        assertEquals(ReturnKeyAppearance.Enter, appearanceFromEditorInfo(sms, enterSends = false))
        assertEquals(ReturnKeyAppearance.Enter, appearanceFromEditorInfo(short, enterSends = false))
        assertEquals(ReturnKeyAppearance.Enter, appearanceFromEditorInfo(notes, enterSends = true))
    }

    /** As WeChat 8.0.80 and Telegram 13.4.6 declare their boxes; which types of content is not known, only how many. */
    @Test
    fun enterSendsShowsSendInWeChatsAndTelegramsBoxesThatTakeContent() {
        fun shown(app: String, type: Int, options: Int, content: Int, enterSends: Boolean = true) = appearanceFromEditorInfo(
            EditorInfo().apply {
                packageName = app
                inputType = type
                imeOptions = options
                contentMimeTypes = Array(content) { "image/$it" }
            },
            enterSends,
        ).labelRes
        val wechat = "com.tencent.mm"
        val telegram = "org.telegram.messenger"
        val send = R.string.a11y_key_action_send
        val enter = ReturnKeyAppearance.Enter.labelRes
        assertEquals("WeChat's chat", send, shown(wechat, 0x224001, 0x40000006, 3))
        assertEquals("a Moments post or comment", enter, shown(wechat, 0x224001, 0x40000006, 0))
        assertEquals("a favourites note", enter, shown(wechat, 0x2c001, 0x2000001, 0))
        assertEquals("Telegram's chat", send, shown(telegram, 0x224001, 0x50000006, 5))
        assertEquals("a caption while picking a picture", enter, shown(telegram, 0x224001, 0x50000006, 0))
        assertEquals("a box after the picture was opened", send, shown(telegram, 0x224001, 0x54000006, 5))
        assertEquals("a bio", enter, shown(telegram, 0x2ac001, 0x44000006, 0))
        assertEquals("a new channel's description", enter, shown(telegram, 0x22c001, 0x44000006, 0))
        assertEquals("an app not known", enter, shown("com.example.notes", 0x224001, 0x40000006, 3))
        assertEquals("WeChat, the setting off", enter, shown(wechat, 0x224001, 0x40000006, 3, enterSends = false))
        assertEquals("Telegram, the setting off", enter, shown(telegram, 0x224001, 0x50000006, 5, enterSends = false))
    }

    @Test
    fun noActionIsEnter() {
        assertEquals(ReturnKeyAppearance.Enter, appearance { imeOptions = EditorInfo.IME_ACTION_UNSPECIFIED })
        assertEquals(ReturnKeyAppearance.Enter, appearance { imeOptions = EditorInfo.IME_ACTION_NONE })
    }

    @Test
    fun noEnterActionIsEnterEvenWithAnAction() {
        assertEquals(
            ReturnKeyAppearance.Enter,
            appearance { imeOptions = EditorInfo.IME_ACTION_SEARCH or EditorInfo.IME_FLAG_NO_ENTER_ACTION },
        )
    }

    /** TYPE_NULL gets a raw Enter whatever action it declares: "Done" would announce what a press does not do. */
    @Test
    fun aRawKeyEditorIsEnterEvenWithAnAction() {
        assertEquals(
            ReturnKeyAppearance.Enter,
            appearance {
                inputType = InputType.TYPE_NULL
                imeOptions = EditorInfo.IME_ACTION_DONE
            },
        )
    }

    @Test
    fun aCustomActionIsAnnouncedByTheEditorsOwnLabel() {
        val a = appearance {
            imeOptions = EditorInfo.IME_ACTION_SEND
            actionLabel = "Post"
            actionId = 0x42
        }
        assertEquals("Post", a.customLabel)
        assertEquals("the icon stays the closest generic one", R.drawable.ic_baseline_send_24, a.icon)
    }

    @Test
    fun aCustomActionWithNoGenericOneShowsTheReturnIcon() {
        val a = appearance { actionLabel = "Post"; actionId = 0x42 }
        assertEquals("Post", a.customLabel)
        assertEquals(ReturnKeyAppearance.Enter.icon, a.icon)
    }
}
