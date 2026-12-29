/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.learn.control.MenuItem
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

/** 往后排 on the real data: pinyin, a glide, 五笔 86 and 98, strokes; each put past the first page, said in why, taken off. */
class DemoteUatTest {
    @get:Rule
    val fileErrors = UserFileErrors()

    // demotes the first candidate; it and where it went
    private fun EngineReplay.demoteFirst(): String {
        val a = candidates.first()
        assertTrue(learn(LearningOp.Demote(0, a)) is LearningResult.Done)
        // past the page, or last where there is no more than a page
        assertTrue("$a in ${candidates.take(PAGE)}", candidates.indexOf(a) >= minOf(PAGE, candidates.size - 1) && candidates.first() != a)
        return a
    }

    private fun EngineReplay.demotedSaid(text: String) =
        (learn(LearningOp.Menu(candidates.indexOf(text), text)) as LearningResult.Menu).why?.demoted == true

    @Test
    @Uat("PY-180", "PY-181")
    fun pinyinPutsAWordPastThePageTillPickedAndAPinWins() = with(EngineReplay()) {
        type("shi")
        val a = demoteFirst()
        assertTrue(demotedSaid(a))
        learn(LearningOp.Demote(candidates.indexOf(a), a, on = false))
        expectFirst(a)
        demoteFirst()
        backspace(3)
        type("shi")
        assertTrue(candidates.indexOf(a) >= PAGE)
        pick(a)
        expectText(a)
        type("shi")
        expectFirst(a)
        demoteFirst()
        learn(LearningOp.Pin(candidates.indexOf(a), a))
        expectFirst(a)
        assertTrue(!demotedSaid(a))
    }

    @Test
    @Uat("PY-182")
    fun aGlideIsDemotedUnderItsFullPinyin() = with(EngineReplay()) {
        glide("ni")
        val a = demoteFirst()
        backspace(2)
        type("ni")
        assertTrue("$a in ${candidates.take(PAGE)}", candidates.indexOf(a) >= PAGE)
    }

    @Test
    @Uat("TBL-86", "TBL-87")
    fun tablesAndStrokesDemoteTillPicked() {
        for ((im, s) in listOf(InputMethodCatalog.WUBI to EngineSettings(), InputMethodCatalog.WUBI to EngineSettings(wubi98 = true), InputMethodCatalog.STROKE to EngineSettings())) {
            with(EngineReplay(engines = settings(s), im = im)) {
                type(if (im == InputMethodCatalog.STROKE) "sz" else "aaaa")
                val a = demoteFirst()
                assertTrue(demotedSaid(a))
                pick(a)
                expectText(a)
                type(if (im == InputMethodCatalog.STROKE) "sz" else "aaaa")
                // the pick lifted it: back on the first page (strokes rank after the text before, now the pick)
                assertTrue("$im ${s.wubi98} ${candidates.take(PAGE)}", candidates.indexOf(a) in 0 until PAGE && !demotedSaid(a))
            }
        }
    }

    // each typed in an empty field: what was put in before is not the text before it
    private fun EngineReplay.afresh(codes: String): List<String> {
        focus("")
        return typed(codes)
    }

    private fun EngineReplay.offersDemoting() =
        MenuItem.DEMOTE in (learn(LearningOp.Menu(0, candidates.first())) as LearningResult.Menu).items

    @Test
    @Uat("TBL-86", "TBL-87")
    fun underThoseKeysAloneTheRestMovesUpAndAPickPutsItFirstAgain() {
        for ((im, keys, other) in listOf(Triple(InputMethodCatalog.WUBI, "aaaa", "aaa"), Triple(InputMethodCatalog.STROKE, "sz", "szh"))) {
            with(EngineReplay(im = im)) {
                val others = afresh(other).take(PAGE)
                val before = afresh(keys)
                val a = demoteFirst()
                val moved = afresh(keys)
                val rest = (before - a).take(minOf(PAGE, before.size - 1))
                assertEquals(im, rest, moved.take(rest.size))
                assertEquals("$im $other", others, afresh(other).take(PAGE))
                afresh(keys)
                space()
                expectText(rest.first())
                afresh(keys)
                pick(a)
                assertEquals("$im after the pick", a, afresh(keys).first())
            }
        }
    }

    @Test
    @Uat("TBL-86", "TBL-87")
    fun aWildcardOrALookupOffersNoDemoting() {
        for ((im, plain, without) in listOf(
            Triple(InputMethodCatalog.WUBI, "aaaa", listOf("wziy", "zni")),
            Triple(InputMethodCatalog.STROKE, "sz", listOf("s*hs")),
        )) {
            with(EngineReplay(im = im)) {
                afresh(plain)
                assertTrue("$im $plain", offersDemoting())
                for (keys in without) {
                    afresh(keys)
                    assertTrue("$im $keys: ${candidates.take(PAGE)}", !offersDemoting())
                }
            }
        }
    }

    private companion object {
        const val PAGE = 5
    }
}
