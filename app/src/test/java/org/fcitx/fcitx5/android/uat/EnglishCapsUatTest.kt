/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.text.InputType
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.FakeHostApi
import org.fcitx.fcitx5.android.core.HostApi
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.glide.Glide
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.ShownKey
import org.fcitx.fcitx5.android.input.keyboard.KeyDrawing
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** What the keyboard sends as the field asks (AutoCaps); the text English would commit is put in the field by hand. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class EnglishCapsUatTest {

    private var open: KeyboardHarness? = null

    @After
    fun close() {
        open?.close()
    }

    private fun english(inputType: Int, autoCaps: Boolean = true) =
        KeyboardHarness(im = KeyboardHarness.ENGLISH, autoCaps = autoCaps).also { open = it }.start(inputType).also {
        it.emit(HostEvent.InputMethodChanged(KeyboardHarness.ENGLISH))
    }

    private fun KeyboardHarness.letter(c: Char): ShownKey = keys().first { it.label.equals(c.toString(), ignoreCase = true) }

    private fun KeyboardHarness.typed(): String = api.calls.filter { it.startsWith("sendKey") && "up=false" in it }.joinToString("") { call ->
        Regex("(?:char|key)=([^,]+),").find(call)?.groupValues?.get(1)
            ?: Regex("sym=(\\d+)").find(call)?.groupValues?.get(1)?.toInt()?.toChar()?.toString()
            ?: error("a key not read: $call")
    }

    @Test
    @Uat("EN-09")
    fun aSentencesFirstLetterIsACapital() {
        val h = english(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES)
        h.tap(h.letter('h'))
        h.tap(h.letter('i'))
        assertEquals("Hi", h.typed())
        h.field.setText("Hi. ")
        h.field.setSelection(4)
        h.idle()
        h.tap(h.letter('o'))
        h.tap(h.letter('k'))
        assertEquals("HiOk", h.typed())
    }

    // keeps the glides offered: whether each came with Shift on
    private val fake = FakeHostApi().apply { inputMethodEntryCached = KeyboardHarness.ENGLISH }
    private val glides = ArrayList<Glide>()
    private val keepingGlides = object : HostApi by fake {
        override suspend fun offerGlide(glide: Glide): Boolean {
            glides += glide
            return true
        }
    }

    private fun KeyboardHarness.glide(from: Char, to: Char) {
        val end = letter(to).bounds
        drag(letter(from), end.exactCenterX(), end.exactCenterY(), steps = 12)
    }

    private fun KeyboardHarness.typedIn(text: String) {
        field.setText(text)
        field.setSelection(text.length)
        idle()
    }

    @Test
    @Uat("EN-21")
    fun aGlideTakesShiftWhereTheFieldAsksACapitalOrItIsPressed() {
        AppPrefs.getInstance().keyboard.keyDrawing.setValue(KeyDrawing.Glide)
        try {
            val h = KeyboardHarness(im = KeyboardHarness.ENGLISH, host = keepingGlides, autoCaps = true).also { open = it }
                .start(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES)
            check(fake.events.tryEmit(HostEvent.InputMethodChanged(KeyboardHarness.ENGLISH)))
            h.idle()
            h.glide('h', 'o')
            h.typedIn("Hello ")
            h.glide('l', 'n')
            h.typedIn("Hello London. ")
            h.glide('i', 'm')
            h.typedIn("So ")
            h.glide('i', 'm')
            assertEquals(listOf(true, false, true, false), glides.map { it.shift })
            h.close()
            glides.clear()
            // 句首自动大写 off: Shift is the user's alone
            val q = KeyboardHarness(im = KeyboardHarness.ENGLISH, host = keepingGlides).also { open = it }
                .start(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS)
            check(fake.events.tryEmit(HostEvent.InputMethodChanged(KeyboardHarness.ENGLISH)))
            q.idle()
            q.typedIn("ok ")
            q.glide('i', 'm')
            q.typedIn("")
            q.tap(q.describedKey("Shift"))
            q.glide('h', 'o')
            assertEquals(listOf(false, true), glides.map { it.shift })
        } finally {
            AppPrefs.getInstance().keyboard.keyDrawing.setValue(KeyDrawing.Off)
        }
    }

    @Test
    @Uat("EN-10")
    fun anAddressFieldGetsNoCapitals() {
        val h = english(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI)
        "abc".forEach { h.tap(h.letter(it)) }
        assertEquals("abc", h.typed())
    }

    @Test
    @Uat("EN-42")
    fun everyFieldButACodeOneStartsASentenceWithACapitalWhateverItAsks() {
        val text = InputType.TYPE_CLASS_TEXT
        val rows = listOf(
            "a text field asking no capitals" to (text to "Ab"),
            "a chat box asking no suggestions nor capitals" to ((text or InputType.TYPE_TEXT_FLAG_MULTI_LINE or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS) to "Ab"),
            "one asking words" to ((text or InputType.TYPE_TEXT_FLAG_CAP_WORDS) to "Ab"),
            "an email" to ((text or InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS) to "ab"),
            "a URL" to ((text or InputType.TYPE_TEXT_VARIATION_URI) to "ab"),
            "a shown password" to ((text or InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD) to "ab"),
        )
        for ((why, row) in rows) {
            open?.close()
            val h = english(row.first)
            h.tap(h.letter('a'))
            h.tap(h.letter('b'))
            assertEquals(why, row.second, h.typed())
        }
        open?.close()
        val h = english(text or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES, autoCaps = false)
        h.tap(h.letter('a'))
        assertEquals("句首自动大写 off", "a", h.typed())
    }

    // the panel's own ground covered the letters, which came back with no case
    @Test
    @Uat("EN-61")
    fun backFromAPanelASentenceStillStartsWithACapital() {
        val h = english(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES)
        h.tap(h.described(h.service.getString(R.string.expand_toolbar)))
        h.after(500)
        h.tap(h.described(h.service.getString(R.string.text_editing)))
        h.tap(h.described(h.service.getString(R.string.back_to_keyboard)))
        h.tap(h.letter('h'))
        assertEquals("H", h.typed())
    }
}
