/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.graphics.Rect
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.floating.FloatingHandle
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
import org.fcitx.fcitx5.android.input.voice.VoiceFeature
import org.fcitx.fcitx5.android.input.voice.VoicePolishStream
import org.fcitx.fcitx5.android.input.voice.VoicePolishTags
import org.fcitx.fcitx5.android.input.voice.VoiceSession
import org.fcitx.fcitx5.android.input.voice.VoiceTap
import org.fcitx.fcitx5.android.input.voice.VoiceWriting
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** Tapping the bar's microphone to talk, everything after the recognizer; after each, the microphone closed once. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class VoiceTapUatTest : VoiceTapUat() {

    @Test
    @Uat("VO-04")
    fun tappingTheMicrophoneTalksTillItIsTappedAgain() {
        allowMicrophone()
        h.start()
        tapMic()
        assertTrue(talking)
        assertTrue(shown().toString(), string(R.string.voice_hold_listening) in shown())
        assertTrue(h.keys().any { it.id == "space" })
        assertNotNullMask()
        assertTrue(h.shown(mic()))
        assertEquals(1, voice.opened)
        voice.hearing("我们走吧")
        tapMic()
        assertEquals("我们走吧", text())
        assertEquals(0, voice.finishes)
        assertFalse(talking)
        h.advance(1000)
        assertNull(mask())
        tapMic()
        voice.hearing("你好")
        tapMic()
        assertEquals(2, voice.opened)
        assertEquals("我们走吧你好", text())
        assertEquals(2, voice.closes)
    }

    private fun assertNotNullMask() = assertTrue("no mask over the keys", mask() != null)

    @Test
    @Uat("VO-04")
    fun tappingTheMaskStopsIt() {
        allowMicrophone()
        h.start()
        tapMic()
        voice.hearing("我们走吧")
        h.tap(mask()!!)
        h.advance(100)
        assertEquals("我们走吧", text())
        assertFalse(talking)
        h.advance(1000)
        assertNull(mask())
        assertEquals(1, voice.closes)
    }

    // what the last recognition would add (吧) is not waited for, nor typed if it comes after all
    @Test
    @Uat("VO-78")
    fun aTapTypesWhatShowsWithNoTailNorLastRecognition() {
        allowMicrophone()
        h.start(MULTI_LINE)
        tapMic()
        voice.held = true
        voice.hearing("今天天气很好我们走")
        voice.said += "今天天气很好我们走吧"
        tapMic()
        assertEquals("今天天气很好我们走。", text())
        assertEquals(-1 to -1, composing())
        assertEquals(0, voice.finishes)
        assertEquals(0, voice.cuts)
        assertFalse(talking)
        assertEquals(1, voice.closes)
        voice.release()
        voice.hearing("今天天气很好我们走吧")
        h.advance(1000)
        assertEquals("今天天气很好我们走。", text())
        assertNull(mask())
    }

    @Test
    @Uat("VO-78")
    fun aTapBeforeAnythingShowsSaysNothingWasHeard() {
        allowMicrophone()
        h.start(MULTI_LINE)
        tapMic()
        voice.said += "好的"
        tapMic()
        assertEquals("", text())
        assertEquals(0, voice.finishes)
        assertTrue(shown().toString(), string(R.string.voice_hold_nothing) in shown())
        assertEquals(1, voice.closes)
    }

    // stopped by the minute's quiet, the tail and the last recognition run on; a tap then only ends the tail
    @Test
    @Uat("VO-31")
    fun aTapAfterTheQuietStoppedItEndsTheTail() {
        allowMicrophone()
        h.start()
        tapMic()
        voice.held = true
        voice.said += "我们走吧"
        h.advance(VoiceTap.QUIET_MS + 100)
        assertEquals(1, voice.finishes)
        assertEquals(0, voice.cuts)
        tapMic()
        h.advance(100)
        assertEquals(1, voice.cuts)
        assertEquals(1, voice.opened)
        assertEquals("我们走吧", text())
        assertFalse(talking)
        assertEquals(1, voice.closes)
    }

    // hidden, the card cannot be seen: 语音整理's failure not said there, its one hint a process kept for a card that shows
    @Test
    fun hiddenThePolishHintIsKeptForATalkThatShowsIt() {
        allowMicrophone()
        voice.polish = FakeRecognizer.KEEPING
        voice.finishRaw = true
        h.start(MULTI_LINE)
        tapMic()
        voice.said += "你好"
        h.advance(100)
        h.hide()
        h.advance(300)
        assertTrue(text(), text().startsWith("你好"))
        assertFalse(shown().toString(), string(R.string.voice_polish_failed) in shown())
        h.start(MULTI_LINE)
        voice.tagFails = true
        tapMic()
        voice.hearing("再见")
        tapMic()
        assertTrue(shown().toString(), string(R.string.voice_polish_failed) in shown())
    }

    @Test
    @Uat("VO-29")
    fun whatIsSettledIsTypedAsItIsSaid() {
        allowMicrophone()
        h.start(MULTI_LINE)
        tapMic()
        // one segment: the recognizer may still choose it otherwise, all of it composing
        voice.heard("今天天气，")
        h.advance(100)
        assertEquals("今天天气，", text())
        assertEquals(0 to 5, composing())
        voice.heard("很好，")
        h.advance(100)
        assertEquals("今天天气，很好，", text())
        assertEquals(5 to 8, composing())
        voice.hearing("我们")
        h.advance(100)
        assertEquals("今天天气，很好，我们", text())
        assertEquals(5 to 10, composing())
        voice.hearing("我们走吧")
        tapMic()
        assertEquals("今天天气，很好，我们走吧。", text())
        assertEquals(-1 to -1, composing())
        assertEquals(1, voice.closes)
    }

    @Test
    @Uat("VO-05", "VO-28")
    fun theMaskHasNoEnterStoppedTheKeyboardsSendsIt() {
        allowMicrophone()
        h.start()
        tapMic()
        val mask = mask()!!
        assertEquals(emptyList<String>(), KeyboardHarness.all(mask).mapNotNull { it.contentDescription?.toString() }.toList())
        voice.hearing("我们走吧")
        h.tap(mask)
        h.advance(1000)
        assertEquals("我们走吧", text())
        assertNull(mask())
        assertEquals(0, enters())
        val enter = enter()
        h.touch(enter, h.at(enter))
        assertEquals(h.api.calls.toString(), 1, enters())
        assertEquals(1, voice.closes)
    }

    @Test
    @Uat("VO-29")
    fun theCursorMovedWhileTalkingTheTailComposesWhereItWent() {
        allowMicrophone()
        h.start(MULTI_LINE)
        tapMic()
        voice.heard("今天天气，")
        voice.heard("很好，")
        h.advance(100)
        assertEquals("今天天气，很好，", text())
        h.field.setSelection(0)
        h.idle()
        assertEquals("今天天气，", text())
        voice.hearing("我们")
        h.advance(100)
        assertEquals("很好，我们今天天气，", text())
        voice.hearing("我们走吧")
        tapMic()
        assertEquals("很好，我们走吧。今天天气，", text())
        assertEquals(-1 to -1, composing())
        assertEquals(1, voice.closes)
    }

    @Test
    @Uat("VO-29")
    fun whatTheAppSentIsNotTypedAgain() {
        allowMicrophone()
        h.start(MULTI_LINE)
        tapMic()
        voice.heard("今天天气，")
        voice.heard("很好，")
        h.advance(100)
        assertEquals("今天天气，很好，", text())
        h.field.text.clear()
        h.idle()
        assertEquals("", text())
        assertTrue(talking)
        tapMic()
        h.advance(100)
        assertEquals("", text())
        assertFalse(talking)
        assertEquals(1, voice.closes)
    }

    @Test
    @Uat("VO-29")
    fun whatTheAppRewroteIsNotTypedAgainTheTalkGoesOn() {
        allowMicrophone()
        h.start(MULTI_LINE)
        tapMic()
        voice.heard("今天天气，")
        voice.heard("很好，")
        h.advance(100)
        h.field.setText("好的")
        h.field.setSelection(2)
        h.idle()
        assertEquals("好的", text())
        voice.hearing("我们走吧")
        tapMic()
        assertEquals("好的我们走吧。", text())
        assertEquals(1, voice.closes)
    }

    /** Sent, then talking on: what is said next starts afresh, nothing sent typed again. */
    @Test
    @Uat("VO-29")
    fun afterTheAppSentItWhatIsSaidNextStartsAfresh() {
        allowMicrophone()
        h.start(MULTI_LINE)
        tapMic()
        voice.heard("今天天气，")
        voice.heard("很好，")
        h.advance(100)
        h.field.text.clear()
        h.idle()
        voice.heard("我们走吧")
        h.advance(100)
        assertEquals("我们走吧", text())
        voice.hearing("明天见")
        tapMic()
        assertEquals("我们走吧明天见。", text())
        assertEquals(1, voice.closes)
    }

    /** Sent while a segment was still being said: what the polish later writes of it is not typed again. */
    @Test
    @Uat("VO-29")
    fun afterTheAppSentMidSegmentWhatThePolishRewroteIsNotTypedAgain() {
        allowMicrophone()
        polishDroppingUmMarkingLe()
        h.start(MULTI_LINE)
        tapMic()
        voice.hearing("我到了吗")
        h.advance(100)
        assertEquals("我到了吗", text())
        h.field.text.clear()
        h.idle()
        voice.hearing("我到了吗好的")
        h.advance(100)
        assertEquals("好的", text())
        tapMic()
        assertEquals("好的。", text())
        assertEquals(1, voice.closes)
    }

    /**
     * The send reaches what was heard only at its next segment (the run restarts it there; the recognizer is never told):
     * that segment is the new utterance's, not lost. Not a race here: each push's ops are done before the next event.
     */
    @Test
    @Uat("VO-29")
    fun afterTheAppSentWhatTheRecognizerHeardBeforeItKnewIsNotLost() {
        allowMicrophone()
        h.start(MULTI_LINE)
        tapMic()
        voice.heard("今天天气，")
        h.advance(100)
        h.field.text.clear()
        h.idle()
        voice.heard("很好")
        h.advance(100)
        voice.hearing("我们")
        h.advance(100)
        assertEquals("很好我们", text())
        voice.hearing("我们走吧")
        tapMic()
        assertEquals("很好我们走吧。", text())
        assertEquals(1, voice.closes)
    }

    /** All recognized before the send, nothing heard after: what comes back at the end is what went, nothing typed. */
    @Test
    @Uat("VO-29")
    fun afterTheAppSentTheLastUtterancesTextAtTheEndTypesNothing() {
        allowMicrophone()
        h.start(MULTI_LINE)
        tapMic()
        voice.heard("今天天气，")
        h.advance(100)
        h.field.text.clear()
        h.idle()
        tapMic()
        h.advance(100)
        assertEquals("", text())
        assertEquals(1, voice.closes)
    }

    private val wait = "你等我一下我们一起去吃饭吧好不好"

    private fun polishDroppingUmMarkingLe() {
        val tags = VoicePolishTags(listOf("keep", "del"), listOf("", "，", "。"), listOf("none"))
        val tagger = VoicePolishStream.Tagger { w ->
            VoicePolishStream.Labels(IntArray(w.size) { if (w[it] == '嗯'.code) VoicePolishTags.DEL else VoicePolishTags.KEEP }, IntArray(w.size) { if (w[it] == '了'.code) 2 else 0 })
        }
        voice.polish = tags to tagger
    }

    @Test
    @Uat("VO-29")
    fun polishedTheFrozenPartIsTypedAsItIsSaid() {
        allowMicrophone()
        polishDroppingUmMarkingLe()
        h.start(MULTI_LINE)
        tapMic()
        // a character's labels freeze once 16 follow it
        voice.heard("嗯我到了马上走$wait")
        h.advance(100)
        assertEquals("我到了。马上走$wait", text())
        // typed up to the mark the tagger put after 了
        assertEquals(4 to 7 + wait.length, composing())
        tapMic()
        assertEquals("我到了。马上走$wait。", text())
        assertEquals(-1 to -1, composing())
        assertEquals(1, voice.closes)
    }

    @Test
    @Uat("VO-29")
    fun polishedThenThePolishFailingAtTheEndOnlyWhatFollowsIsTyped() {
        allowMicrophone()
        polishDroppingUmMarkingLe()
        h.start(MULTI_LINE)
        tapMic()
        voice.heard("嗯我到了马上走$wait")
        h.advance(100)
        assertEquals("我到了。马上走$wait", text())
        voice.finishRaw = true
        // the minute's quiet: the last recognition still runs
        h.advance(VoiceTap.QUIET_MS + 100)
        assertEquals("我到了。马上走$wait", text())
        assertEquals(-1 to -1, composing())
        assertEquals(1, voice.closes)
    }

    @Test
    @Uat("VO-29")
    fun underEnglishWhatIsSaidIsTypedOnce() {
        allowMicrophone()
        h.start(MULTI_LINE)
        // not Chinese: what composes is finished, not picked, before a commit (PendingInputPolicy)
        val english = InputMethodEntry(InputMethodCatalog.ENGLISH, "English", "", "En", "en")
        h.api.inputMethodEntryCached = english
        h.emit(HostEvent.InputMethodChanged(english))
        h.advance(100)
        tapMic()
        voice.heard("你好，")
        voice.heard("世界，")
        h.advance(100)
        assertEquals("你好，世界，", text())
        voice.hearing("走吧。")
        tapMic()
        assertEquals("你好，世界，走吧。", text())
        assertEquals(-1 to -1, composing())
        assertEquals(1, voice.closes)
    }

    // the tail typed once, not twice, when the views are made anew
    @Test
    @Uat("VO-29")
    fun theViewsMadeAnewWhileTalkingTheTailIsTypedOnce() {
        allowMicrophone()
        h.start(MULTI_LINE)
        tapMic()
        voice.heard("今天天气，")
        h.advance(100)
        assertEquals(0 to 5, composing())
        // a rebuild while the tail still composes: not finished in the field as text, then typed again by the old view's end
        TestStyles.set(KeyboardStyle.FLOATING)
        restore += { TestStyles.clear() }
        h.idle()
        h.relayout()
        h.advance(1000)
        assertEquals(text(), 1, text().split("今天天气").size - 1)
    }

    @Test
    @Uat("VO-04")
    fun floatingTheMaskGoesWithTheKeyboard() {
        allowMicrophone()
        TestStyles.set(KeyboardStyle.FLOATING)
        restore += { TestStyles.clear() }
        h.start()
        h.keyboard.translationX = 40f
        h.keyboard.translationY = -120f
        h.keyboard.scaleX = 0.8f
        h.keyboard.scaleY = 0.8f
        h.relayout()
        tapMic()
        val mask = mask()!!
        assertTrue("not the keyboard's own", mask.parent === h.keyboard)
        val board = Rect().also { h.keyboard.getGlobalVisibleRect(it) }
        val bar = Rect().also { h.bar.getGlobalVisibleRect(it) }
        val seen = Rect().also { mask.getGlobalVisibleRect(it) }
        assertTrue("$seen not in $board", board.contains(seen))
        assertTrue("$seen over $bar", seen.top >= bar.bottom - 1)
        val key = h.keyNamed("space").bounds
        assertTrue("$key not under $seen", seen.contains(key))
        voice.hearing("你好")
        tapMic()
        assertEquals("你好", text())
        assertEquals(1, voice.closes)
    }

    @Test
    @Uat("VO-04")
    fun floatingDraggingItsHandleTalksOn() {
        allowMicrophone()
        TestStyles.set(KeyboardStyle.FLOATING)
        restore += { TestStyles.clear() }
        // the preferences are one for every test of the JVM (OneDefaultPreferencesShadow): put back, or a later test
        // measures the floating keyboard there
        AppPrefs.getInstance().internal.run {
            restore += {
                floatingKeyboardX.setValue(floatingKeyboardX.defaultValue)
                floatingKeyboardY.setValue(floatingKeyboardY.defaultValue)
            }
        }
        h.start()
        tapMic()
        val handle = KeyboardHarness.find<FloatingHandle>(h.inputView)!!
        assertTrue(h.shown(handle))
        val at = h.box(handle)
        h.drag(handle, at.exactCenterX() + 30f, at.exactCenterY() - 150f)
        h.advance(100)
        assertTrue(talking)
        assertEquals(0, voice.finishes)
        voice.hearing("你好")
        tapMic()
        assertEquals("你好", text())
        assertEquals(1, voice.closes)
    }

    @Test
    @Uat("VO-04")
    fun startedFromAShortcutTheMicrophoneStillStopsItOnce() {
        allowMicrophone()
        h.start()
        VoiceFeature.tap(h.inputView) { h.service.commitText(it) }
        h.advance(100)
        assertTrue(talking)
        voice.hearing("我们走吧")
        // a real touch: ends it once, its going down not taken for a press off the mask first
        val mic = mic()
        h.touch(mic, h.at(mic))
        h.advance(100)
        assertEquals(0, voice.finishes)
        assertEquals(0, voice.cuts)
        assertFalse(talking)
        assertEquals("我们走吧", text())
        assertEquals(1, voice.closes)
    }

    @Test
    @Uat("VO-26")
    fun gettingReadyShowsTillTheMicrophoneIsOn() {
        allowMicrophone()
        h.start()
        voice.warm = false
        tapMic()
        assertTrue(shown().toString(), string(R.string.voice_hold_preparing) in shown())
        assertFalse(shown().toString(), string(R.string.voice_hold_listening) in shown())
        voice.on()
        h.advance(100)
        assertTrue(shown().toString(), string(R.string.voice_hold_listening) in shown())
        tapMic()
        assertFalse(talking)
        assertEquals(1, voice.closes)
    }

    @Test
    @Uat("VO-27")
    fun aSilentMicrophoneIsSaid() {
        allowMicrophone()
        h.start()
        voice.warm = false
        tapMic()
        voice.silent()
        h.advance(100)
        assertTrue(shown().toString(), string(R.string.voice_hold_silent) in shown())
        voice.on()
        h.advance(100)
        assertTrue(shown().toString(), string(R.string.voice_hold_listening) in shown())
        voice.hearing("你好")
        tapMic()
        assertEquals("你好", text())
        assertFalse(talking)
        assertEquals(1, voice.closes)
    }

    // the tapped card as the held one: 加载中 till the models are in; a notice stays over a later 正在听
    @Test
    @Uat("VO-65")
    fun theTappedCardSaysLoadingTillTheModelsAreInAndKeepsANotice() {
        voice.enhanced = true
        voice.warm = false
        allowMicrophone()
        h.start()
        tapMic()
        voice.loading()
        voice.on()
        h.advance(16)
        assertTrue(shown().toString(), string(R.string.voice_hold_loading) in shown())
        assertFalse(shown().toString(), string(R.string.voice_hold_listening) in shown())
        voice.loaded()
        h.advance(16)
        assertTrue(shown().toString(), string(R.string.voice_hold_listening) in shown())
        voice.hot()
        voice.silent()
        h.advance(16)
        assertTrue(shown().toString(), string(R.string.voice_fun_hot) in shown())
    }

    // the Rust library not loading throws an Error as the talk is made: said on the card, the keyboard on, the next tap talks
    @Test
    @Uat("VO-39")
    fun aTalkThatCannotBeMadeSaysSoAndTheNextTapTalks() {
        allowMicrophone()
        h.start()
        VoiceSession.models = { _, _, _ -> throw UnsatisfiedLinkError("libyoumo_ffi.so") }
        tapMic()
        assertFalse(talking)
        assertTrue(shown().toString(), string(R.string.voice_recognition_failed) in shown())
        assertTrue(h.keys().any { it.id == "space" })
        voice.install()
        h.advance(1000)
        tapMic()
        assertTrue(talking)
        voice.hearing("你好")
        tapMic()
        assertEquals("你好", text())
        assertEquals(1, voice.closes)
    }

    // a Fun call that threw is never answered: counted as under way, it would keep the models open for good
    @Test
    @Uat("VO-39")
    fun aFunCallThatThrowsEndsTheTalkAndTheModelsClose() {
        voice.enhanced = true
        voice.funThrows = true
        allowMicrophone()
        h.start()
        tapMic()
        voice.heard("你好")
        h.advance(100)
        assertFalse(talking)
        assertTrue(shown().toString(), string(R.string.voice_recognition_failed) in shown())
        assertEquals(1, voice.closes)
    }

    // 语音写法's rules as the listener hands them over with the models, read off the main thread there
    @Test
    @Uat("VO-72")
    fun whatIsSaidIsWrittenByTheRulesTheListenerHandedOver() {
        allowMicrophone()
        h.start()
        voice.writing = listOf(VoiceWriting.Rule("微信", "WeChat"))
        tapMic()
        h.advance(16)
        voice.hearing("发微信")
        tapMic()
        assertEquals("发WeChat", text())
    }
}
