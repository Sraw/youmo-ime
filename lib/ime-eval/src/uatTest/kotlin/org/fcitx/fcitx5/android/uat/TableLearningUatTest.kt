/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

/** What a table learns as it is typed, and where it learns nothing. */
class TableLearningUatTest {
    @get:Rule
    val fileErrors = UserFileErrors()

    @Test
    @Uat("TBL-98")
    fun theFirstGoesByTheWordBeforeAndMovesAfterItAlone() = with(EngineReplay(im = InputMethodCatalog.WUBI)) {
        fun firstAfter(before: String, code: String): String {
            focus(before)
            type(code)
            return candidates.first()
        }
        assertEquals(listOf("去", "云", "了"), listOf(firstAfter("我要", "fcu"), firstAfter("蓝天白", "fcu"), firstAfter("", "b")))
        val elsewhere = firstAfter("你想", "fcu")
        repeat(2) {
            focus("我要")
            type("fcu")
            pick("云")
        }
        assertEquals("云", firstAfter("我要", "fcu"))
        assertEquals(elsewhere, firstAfter("你想", "fcu"))
    }

    @Test
    @Uat("TBL-99")
    fun aWordTypedApartIsSecondAtOnceThenFirst() = with(HostReplay(im = InputMethodCatalog.WUBI)) {
        // 王 gggg, 红 xa: 五笔 has 环绕 and 死刑缓期 under ggxa, not 王红
        fun typedApart(): List<String> {
            focus("")
            type("gggg xa ,")
            expectText("王红，")
            focus("")
            type("ggxa")
            return candidates
        }
        type("ggxa")
        assertFalse("$candidates", "王红" in candidates)
        assertEquals("after one", listOf("环绕", "王红"), typedApart().take(2))
        assertEquals("after two", listOf("环绕", "王红"), typedApart().take(2))
        assertEquals("after three", "王红", typedApart().first())
    }

    @Test
    @Uat("TBL-100")
    fun nothingTypedWhereLearningIsOffIsLearned() {
        fun knows(typed: HostReplay.() -> Unit) = with(HostReplay(im = InputMethodCatalog.WUBI)) {
            typed()
            focus("", EngineReplay.Field.TEXT)
            type("sbj")
            "李明" in page
        }
        assertRows(
            "the run ended in the incognito field" to { assertFalse(knows { focus("", EngineReplay.Field.NO_LEARNING); type("sb je ,") }) },
            "left unended for one that learns" to { assertFalse(knows { focus("", EngineReplay.Field.NO_LEARNING); type("sb je ") }) },
            "typed where it learns, left for the incognito field" to {
                assertTrue(knows { type("sb je "); focus("", EngineReplay.Field.NO_LEARNING) })
            },
        )
    }

    @Test
    @Uat("TBL-101")
    fun aWordDeletedIsNotLearnedBack() = with(HostReplay(im = InputMethodCatalog.WUBI)) {
        type("sb je ,")
        focus("")
        type("sbj")
        assertTrue(page.toString(), "李明" in page)
        assertTrue(engines.learning(im, LearningOp.Delete(candidates.indexOf("李明"), "李明")) is LearningResult.Done)
        repeat(3) {
            focus("")
            type("sb je ,")
        }
        focus("")
        type("sbj")
        assertFalse(page.toString(), "李明" in page)
    }

    @Test
    @Uat("TBL-102")
    fun clearingWhatWasLearnedClearsATablesOrderNotTheWords() = with(HostReplay(im = InputMethodCatalog.WUBI)) {
        type("sb je ,")
        repeat(2) {
            focus("")
            type("fghy")
            pick("寸")
        }
        focus("")
        type("fghy")
        assertEquals("寸", candidates.first())
        assertTrue(engines.learning(null, LearningOp.ClearLearned(false)) is LearningResult.Cleared)
        focus("")
        type("fghy")
        assertEquals(listOf("雨", "寸", "圷"), candidates.take(3))
        focus("")
        type("sbj")
        assertTrue(page.toString(), "李明" in page)
    }

    @Test
    @Uat("TBL-113")
    fun aWordTypedApartGoesByTheWordBeforeItsFirstCharacter() = with(HostReplay(im = InputMethodCatalog.WUBI)) {
        repeat(2) {
            focus("")
            type("trwu ")
            expectText("我们")
            type("yge fi ,")
            expectText("我们请示，")
        }
        repeat(2) {
            focus("")
            type("ygfi")
            pick("请求")
        }
        fun firstAfter(before: String): String {
            focus(before)
            type("ygfi")
            return candidates.first()
        }
        assertEquals(listOf("请求", "请求", "请示"), listOf("", "他们", "我们").map(::firstAfter))
    }

    @Test
    @Uat("TBL-114")
    fun aWordTypedByACodeAndByPinyinIsPutInAtItsFourthCode() = with(HostReplay(im = InputMethodCatalog.WUBI_PINYIN)) {
        type("sb")
        pick("李")
        type("ming")
        pick("明")
        type(",")
        focus("")
        type("sbj")
        assertTrue(page.toString(), "李明" in page)
        type("e")
        expectText("李明")
    }
}
