/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.picker

import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.assertRows
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class PickerDataTest {

    /** A group with no tab would be dropped from the emoji panel whole, and nothing would say so. */
    @Test
    fun eachEmojiGroupHasATab() {
        val engine = File("../lib/engine-rs/core/src/phrase/emoji.rs").readText().substringAfter("GROUPS").substringAfter("[\"").substringBefore(']')
        assertEquals(engine.split(',').map { it.trim(' ', '"') }.toSet(), PickerData.EmojiCategories.keys)
    }

    @Test
    fun theEmojiFilesGroupsAreItsLinesOfAnAtSign() {
        val file = "# a header\n@smileys\t😀 ☺️\n@flags\t🏁\n@none\n哈哈\t😃 😄\tha ha\n"
        assertEquals(listOf("smileys" to listOf("😀", "☺️"), "flags" to listOf("🏁")), PickerData.emojiGroups(file))
        assertEquals(emptyList<Pair<String, List<String>>>(), PickerData.emojiGroups(""))
    }

    // kept by the category's id; one no longer listed, none
    @Test
    @Uat("PAN-29")
    fun everySymbolCategoryIsFoundAgainByItsId() {
        val categories = listOf(PickerData.RecentlyUsedCategory) + PickerData.Symbol.map { it.first }
        assertRows(
            categories.indices.map { i -> i to "${categories[i].id}: back to its own place" } +
                listOf(-1 to "gone (renamed, removed): none", -2 to "none kept (empty): none"),
            { it.second },
        ) { (i, _) ->
            val id = when (i) { -1 -> "gone"; -2 -> ""; else -> categories[i].id }
            assertEquals(i.takeIf { it >= 0 }, PickerWindow.categoryOf(categories, id))
        }
        assertEquals("ids are never empty nor shared", categories.size, categories.map { it.id }.filter { it.isNotEmpty() }.toSet().size)
    }

    // 英文 without the digits, with the English comma and full stop
    @Test
    @Uat("PAN-29")
    fun theEnglishTabHasNoDigitsButTheEnglishCommaAndFullStop() {
        val english = PickerData.Symbol.first { it.first.name == R.string.picker_ascii }.second.toList()
        assertRows(
            ("0123456789".map { it.toString() to false } + listOf("," to true, "." to true, "!" to true, "?" to true)),
            { (s, there) -> if (there) "$s: an English mark" else "$s: a digit, gone" },
        ) { (s, there) -> assertEquals(s, there, s in english) }
        assertEquals("no symbol twice", english.size, english.toSet().size)
    }

    @Test
    @Uat("PAN-61")
    fun theAddressTabHasWholePiecesThenMarksAllHalfWidth() {
        val ids = PickerData.Symbol.map { it.first.id }
        assertEquals("right after 英文", ids.indexOf("ascii") + 1, ids.indexOf("url"))
        val pieces = PickerData.Symbol.first { it.first.id == "url" }.second.toList()
        assertEquals(
            "www. https:// http:// .com .cn .com.cn .net .org .edu.cn .gov.cn .io .ai .app .dev .cc .top .me .tv .xyz .html " +
                "@qq.com @163.com @gmail.com @outlook.com / . : - _ ~ ? & = # % @ +",
            pieces.joinToString(" "),
        )
        assertTrue(pieces.all { p -> p.all { it in '!'..'~' } })
    }

    @Test
    @Uat("PAN-110")
    fun thePinyinTabHasAVowelsFourTonesToARow() {
        val pinyin = PickerData.Symbol.last()
        assertEquals("last, so that no tab moved", "pinyin", pinyin.first.id)
        val letters = pinyin.second.toList()
        assertEquals("āáǎà ōóǒò ēéěè īíǐì ūúǔù ǖǘǚǜ üêḿń ňǹ", letters.chunked(4).joinToString(" ") { it.joinToString("") })
        assertTrue("each one character, so ⌫ takes it whole", letters.all { it.length == 1 })
    }

    // three lists kept by hand: one added to on one platform alone fails here
    private fun assertSameElsewhere(lists: List<Pair<PickerData.Category, Array<String>>>, elsewhere: Map<String, Regex>) {
        val here = lists.map { (category, items) -> category.id.ifEmpty { category.label } to items.toList() }
        elsewhere.forEach { (path, line) ->
            val there = File(path).readLines().mapNotNull { line.find(it) }.map { m ->
                // each a string in double quotes, of escapes only \" and \\
                m.groupValues[1] to Regex(""""((?:[^"\\]|\\.)+)"""").findAll(m.groupValues[2])
                    .map { it.groupValues[1].replace(Regex("""\\(.)"""), "$1") }.toList()
            }
            assertEquals("$path: the categories", here.map { it.first }, there.map { it.first })
            here.zip(there).forEach { (a, b) -> assertEquals("$path: ${a.first}", a.second, b.second) }
        }
    }

    @Test
    @Uat("PAN-61")
    fun iosAndHarmonyHaveTheSameSymbols() {
        assertEquals(11, PickerData.Symbol.size)
        assertSameElsewhere(
            PickerData.Symbol,
            mapOf(
                "../ios/Keyboard/Symbols.swift" to Regex("""^ +SymbolCategory\(id: "(\w+)", name: "[^"]+", symbols: \[(.*)]\),?$"""),
                "../harmony/entry/src/main/ets/ime/Symbols.ets" to Regex("""^ +new SymbolCategory\('(\w+)', '[^']+', \[(.*)]\),?$"""),
            ),
        )
    }

    @Test
    fun iosAndHarmonyHaveTheSameEmoticons() {
        assertEquals(6, PickerData.Emoticon.size)
        assertSameElsewhere(
            PickerData.Emoticon,
            mapOf(
                "../ios/Keyboard/Panels/EmojiData.swift" to Regex("""^ +\("([^"]+)", \[(.*)]\),?$"""),
                "../harmony/entry/src/main/ets/ime/EmojiData.ets" to Regex("""^ +\["([^"]+)", \[(.*)]],?$"""),
            ),
        )
    }

    @Test
    fun iosAndHarmonyHaveTheSameEmojiTabs() {
        val drawn = mapOf(
            "../ios/Keyboard/Panels/EmojiData.swift" to Regex("""^ +EmojiCategory\(id: "(\w+)", name: "([^"]+)", icon: "([^"]+)"\),?$"""),
            "../harmony/entry/src/main/ets/ime/EmojiData.ets" to Regex("""^ +new EmojiCategory\('(\w+)', '([^']+)', '([^']+)'\),?$"""),
        ).map { (path, tab) -> File(path).readLines().mapNotNull { tab.find(it) }.map { it.groupValues.drop(1) } }
        assertEquals("the tabs", listOf(PickerData.RecentlyUsedCategory.id) + PickerData.EmojiCategories.keys, drawn[0].map { it[0] })
        assertEquals("the tabs' names and pictures", drawn[0], drawn[1])
    }
}
