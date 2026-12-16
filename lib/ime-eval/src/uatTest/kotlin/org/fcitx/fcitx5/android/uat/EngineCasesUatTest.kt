/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.learn.control.BackupOp
import org.fcitx.fcitx5.android.engine.learn.control.BackupResult
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.learn.control.MenuItem
import org.fcitx.fcitx5.android.engine.learn.control.WordKind
import org.fcitx.fcitx5.android.engine.pinyin.Near
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.pinyin.Touch
import org.fcitx.fcitx5.android.engine.reading.CandidateCard
import org.fcitx.fcitx5.android.engine.reading.ReadingStyle
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Offer
import org.fcitx.fcitx5.android.engine.runtime.TableSettings
import org.fcitx.fcitx5.android.host.KeyStates as HostKeyStates
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** uat/'s cases of the engine alone that no other class here has, over the app's data. */
class EngineCasesUatTest {
    private fun EngineReplay.typed(keys: String): List<String> {
        focus("")
        type(keys)
        return candidates
    }

    private fun EngineReplay.line(text: String): String = when (val card = engines.card(im, candidates.indexOf(text), text)) {
        is CandidateCard.Word -> card.line
        is CandidateCard.Char -> card.line
        else -> "$card"
    }

    private fun EngineReplay.tap(c: Char, touch: Touch) = key(EngineReplay.symOf(c.code), payload = Action.Key(c, touch = touch))

    // [dx], [dy] off the key's centre in keys, its neighbours around it
    private fun at(dx: Float, dy: Float, vararg near: Near) = Touch(dx, dy, 36f, 50f, near.toList())

    // ---- readings and cards

    @Test
    @Uat("T9-64", "SP-29")
    fun aWordIsReadTheSameTypedAnyWay() {
        with(EngineReplay()) {
            type(EngineReplay.nineKeys("9464264"))
            assertEquals("yín háng", line("银行"))
        }
        with(EngineReplay(im = InputMethodCatalog.SHUANGPIN)) {
            type("ynhh")
            assertEquals("yín háng", line("银行"))
        }
    }

    @Test
    @Uat("PY-113")
    fun aCharacterOfTwoReadingsIsReadAsTypedFilteredByStrokesToo() = with(EngineReplay()) {
        for ((style, said) in listOf(ReadingStyle.PINYIN to "háng", ReadingStyle.ZHUYIN to "ㄏㄤˊ")) {
            engines.settings = engines.settings.copy(candidateReading = style)
            typed("hang")
            assertEquals(said, readingOf("行"))
            stroke("p")
            assertEquals(said, readingOf("行"))
        }
    }

    @Test
    @Uat("PY-131")
    fun traditionalOutputHasTheCardOfItsCharactersAsShown() {
        with(HostReplay()) {
            toggle("chttrans")
            type("yinhang")
            val card = engines.card(im, page.indexOf("銀行"), "銀行", shown = core::shownText) as CandidateCard.Word
            assertEquals("yín háng", card.line)
            assertEquals(listOf("銀", "行"), card.card.rows.map { it.text })
        }
        with(HostReplay()) {
            toggle("chttrans")
            write("国", "口")
            val card = engines.card(im, page.indexOf("國"), "國", shown = core::shownText) as CandidateCard.Looked
            assertEquals("國", card.card.text)
        }
    }

    // ---- keys pressed beside the ones meant

    @Test
    @Uat("PY-140", "SP-42")
    fun shuangpinsSlipIsShownAndLearnedAsTheKeysMeant() = with(EngineReplay(settings(EngineSettings(shuangpin = EngineSettings.XIAOHE)), im = InputMethodCatalog.SHUANGPIN)) {
        // tq spells nothing (tiu); q tapped low, toward a under it
        tap('t', at(0f, 0f, Near('r', -1f, 0f), Near('y', 1f, 0f)))
        tap('q', at(0.3f, 0.45f, Near('w', 1f, 0f), Near('a', 0.5f, 1f)))
        pause()
        expectPreedit("ta")
        expectFirst("他")
        fun tama() {
            focus("")
            tap('t', at(0.35f, 0f, Near('r', -1f, 0f), Near('y', 1f, 0f)))
            type("ama")
        }
        fun order() = candidates.indexOf("他") to candidates.indexOf("呀")
        val ya = typed("ya").indexOf("呀")
        repeat(2) {
            tama()
            assertTrue("${candidates.take(12)}", order().let { (ta, slipped) -> ta in 0 until slipped })
            pick("呀")
            pick("吗")
        }
        tama()
        assertTrue("${candidates.take(12)}", order().let { (ta, slipped) -> ta in 0 until slipped })
        assertTrue("ya: ${candidates.take(5)}", typed("ya").indexOf("呀") <= ya)
    }

    @Test
    @Uat("T9-67")
    fun theNineKeysCodeShowsTheSyllableMeant() = with(EngineReplay()) {
        val nine = Keyboard.pinyinNineKey('9')
        key(EngineReplay.symOf(nine))
        key(EngineReplay.symOf(nine), payload = Action.Key('9', touch = at(0f, -0.4f, Near('6', 0f, -1f), Near('8', -1f, 0f))))
        pause()
        expectFirst("我")
        expectPreedit("wo")
    }

    @Test
    @Uat("T9-77")
    fun aLetterMultiTappedKeepsOnlyTheLatinWordsWithIt() {
        fun after(letter: Char, presses: Int) = with(EngineReplay()) {
            key(EngineReplay.symOf(Keyboard.letterKey('g', again = false)))
            repeat(presses - 1) { key(EngineReplay.symOf(Keyboard.letterKey(if (it == 0) 'h' else letter, again = true))) }
            type(EngineReplay.nineKeys("74663"))
            candidates
        }
        assertTrue("iPhone" in after('i', 3))
        assertTrue("iPhone" !in after('h', 2))
    }

    @Test
    @Uat("PY-313")
    fun theFourteenKeysUiOffersItsLettersOneByOne() = with(EngineReplay()) {
        val g14 = NineKeyLetters.G14
        fun letters(vararg letters: String) = letters.forEach { syllable(it) }
        type("ing".map { g14.key(it) }.joinToString(""))
        assertEquals(listOf("U", "I"), panel.syllables.takeLast(2))
        letters("I", "N", "G")
        expectFirst("ing")
    }

    // ---- 笔画筛选

    @Test
    @Uat("PY-136")
    fun aCharacterBroughtUpIsItsOwnToPinAndBlock() = with(EngineReplay()) {
        typed("keyi")
        stroke("h")
        val up = candidates[1]
        assertEquals("a character second: ${candidates.take(5)}", 1, up.codePointCount(0, up.length))
        val menu = learn(LearningOp.Menu(1, up)) as LearningResult.Menu
        assertEquals(up, menu.text)
        assertTrue("$menu", MenuItem.PIN in menu.items && MenuItem.BLOCK in menu.items)
        assertTrue(line(up), line(up).isNotEmpty())
        learn(LearningOp.Pin(1, up))
        typed("keyi")
        stroke("h")
        assertTrue("${candidates.take(5)}", candidates.indexOf(up) in 0..1)
        learn(LearningOp.Block(candidates.indexOf(up), up))
        val before = typed("keyi")
        assertTrue(up !in before)
        stroke("h")
        assertTrue(up !in candidates)
        assertEquals(1, candidates[1].codePointCount(0, candidates[1].length))
        backspace()
        assertEquals(before, candidates)
    }

    @Test
    @Uat("PY-157")
    fun theCandidateTappedPastTheFirstPageIsTheOnePutIn() {
        for (at in listOf(1, 9, 14)) {
            with(HostReplay()) {
                type("nizai")
                key(EngineReplay.symOf(Keyboard.strokeKey('h')))
                pause()
                val shown = candidates
                assertTrue("${shown.take(5)}", "你在" !in shown && shown.size > at)
                pause()
                assertEquals(shown, candidates)
                pick(shown[at])
                // one that takes only the first syllables leaves the rest to go on with
                assertTrue("${shown[at]}: $text $preedit", text == shown[at] || preedit.startsWith(shown[at]))
            }
        }
    }

    // ---- learning

    @Test
    @Uat("PY-117")
    fun aLatinWordBlockedInPinyinStaysBlockedOverARestartTillRestored() = with(EngineReplay()) {
        assertTrue("iPhone" in typed("iphone"))
        assertTrue(learn(LearningOp.Block(candidates.indexOf("iPhone"), "iPhone")) is LearningResult.Done)
        restart()
        assertTrue("iPhone" !in typed("iphone"))
        val blocked = engines.userWords().filter { it.text.equals("iPhone", ignoreCase = true) }
        assertEquals("$blocked", 1, blocked.size)
        engines.removeWords(blocked)
        assertTrue("iPhone" in typed("iphone"))
    }

    @Test
    @Uat("PY-161")
    fun aWordTypedWithAToneAndWithoutLearnsAsOne() {
        fun full(keys: String) = keys.map { if (it in "ˊˇˋ˙") Keyboard.zhuyinTone("ˊˇˋ˙".indexOf(it) + 2) else Keyboard.zhuyinKey(it) }
        with(EngineReplay()) {
            fun typed(keys: String): List<String> {
                focus("")
                full(keys).forEach { key(EngineReplay.symOf(it)) }
                pause()
                return candidates
            }
            val fresh = typed("ㄋㄧ").first()
            assertNotEquals("拟", fresh)
            typed("ㄋㄧˇ")
            pick("拟")
            typed("ㄋㄧ")
            pick("拟")
            assertEquals("拟", typed("ㄋㄧ").first())
            assertEquals("拟", typed("ㄋㄧˇ").first())
            assertNotEquals("拟", typed("ㄋㄧˊ").first())
            val at = typed("ㄋㄧ").indexOf("拟")
            assertTrue(learn(LearningOp.Delete(at, "拟")) is LearningResult.Done)
            assertEquals(fresh, typed("ㄋㄧ").first())
        }
    }

    @Test
    @Uat("PY-162")
    fun theSameKeysAndContextGiveTheSameListHoweverTheyCame() = with(EngineReplay()) {
        val keys = "womenjintianxiawuquyinhangbanshi"
        val first = typed(keys)
        pause()
        assertEquals(first, candidates)
        backspace()
        type("i")
        assertEquals(first, candidates)
    }

    @Test
    @Uat("SP-44")
    fun aWordNotTypedForThirtyTypingDaysIsReadByWholeSyllablesOnly() = with(EngineReplay(im = InputMethodCatalog.SHUANGPIN)) {
        val word = "什么时候"
        typed("ufmeuihb")
        pick(word)
        assertTrue(word in typed("ufmuh"))
        repeat(TYPING_DAYS) {
            UatEngines.Clock.days(1)
            typed("ni")
            space()
        }
        assertTrue(word !in typed("ufmuh"))
        typed("ufmeuihb")
        pick(word)
        assertTrue(word in typed("ufmuh"))
    }

    @Test
    @Uat("SP-45")
    fun aKeyReadAloneReadsNoImportedWordNeverTyped() = with(EngineReplay(im = InputMethodCatalog.SHUANGPIN)) {
        // 自然码 jing = jy, then m, u: mu is a syllable
        assertEquals(1, engines.importWords(sequenceOf("鲸喵书 jing miao shu"), "w.txt").imported)
        assertTrue("鲸喵书" !in typed("jymu"))
        typed("jymcuu")
        pick("鲸喵书")
        assertTrue("鲸喵书" in typed("jymu"))
    }

    @Test
    @Uat("PR-72")
    fun clearingTheLastMinutesTakesTheTablesWordsRememberedSince() = with(HostReplay(im = InputMethodCatalog.WUBI)) {
        fun remembered(vararg codes: String) {
            focus("")
            codes.forEach { type(it) }
            remember(0)
        }
        fun shown(code: String): List<String> {
            focus("")
            type(code)
            return candidates.also { backspace(code.length) }
        }
        // 汪 igg␣, 小 ih␣, 明 je␣; 鲸 qgy␣... as the table commits them
        remembered("igg ", "ih ", "je ")
        val (old, oldCode) = remembered.last().let { it.text to it.code }
        away(30 * MINUTE)
        remembered("qgy ", "lfq ")
        val (new, newCode) = remembered.last().let { it.text to it.code }
        assertTrue("$old $new", old in shown(oldCode) && new in shown(newCode))
        assertTrue(engines.learning(null, LearningOp.ClearRecent(LearningOp.Span.TEN_MINUTES)) is LearningResult.Cleared)
        assertTrue("$old after", old in shown(oldCode))
        assertTrue("$new after", new !in shown(newCode))
    }

    @Test
    @Uat("PR-74")
    fun demotionsMergeAtARestorePinsWinning() = with(EngineReplay()) {
        fun backup(op: BackupOp) = engines.learning(null, op) as BackupResult
        val shi = typed("shi")
        val (a, b) = shi
        learn(LearningOp.Demote(0, a))
        learn(LearningOp.Demote(candidates.indexOf(b), b))
        val saved = checkNotNull(backup(BackupOp.Copy).bytes)
        learn(LearningOp.Demote(candidates.indexOf(a), a, on = false))
        learn(LearningOp.Pin(candidates.indexOf(b), b))
        assertEquals(b, typed("shi").first())
        assertTrue(backup(BackupOp.Restore(saved)).ok)
        val after = typed("shi")
        assertEquals(b, after.first())
        assertTrue("$a in ${after.take(10)}", after.indexOf(a) >= engines.settings.pageSize)
    }

    // ---- 拆字

    @Test
    @Uat("PY-178")
    fun chaiziOnTheNineKeys() {
        val u = String(Character.toChars(Keyboard.chaiziU(InputMethodCatalog.T9)))
        // a syllable taken leaves the characters with it there
        with(EngineReplay()) {
            type(u + EngineReplay.nineKeys("648648"))
            val all = candidates
            syllable("niu")
            assertTrue("$all $candidates", "牪" in all && "牪" in candidates && candidates.size < all.size)
        }
        // Enter puts in U and the code as typed, never the key's own code
        with(EngineReplay()) {
            type(u + EngineReplay.nineKeys("748494748494"))
            enter()
            assertTrue(text, text.startsWith("U") && text.length > 1)
            assertTrue(EngineReplay.noPrivateUse(text))
        }
        with(EngineReplay()) {
            type(u + EngineReplay.nineKeys("648"))
            backspace(3)
            expectPreedit("U")
            backspace()
            expectPreedit("")
            type(EngineReplay.nineKeys("64"))
            assertTrue("$candidates", "你" in candidates)
        }
        with(EngineReplay()) {
            type(u + "17")
            expectText("U17")
        }
        // chosen while typing: the first goes in, then the letter
        with(EngineReplay()) {
            type(EngineReplay.nineKeys("64426"))
            val first = candidates.first()
            type(u)
            expectText("${first}U")
        }
    }

    @Test
    @Uat("SP-86", "HK-49")
    fun hardwareShiftUStartsThePartsUnderCapsLockItIsTheApps() {
        for ((scheme, s) in listOf(ShuangpinScheme.ZIRANMA to EngineSettings.ZIRANMA, ShuangpinScheme.LUAN17 to EngineSettings.LUAN17)) {
            with(HostReplay(settings(EngineSettings(shuangpin = s)), im = InputMethodCatalog.SHUANGPIN)) {
                assertTrue(core.sendKey('U'.code, HostKeyStates.SHIFT))
                val shui = checkNotNull(scheme.encode(Syllables.id("shui")))
                (shui + shui + shui).forEach { hardware(it.code) }
                assertEquals("U shui shui shui", preedit)
                assertTrue("$s $page", "淼" in page)
            }
        }
        with(HostReplay(settings(EngineSettings(shuangpin = EngineSettings.LUAN17)), im = InputMethodCatalog.SHUANGPIN)) {
            core.sendKey('U'.code, HostKeyStates.CAPS_LOCK)
            pause()
            assertEquals("", preedit)
            expectText("U")
        }
    }

    // ---- phrases

    @Test
    @Uat("WD-36")
    fun aTablesCodeOnlyAPhraseHasTakesATap() = with(HostReplay(im = InputMethodCatalog.WUBI)) {
        UatEngines.phrases = "abb,1=张三\n"
        engines.reload()
        fun abb() {
            focus("")
            type("abb")
            assertEquals(listOf("张三"), candidates)
        }
        abb()
        space()
        expectText("")
        expectPreedit("")
        abb()
        type(",")
        assertTrue(text, "张三" !in text)
        abb()
        pick("张三")
        expectText("张三")
    }

    @Test
    @Uat("WD-72")
    fun luan17TypesAPhrasesKeyByTheInitialsOnItsKeys() {
        UatEngines.fresh()
        with(EngineReplay(settings(EngineSettings(shuangpin = EngineSettings.LUAN17)), im = InputMethodCatalog.SHUANGPIN)) {
            UatEngines.phrases = "dz,1=地址\nrq,1=我的日期\nzd,1=字典\nwd,2=文档\n"
            engines.reload()
            assertEquals("地址", typed("dz").first())
            // NR sends n, WZ w: their other initials are typed on them
            assertEquals("我的日期", typed("nq").first())
            assertEquals(listOf("字典", "文档"), typed("wd").take(2))
            assertTrue(typed("sj").none { Regex("""\d\d:\d\d""") in it })
        }
    }

    @Test
    @Uat("PR-17b")
    fun wubisDateBringsTheBuiltInDatesWithTheHabitsOff() = with(EngineReplay(settings(WUBI_SHOWN), im = InputMethodCatalog.WUBI)) {
        val date = Regex("""\d{4}-\d\d-\d\d""")
        UatEngines.phrases = "rq,1=我的日期\n"
        engines.reload()
        assertTrue(typed("jjad").let { it.first() == "日期" && it.none(date::matches) })
        engines.learning(im, LearningOp.UseHabits(false))
        assertTrue("$candidates", typed("jjad").let { it.first() == "日期" && it.any(date::matches) })
        engines.learning(im, LearningOp.UseHabits(true))
        assertTrue(typed("jjad").none(date::matches))
    }

    // ---- tables

    @Test
    @Uat("TBL-83")
    fun whatIsLearnedUnderACodeIsEachWubis() = with(EngineReplay(settings(WUBI_SHOWN), im = InputMethodCatalog.WUBI)) {
        fun version(v98: Boolean) {
            engines.settings = engines.settings.copy(wubi98 = v98)
        }
        version(true)
        val code = sequenceOf("fcu", "kkkk", "tf", "gk", "wf").first { typed(it).size > 1 }
        val fresh98 = candidates
        version(false)
        val fresh86 = typed(code)
        version(true)
        repeat(2) {
            typed(code)
            pickAt(candidates.indexOf(fresh98[1]))
        }
        assertEquals(fresh98[1], typed(code).first())
        version(false)
        assertEquals(fresh86, typed(code))
        learn(LearningOp.Block(0, fresh86[0]))
        assertTrue(fresh86[0] !in typed(code))
        version(true)
        assertEquals(fresh98.toSet(), typed(code).toSet())
        assertEquals(LearningResult.Done(), engines.learning(null, LearningOp.ResetTableOrder(InputMethodCatalog.WUBI)))
        assertEquals(fresh98, typed(code))
        version(false)
        assertTrue(fresh86[0] !in typed(code))
    }

    @Test
    @Uat("TBL-84")
    fun aWordRememberedIn98IsItsAlone() = with(HostReplay(settings(EngineSettings(wubi98 = true)), im = InputMethodCatalog.WUBI)) {
        type("igg ")
        type("ih ")
        type("je ")
        expectText("汪小明")
        remember(0)
        val word = remembered.single()
        assertEquals("汪小明", word.text)
        focus("")
        type(word.code)
        assertTrue("$candidates", "汪小明" in candidates)
        val menu = engines.learning(im, LearningOp.Menu(candidates.indexOf("汪小明"), "汪小明")) as LearningResult.Menu
        assertEquals(WordKind.MINE, menu.kind)
        engines.settings = engines.settings.copy(wubi98 = false)
        focus("")
        type(word.code)
        assertTrue("$candidates", "汪小明" !in candidates)
    }

    // ---- English

    @Test
    @Uat("EN-28")
    fun theNineKeysFirstAndAGlidesOthersCanBeBlocked() {
        with(EngineReplay(im = InputMethodCatalog.ENGLISH)) {
            fun the() = "843".forEach { key(EngineReplay.symOf(Keyboard.nineKey(it, upper = false))) }
            the()
            pause()
            expectFirst("the")
            assertTrue(learn(LearningOp.Block(0, "the")) is LearningResult.Done)
            focus("")
            the()
            pause()
            expectNotAmong("the")
        }
        with(EngineReplay(im = InputMethodCatalog.ENGLISH)) {
            glide("helo")
            expectText("hello ")
            val others = candidates - "help"
            learn(LearningOp.Block(candidates.indexOf("help"), "help"))
            assertEquals(others, candidates)
            // the word the glide put in is in the text: not one to block
            val menu = engines.learning(im, LearningOp.Menu(0, "hello"))
            assertTrue("$menu", menu !is LearningResult.Menu || MenuItem.BLOCK !in menu.items)
            pickAt(1)
            expectText("${others[1]} ")
        }
    }

    @Test
    @Uat("EN-32", "EN-33", "EN-34", "EN-35")
    fun anAddressTypedInAPlainFieldIsLeftAsTyped() {
        fun typed(block: HostReplay.() -> Unit) = HostReplay(im = InputMethodCatalog.ENGLISH).apply(block).text
        assertEquals("me@qq.com ", typed { type("me@qq.com ") })
        assertEquals("www.qq.com ", typed { type("www.qq.com ") })
        assertEquals(
            "me@help.co.uk ",
            typed {
                type("me@hel")
                pick("help")
                type(".co.uk ")
            },
        )
        assertEquals("me@qq.com hi. ", typed { type("me@qq.com hi.") })
    }

    // ---- blocked

    @Test
    @Uat("PY-114")
    fun aSentenceBlockedLeavesItsCharactersAndComesBackRestored() {
        val shuangpin = checkNotNull(ShuangpinScheme.ZIRANMA.encode(Syllables.id("a"))) + checkNotNull(ShuangpinScheme.ZIRANMA.encode(Syllables.id("zhi")))
        val keys = listOf(InputMethodCatalog.PINYIN to "azhi", InputMethodCatalog.SHUANGPIN to shuangpin)
        for ((im, azhi) in keys) with(EngineReplay(im = im)) {
            val made = "啊之"
            typed(azhi)
            expectAmong(made)
            assertTrue(learn(LearningOp.Block(candidates.indexOf(made), made)) is LearningResult.Done)
            assertTrue("$im $candidates", made !in typed(azhi))
            assertTrue(made.take(1) in candidates)
            val blocked = engines.userWords().filter { it.text == made }
            assertEquals("$blocked", 1, blocked.size)
            engines.removeWords(blocked)
            assertTrue(made in typed(azhi))
        }
    }

    @Test
    @Uat("PY-116")
    fun aCandidateHeldUnderTraditionalOutputIsBlockedAsTheEnginesWord() = with(HostReplay()) {
        toggle("chttrans")
        type("guojia")
        val at = page.indexOf("國家")
        val menu = engines.learning(im, LearningOp.Menu(at, "國家"), core::shownText) as LearningResult.Menu
        assertTrue("$menu", MenuItem.BLOCK in menu.items)
        val blocked = engines.learning(im, LearningOp.Block(at, menu.text), core::shownText) { event, index, text -> core.actOnCandidate(index, event, text) }
        assertTrue("$blocked", blocked is LearningResult.Done)
        backspace(6)
        type("guojia")
        assertTrue("$page", "國家" !in page)
        toggle("chttrans")
        backspace(6)
        type("guojia")
        assertTrue("$page", "国家" !in page)
    }

    // ---- written and looked up

    @Test
    @Uat("HW-46")
    fun aStrokeWhilePinyinIsTypedPutsItsFirstCandidateInThenIsWritten() = with(EngineReplay()) {
        type("ni")
        val first = candidates.first()
        write("人")
        expectText(first)
        expectPreedit("人")
        space()
        expectText(first + "人")
    }

    @Test
    @Uat("HW-51")
    fun aWrittenCharacterShowsAllItsReadingsOneLookedUpItsOwn() = with(EngineReplay()) {
        engines.settings = engines.settings.copy(candidateReading = ReadingStyle.PINYIN)
        write("行", "江")
        assertTrue(readingOf("行"), '/' in readingOf("行"))
        assertEquals("jiāng", readingOf("江"))
        assertTrue(Offer.PIN !in engines.offers(im, 1))
        pickAt(0)
        typed("xing")
        assertEquals("xíng", readingOf("行"))
        assertTrue(Offer.PIN in engines.offers(im, 1))
    }

    @Test
    @Uat("PY-120")
    fun enterPassedOnToTheAppDropsWhatWasCommittedBefore() {
        fun after(enter: Boolean) = with(EngineReplay()) {
            type("hen")
            pick("很")
            if (enter) enter()
            type("hao")
            candidates.take(8)
        }
        val fresh = with(EngineReplay()) { typed("hao").take(8) }
        assertEquals(fresh, after(enter = true))
        assertNotEquals(fresh, after(enter = false))
    }

    // ---- the field

    @Test
    @Uat("KB-60")
    fun anAppUnboundWithACodeTypedLeavesTheNextFieldsPanelEmpty() = with(HostReplay()) {
        type("nih")
        // a switch from recents unbinds the app before its field finishes
        core.deactivate(uid)
        core.activate(uid + 1)
        core.focus(false)
        core.focus(true)
        assertEquals("", preedit)
        assertEquals(emptyList<String>(), page)
        type("a")
        expectPreedit("a")
    }

    private companion object {
        // a full code waits to be seen, and a pick moves it up
        val WUBI_SHOWN = EngineSettings(tables = mapOf("Wubi" to TableSettings(autoSelect = false, orderByUse = true)))

        const val TYPING_DAYS = 31
        const val MINUTE = 60_000L
    }
}
