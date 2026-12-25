/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.handwriting.InkReading
import org.fcitx.fcitx5.android.engine.learn.Tier
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.host.KeyStates as HostKeyStates
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

/** uat/ cases moved off the device whole: each case's 操作 on [HostReplay], its 预期 asserted as the .md has it. */
class HostCasesUatTest {
    @get:Rule
    val fileErrors = UserFileErrors()

    @Test
    @Uat("KB-14")
    fun commaAndFullStopAfterChineseAreChinese() = with(HostReplay()) {
        type("nihao")
        space()
        type(",")
        type(".")
        expectText("你好，。")
    }

    @Test
    @Uat("KB-15")
    fun aCommaAfterADigitIsChinese() = with(HostReplay()) {
        type("1")
        type(",")
        expectText("1，")
    }

    @Test
    @Uat("KB-25")
    fun anAddressFieldTypesDigitsAndMarksAsTheyAre() = with(HostReplay()) {
        focus("", EngineReplay.Field.URL)
        type("2")
        type("/")
        expectText("2/")
    }

    @Test
    @Uat("KB-33")
    fun aGlideGoesInWithItsSpaceItsWordChangedOrErasedWholeAMarkTakesTheSpace() = with(HostReplay(im = InputMethodCatalog.ENGLISH)) {
        // ok typed, then the glide: ok in first, as a space would put it
        type("ok")
        glide("hello")
        expectText("ok hello ")
        assertTrue("other words offered: $page", page.size > 1 && page.any { it != "hello" })
        glide("world")
        expectText("ok hello world ")
        val other = page.firstOrNull { it != "world" } ?: error("nothing but world offered: $page")
        pickShown(page.indexOf(other))
        val changed = "ok hello $other "
        expectText(changed)
        glide("hello")
        backspace()
        expectText(changed)
        glide("hello")
        type(",")
        expectText("${changed}hello, ")
    }

    @Test
    @Uat("T9-15")
    fun nineKeysAKeyMissedIsTypedWhereTheRowIsTapped() = with(HostReplay(im = InputMethodCatalog.PINYIN)) {
        pinyinNine("6426")
        tapRow(1)
        assertEquals("|after the first letter in 「$row」", '|', row[1])
        pinyinNine("4")
        expectPreedit("ni hao")
        expectFirst("你好")
        space()
        expectText("你好")
    }

    @Test
    @Uat("PY-39")
    fun aLetterMissedIsTypedWhereTheRowIsTapped() = with(HostReplay()) {
        type("nishiwozuixihunde")
        tapRowAfter("hu")
        assertTrue("the cursor between u and n in 「$row」", "hu|n" in row)
        type("a")
        assertTrue("xi huan de in 「$preedit」", preedit.endsWith("xi huan de"))
        expectFirst("你是我最喜欢的")
        space()
        expectText("你是我最喜欢的")
    }

    @Test
    @Uat("PY-40")
    fun backspaceInTheMiddleOfThePinyin() = with(HostReplay()) {
        type("nishiwozuixihuande")
        tapRowAfter("shi")
        backspace(3)
        expectPreedit("ni wo zui xi huan de")
        assertTrue("the cursor after ni in 「$row」", row.startsWith("ni|"))
        space()
        expectText("你我最喜欢的")
    }

    @Test
    @Uat("PY-42")
    fun aCharacterTakenIsGoneBackToAndBackspaceTakesThePickBack() = with(HostReplay()) {
        type("nihao")
        pick("你")
        assertTrue("你hao in 「$row」", row.replace(" ", "").startsWith("你hao"))
        tapRow(0)
        assertTrue("the cursor after 你 in 「$row」", row.startsWith("你|"))
        assertEquals("你", candidates.first())
        backspace()
        expectPreedit("ni hao")
        backspace()
        expectPreedit("n hao")
    }

    @Test
    @Uat("PY-349")
    fun aPieceTappedIsSwappedForOneAsLongTheRestKept() = with(HostReplay()) {
        type("jintiantianqihenhao")
        pick("今天")
        pick("天气")
        tapRowAfter("今天")
        expectFirst("今天")
        val other = candidates.drop(1).first { it.length == 2 && it != "今天" }
        pick(other)
        assertTrue("$other then 天气 in 「$row」", row.replace(" ", "").startsWith(other + "天气henhao"))
        space()
        assertTrue("the field 「$text」", text.startsWith(other + "天气"))
    }

    @Test
    @Uat("PY-350")
    fun aShorterOneLeavesThePicksAfterItToReadAgain() = with(HostReplay()) {
        type("jintiantianqihenhao")
        pick("今天")
        pick("天气")
        tapRowAfter("今天")
        pick("金")
        assertTrue("金tian tian qi in 「$row」", row.replace(" ", "").startsWith("金tiantianqi"))
    }

    @Test
    @Uat("PY-351")
    fun backspaceRightAfterThePicksTakesTheLastBackNoLetterGone() = with(HostReplay()) {
        type("jintiantianqi")
        pick("今天")
        hardware(EngineReplay.HOME)
        assertTrue("the cursor after 今天 in 「$row」", row.startsWith("今天|"))
        backspace()
        expectPreedit("jin tian tian qi")
    }

    @Test
    @Uat("PY-43")
    fun aStrokeMissedIsTypedWhereTheRowIsTapped() = with(HostReplay()) {
        type("uhp")
        tapRowAfter("一")
        assertTrue("the cursor after 一 in 「$row」", "一|" in row)
        type("s")
        assertEquals("u一丨丿", row.replace("|", ""))
        assertTrue("才 本 村 among ${candidates.take(SHOWN)}", candidates.containsAll(listOf("才", "本", "村")))
    }

    // PY-75 as uat.py runs it: 他 and 大量 learned with nothing before them, so in another field 他 dl has no 他 → 大量 of its own
    // (大量 may still lead there, used twice under dl)
    @Test
    @Uat("PY-75")
    fun wordsSentFromAChatBoxAreLearnedWithNothingBefore() = with(HostReplay(firstField = "chat")) {
        repeat(3) {
            type("dl")
            pick("带来")
            type(".")
        }
        repeat(2) {
            type("ta")
            pick("他")
            send()
            type("dl")
            pick("大量")
            send()
        }
        focus("", name = "text", app = uid)
        type("ta")
        pick("他")
        type("dl")
        assertTrue("大量 among ${candidates.take(SHOWN)}", "大量" in candidates)
        val why = (engines.learning(im, LearningOp.Menu(candidates.indexOf("大量"), "大量")) as LearningResult.Menu).why
        assertNotEquals("why 大量 is at ${candidates.indexOf("大量")} of ${candidates.take(SHOWN)}", Tier.FIRST_HERE, why?.tier)
    }

    @Test
    @Uat("SP-03")
    fun microsoftsSemicolonIsAFinal() = with(HostReplay(engines = settings(EngineSettings(shuangpin = "MS")), im = InputMethodCatalog.SHUANGPIN)) {
        type("x;")
        assertTrue("性 星 among ${candidates.take(SHOWN)}", candidates.containsAll(listOf("性", "星")))
        expectText("")
        backspace(2)
        type(";")
        expectText("；")
        backspace()
        type("ni")
        val first = candidates.first()
        type(";")
        expectText("$first；")
    }

    // written on the letters (the toolbar's 手写) over pinyin: shown where pinyin's code is, not yet in the field
    @Test
    @Uat("HW-02")
    fun aCharacterWrittenIsShownAsTypedWithItsReadings() = with(HostReplay(im = InputMethodCatalog.PINYIN)) {
        write("人", "入", "八")
        assertEquals("人", preedit)
        assertTrue(commits.isEmpty())
        assertTrue("人 among $page", "人" in page)
    }

    // what is written is put in as the keyboard goes, pinyin's code is not (DECISIONS A2)
    @Test
    @Uat("HW-09", "LC-35")
    fun aCharacterNotCommittedIsPutInWhenTheKeyboardGoes() = with(HostReplay(im = InputMethodCatalog.PINYIN)) {
        write("人", "入", "八")
        keyboardHidden()
        expectText("人")
        assertEquals("", preedit)
        type("ni")
        keyboardHidden()
        expectText("人")
    }

    // the same field restarted with a character half written: the service takes back what was read of it before the
    // engine's focus out (which puts in what it was given) and gives it again as the piece going on: it goes in once,
    // the character finished before it as before
    @Test
    @Uat("HW-62")
    fun theFieldRestartedTheCharacterHalfWrittenGoesInOnce() = with(HostReplay(im = InputMethodCatalog.PINYIN)) {
        offer(1, "人", "入", "八")
        offer(2, "一")
        offer(2)
        core.focus(false)
        core.focus(true)
        pause()
        expectText("人")
        offer(3, "一")
        offer(3, "大", "太", "犬")
        assertEquals("大", preedit)
        pick("大")
        expectText("人大")
    }

    // what the keys' ink hands the host for [piece], read as [readings] (none: its reading taken back), as the service does
    private fun HostReplay.offer(piece: Int, vararg readings: String) {
        val reading = if (readings.isEmpty()) InkReading.NONE else InkReading(readings.toList(), DoubleArray(readings.size) { -it.toDouble() })
        val ink = Action.Ink(piece, reading)
        engines.ink(ink, shown = true, im = im)
        key(EngineReplay.symOf(Keyboard.INK), HostKeyStates.VIRTUAL, payload = ink)
        engines.inkSent(ink, im)
        pause()
    }

    // the field tapped while characters are written: they go in as they are, where they were to go
    @Test
    @Uat("HW-25")
    fun aTapInTheFieldPutsTheWrittenInAsItIs() = with(HostReplay(im = InputMethodCatalog.PINYIN)) {
        write("人", "入", "八")
        write("大", "太", "犬")
        assertEquals("人大", preedit)
        tapField()
        expectText("人大")
        assertEquals(listOf("人大"), commits)
        assertEquals("", preedit)
        assertEquals(2, editor.selectionStart)
    }

    // what is written is in the code row, so a tap elsewhere puts it in where the cursor went
    @Test
    @Uat("HW-25")
    fun aTapElsewhereInTheFieldPutsTheWrittenInAtTheNewCursor() = with(HostReplay(im = InputMethodCatalog.PINYIN)) {
        focus("说：", after = "。")
        write("人", "入", "八")
        expectText("说：。")
        editor.setSelection(0, 0)
        tapField()
        expectText("人说：。")
        assertEquals("", preedit)
        assertEquals(1, editor.selectionStart)
    }

    @Test
    @Uat("TBL-24")
    fun aCodeMistypedInTheMiddleIsFixedWhereTheRowIsTapped() = with(HostReplay(im = InputMethodCatalog.WUBI)) {
        type("wvi")
        assertTrue("candidates for wvi", candidates.isNotEmpty())
        expectText("")
        tapRowAfter("v")
        assertTrue("the cursor after v in 「$row」", "wv|i" in row)
        backspace()
        type("q")
        assertTrue("wq|i in 「$row」", "wq|i" in row)
        expectText("")
        tapRowEnd()
        type("y")
        assertTrue("wqiy in 「$row」", row.endsWith("wqiy"))
        expectFirst("你")
        space()
        expectText("你")
    }

    @Test
    @Uat("QU-02")
    fun aMoodWordGivesKaomoji() = with(HostReplay()) {
        quick()
        type("yawn")
        val first = page.first()
        // the faces quickphrase.d/emoji.mb lists under yawn, in its order
        assertEquals("a kaomoji first: $page", listOf("(￣□￣)", "(๑´ڡ`๑)"), page.take(2))
        space()
        expectText(first)
    }

    @Test
    @Uat("QU-03")
    fun anEmojiByItsName() = with(HostReplay()) {
        quick()
        type(":smile:")
        space()
        expectText("😄")
    }

    @Test
    @Uat("QU-04")
    fun aLatexNameGivesItsSymbol() = with(HostReplay()) {
        quick()
        type("\\alpha")
        assertTrue("α among $page", "α" in page)
    }

    @Test
    @Uat("QU-05")
    fun backspacingQuickInputEmptyLeavesIt() = with(HostReplay()) {
        quick()
        type("ya")
        backspace(3)
        assertEquals("", row)
        type("ni")
        expectPreedit("ni")
        expectFirst("你")
    }

    @Test
    @Uat("QU-06")
    fun unicodeByName() = with(HostReplay()) {
        unicode()
        assertTrue("Unicode: on the bar 「$row」", row.startsWith("Unicode"))
        type("degree")
        assertTrue("° among $page", "°" in page)
        pickShown(page.indexOf("°"))
        expectText("°")
    }

    @Test
    @Uat("QU-07")
    fun unicodeByHexCode() = with(HostReplay()) {
        unicode()
        type("U+4F60")
        assertTrue("你 among $page", "你" in page)
    }

    @Test
    @Uat("PR-04")
    fun leavingAPasswordFieldGoesBackToTheInputMethodBefore() = with(HostReplay(im = InputMethodCatalog.WUBI)) {
        focus("", EngineReplay.Field.PASSWORD)
        assertEquals(InputMethodCatalog.ENGLISH, im)
        focus("", EngineReplay.Field.TEXT)
        assertEquals(InputMethodCatalog.WUBI, im)
        type("q")
        expectFirst("我")
    }

    @Test
    @Uat("LC-04")
    fun anotherFieldTappedWhilePinyinIsTypedLeavesNothing() = with(HostReplay()) {
        type("ni")
        focus("", name = "sentence")
        assertEquals("", left)
        expectText("")
        assertEquals("", row)
        type("nihao")
        space()
        expectText("你好")
    }

    private companion object {
        const val SHOWN = 12
    }
}
