/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import android.text.InputType
import android.view.inputmethod.EditorInfo
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.engine.rs.RustBarRules
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class CapabilityFlagsTest {

    @Test
    fun aFieldIsPasswordOrSensitiveWithEitherFlag() {
        // a password field has no Sensitive, an incognito tab no Password
        val password = CapabilityFlags(CapabilityFlag.Password)
        val incognito = CapabilityFlags(CapabilityFlag.Sensitive)
        assertTrue(password.hasAny(CapabilityFlag.PasswordOrSensitive))
        assertTrue(incognito.hasAny(CapabilityFlag.PasswordOrSensitive))
        assertFalse(password.has(CapabilityFlag.PasswordOrSensitive))
        assertFalse(CapabilityFlags(CapabilityFlag.Preedit).hasAny(CapabilityFlag.PasswordOrSensitive))
    }

    @Test
    fun aFieldOfThisAppLearnsNothing() {
        // the emoji picker's recents read these flags, not fromEditorInfo
        val info = EditorInfo().apply { inputType = InputType.TYPE_CLASS_TEXT; packageName = "own" }
        assertTrue(CapabilityFlags.forField(info, "own").has(CapabilityFlag.Sensitive))
        assertFalse(CapabilityFlags.forField(info, "other").has(CapabilityFlag.Sensitive))
        assertFalse(CapabilityFlags.fromEditorInfo(info).has(CapabilityFlag.Sensitive))
        // the debug build's test host: typed into as another app's field
        info.privateImeOptions = CapabilityFlags.TEST_HOST_FIELD
        assertEquals(!BuildConfig.DEBUG, CapabilityFlags.forField(info, "own").has(CapabilityFlag.Sensitive))
    }

    @Test
    @Uat("TM-04", "TM-05")
    fun aTerminalIsOneAndLearnsNothing() {
        // Termux's TYPE_NULL with IME_FLAG_NO_FULLSCREEN, ConnectBot's no class with a shown password's variation
        for (type in listOf(InputType.TYPE_NULL, 0x80090)) {
            val info = EditorInfo().apply { inputType = type; imeOptions = EditorInfo.IME_FLAG_NO_FULLSCREEN }
            val flags = CapabilityFlags.fromEditorInfo(info)
            assertTrue("$type", flags.has(CapabilityFlag.Terminal))
            assertTrue("$type", flags.has(CapabilityFlag.Sensitive))
        }
        val text = CapabilityFlags.fromEditorInfo(EditorInfo().apply { inputType = InputType.TYPE_CLASS_TEXT })
        assertFalse(text.has(CapabilityFlag.Terminal))
        assertFalse(text.has(CapabilityFlag.Sensitive))
    }

    @Test
    @Uat("EN-36", "EN-41")
    fun onlyAPasswordAUrlAnEmailOrATerminalKeepsWordHintsOut() {
        // AutoCompleteTextView's 0x30001 and SearchView's 0x90001, both forced by the widget; Chrome's textarea with
        // spellcheck=false 0xa00a1, as a chat app's box asking for no suggestions
        assertEquals(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_AUTO_COMPLETE or InputType.TYPE_TEXT_FLAG_MULTI_LINE, 0x30001)
        assertEquals(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_AUTO_COMPLETE or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS, 0x90001)
        val text = InputType.TYPE_CLASS_TEXT
        assertRows(
            listOf(
                Triple("an AutoCompleteTextView's", 0x30001, true),
                Triple("a SearchView's", 0x90001, true),
                Triple("one asking no suggestions", text or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS, true),
                Triple("Chrome's spellcheck=false textarea", 0xa00a1, true),
                Triple("a multi-line chat box asking none", text or InputType.TYPE_TEXT_FLAG_MULTI_LINE or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS, true),
                Triple("TYPE_NULL", InputType.TYPE_NULL, false),
                Triple("a number", InputType.TYPE_CLASS_NUMBER, true),
                Triple("a phone", InputType.TYPE_CLASS_PHONE, true),
                Triple("a date", InputType.TYPE_CLASS_DATETIME, true),
                Triple("a password", text or InputType.TYPE_TEXT_VARIATION_PASSWORD, false),
                Triple("a web password", text or InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD, false),
                Triple("a shown password", text or InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD, false),
                Triple("a PIN", InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_VARIATION_PASSWORD, false),
                Triple("a URL", text or InputType.TYPE_TEXT_VARIATION_URI, false),
                Triple("an email", text or InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS, false),
                Triple("a web email", text or InputType.TYPE_TEXT_VARIATION_WEB_EMAIL_ADDRESS, false),
            ),
            { it.first },
        ) { (_, type, suggests) ->
            val flags = CapabilityFlags.fromEditorInfo(EditorInfo().apply { inputType = type })
            assertEquals(suggests, RustBarRules.wordHintOffered(InputMethodCatalog.ENGLISH, flags.toLong()))
            assertEquals(suggests, RustBarRules.wordHintOffered(InputMethodCatalog.ENGLISH, flags.toLong()))
        }
    }

    @Test
    fun aPinIsAPassword() {
        fun flags(type: Int) = CapabilityFlags.fromEditorInfo(EditorInfo().apply { inputType = type })
        val pin = flags(InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_VARIATION_PASSWORD)
        assertTrue(pin.has(CapabilityFlag.Password))
        assertFalse(flags(InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_FLAG_SIGNED).has(CapabilityFlag.Password))
    }

    @Test
    fun aShownPasswordIsAPasswordToTheKeyboardOnly() {
        fun info(type: Int, options: Int = 0) = EditorInfo().apply { inputType = type; imeOptions = options }
        val shown = info(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD)
        assertTrue(CapabilityFlags.isPassword(shown))
        // fcitx is told only that it is sensitive
        assertFalse(CapabilityFlags.fromEditorInfo(shown).has(CapabilityFlag.Password))
        assertTrue(CapabilityFlags.isPassword(info(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD)))
        assertTrue(CapabilityFlags.isPassword(info(InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_VARIATION_PASSWORD)))
        assertFalse(CapabilityFlags.isPassword(info(InputType.TYPE_CLASS_TEXT)))
        assertFalse(CapabilityFlags.isPassword(info(InputType.TYPE_CLASS_TEXT, EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING)))
        // the variation's bits mean something else in another class
        assertFalse(CapabilityFlags.isPassword(info(InputType.TYPE_CLASS_NUMBER or InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD)))
    }

    @Test
    fun eachPasswordAndAnIncognitoFieldIsPasswordOrSensitive() {
        fun gated(type: Int, options: Int = 0) =
            CapabilityFlags.fromEditorInfo(EditorInfo().apply { inputType = type; imeOptions = options })
                .hasAny(CapabilityFlag.PasswordOrSensitive)
        val text = InputType.TYPE_CLASS_TEXT
        mapOf(
            "password" to gated(text or InputType.TYPE_TEXT_VARIATION_PASSWORD),
            "web password" to gated(text or InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD),
            "shown password" to gated(text or InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD),
            "PIN" to gated(InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_VARIATION_PASSWORD),
            "incognito" to gated(text, EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING),
        ).forEach { (name, isGated) -> assertTrue(name, isGated) }
        mapOf(
            "text" to gated(text),
            "email" to gated(text or InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS),
            "number" to gated(InputType.TYPE_CLASS_NUMBER),
            // an option that does not turn learning off
            "no extract UI" to gated(text, EditorInfo.IME_FLAG_NO_EXTRACT_UI),
        ).forEach { (name, isGated) -> assertFalse(name, isGated) }
    }
}
