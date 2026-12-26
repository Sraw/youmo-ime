/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.os.SystemClock
import java.io.File
import java.time.Duration
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.rs.RustLetterBoard
import org.fcitx.fcitx5.android.engine.rs.RustSceneGroups
import org.fcitx.fcitx5.android.engine.runtime.TableBoard
import org.fcitx.fcitx5.android.engine.table.KeyLabels
import org.fcitx.fcitx5.android.engine.table.TableKeyboard
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneLayouts
import org.fcitx.fcitx5.android.scene.Box
import org.fcitx.fcitx5.android.scene.KeyNode
import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.Point
import org.fcitx.fcitx5.android.scene.Shape
import org.fcitx.fcitx5.android.scene.layout.LayoutReader
import org.fcitx.fcitx5.android.scene.layout.Letters
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.fcitx.fcitx5.android.ui.main.settings.PlaceholderStrings
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowSystemClock

/**
 * Every press of lib/engine-rs/parity/keys/letter-board.tsv through the app's door and keyboards: what the other platforms'
 * keys send is what these do. contract: written by lib/engine-rs/board/tests/letter_board.rs.
 */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class LetterBoardParityTest {

    @get:Rule
    val prefs = PrefsRule()

    private val rows = File(System.getProperty("parity.dir") ?: "../lib/engine-rs/parity", "keys/letter-board.tsv").readLines().map { it.split('\t') }

    @Test
    @Uat("TBL-462", "TBL-463")
    fun theSharedLetterBoardSendsWhatTheAppsKeyboardsDo() {
        val kinds = rows.groupBy { it[0] }
        assertEquals(setOf("group", "own", "run", "pick", "zhuyin", "typing", "table", "table-pick"), kinds.keys)
        for (row in rows) {
            val sent = when (row[0]) {
                "group" -> said(onGroups(row[1]).tapped(row[2], row[3]))
                "own" -> own.written.joinToString(",")
                "run" -> run(row[1], row[2])
                "pick" -> said((if (row[1] == "Own") onGroups("Own") else board(row[1])).picked(row[2].single(), row[3] == "s"))
                "zhuyin" -> said(board(row[1]).press(row[2], row[3], now = RustLetterBoard.Now(composing = row[4] == "c")))
                "typing" -> typing(row[1])
                "table" -> onTable(row[1], composing = row[3] == "c").tapped(row[2])
                else -> said(board(row[1]).picked(row[2].single()))
            }
            assertEquals(row.toString(), row.last(), sent)
        }
    }

    private val own = RustSceneGroups(read(LayoutReader.layout(File("../lib/keyboard-scene/src/commonTest/data/k17.xml").readText())), bottom())

    private val onGroups = HashMap<String, RustLetterBoard>()

    /** The board of the layout drawn, "Own" of one whose groups are its own. */
    private fun onGroups(board: String) = onGroups.getOrPut(board) {
        val drawn = if (board == "Own") own else SceneLayouts.builtIn(RuntimeEnvironment.getApplication(), if (board.endsWith("14")) "k14" else "k18")!!
            .let { RustSceneGroups(it.layout, it.fragments) }
        RustLetterBoard(if (board == "Own") ImKeyboards.Layout.PINYIN14 else KINDS.getValue(board), semicolon = board == "Shuangpin18", groups = drawn)
    }

    private fun bottom() = SceneLayouts.builtIn(RuntimeEnvironment.getApplication(), "k14")!!.fragments

    private fun <T> read(parsed: Parsed<T>): T = (parsed as Parsed.Ok).value

    private fun RustLetterBoard.tapped(group: String, at: String): RustLetterBoard.Sent? {
        val box = Box(0.0, 0.0, 1.0, 1.0)
        val node = KeyNode(
            "", 0, "", null, Shape.Rect(box), box, Shape.Rect(box), Point(0.0, 0.0), Point(0.0, 0.0), emptySet(), emptyMap(), "", emptyMap(),
            letters = Letters.of(group),
        )
        if (at == "-") return press(node)
        val (x, y) = at.split(' ').map(String::toFloat)
        return press(node, x, y)
    }

    private fun said(sent: RustLetterBoard.Sent?): String = said(sent?.action())

    private fun said(action: KeyAction?) = when (action) {
        null -> "-"
        is KeyAction.SymAction -> "U+%04X".format(if (action.sym.sym >= UNICODE) action.sym.sym - UNICODE else action.sym.sym)
        is KeyAction.HostKeyAction -> "U+%04X".format(action.act.single().code)
        is KeyAction.CommitAction -> "${action.text}<${action.replacing}"
        else -> action.toString()
    }

    private fun board(name: String): RustLetterBoard {
        val base = name.trimEnd(';').substringBefore('+').substringBefore('~')
        return RustLetterBoard(KINDS.getValue(base), semicolon = name.endsWith(";"), multiTapMillis = if (name.endsWith("+400")) 400 else 0)
    }

    private fun run(board: String, presses: String): String = presses.split(' ').joinToString(" ", transform = Run(board)::press)

    /** One row of presses on one board. */
    private inner class Run(board: String) {
        private val english = board.startsWith("EnglishNine")
        private val keys = board(board)
        private val marks = if (english) emptyMap() else mapOf("," to "，", "?" to "？")
        // drawn with the first of its long press
        private val drawn = if ('~' in board) listOf("～", "@", "……") else emptyList()

        fun press(press: String): String {
            val (key, rest) = press.split('@')
            val time = rest.takeWhile(Char::isDigit).toLong()
            if (key == "R") {
                keys.reset()
                return "R"
            }
            val sent = if (key.startsWith("=")) {
                keys.picked(key[1], 's' in rest)
            } else {
                keys.press(key, drawn.joinToString(""), now = RustLetterBoard.Now(time, 'c' in rest, marks, drawn, 'u' in rest, 's' in rest))
            }
            val started = english && sent != null && T9Keyboard.startsLetter(sent.action())
            val next = key.singleOrNull()?.let { keys.peek(it, time + 100) }?.let { "?$it" }.orEmpty()
            return said(sent) + (if (started) "*" else "") + next
        }
    }

    /** The rows with nothing composing and no word guessed, by the English keyboard itself: its Shift, and what its run keeps. */
    @Test
    fun englishsOwnKeyboardTypesTheRuns() {
        prefs.set(AppPrefs.getInstance().keyboard.t9EnglishTyping, T9EnglishTyping.MultiTap)
        val plain = rows.filter { r -> r[0] == "run" && r[1] == "EnglishNine" && r[2].split(' ').all { it.matches(Regex("[2-9]@[0-9]+u?")) } }
        assertTrue(plain.size >= 2)
        for (row in plain) {
            val sent = ArrayList<String>()
            val keyboard = T9Keyboard(PlaceholderStrings(RuntimeEnvironment.getApplication()), TestThemes.PixelLight, english = true, semicolon = false).apply {
                keyActionListener = KeyActionListener { action, _ -> if (action !is KeyAction.CapsAction) sent += said(action) }
                laidOut()
            }
            val start = SystemClock.uptimeMillis()
            var last = ""
            for (press in row[2].split(' ')) {
                val (key, rest) = press.split('@')
                ShadowSystemClock.advanceBy(Duration.ofMillis(start + rest.takeWhile(Char::isDigit).toLong() - SystemClock.uptimeMillis()))
                // a run keeps its case; Shift tapped within it would end it
                if ('u' in rest && key != last) keyboard.shownKeyWithId(R.id.button_caps)!!.click()
                keyboard.shownKeys().first { it.id == key }.click()
                last = key
            }
            assertEquals(row.toString(), row.last().split(' ').map { it.substringBefore('?').removeSuffix("*") }, sent)
            sent.clear()
            keyboard.shownKeys().first { it.id == "5" }.click()
            keyboard.shownKeyWithId(R.id.button_caps)!!.click()
            keyboard.shownKeys().first { it.id == "5" }.click()
            assertEquals(listOf("j<", "J<"), sent)
        }
    }

    /** 二笔's keyboards themselves, the engine having said its table reads the marks. */
    private inner class OnTable(val keyboard: BaseKeyboard) {
        private val sent = ArrayList<String>()

        init {
            keyboard.keyActionListener = KeyActionListener { action, _ -> sent += said(action) }
        }

        fun tapped(key: String): String {
            sent.clear()
            keyboard.shownKeys().first { it.id == key }.click()
            return sent.single()
        }
    }

    private val onTables = HashMap<Pair<String, Boolean>, OnTable>()

    private fun onTable(board: String, composing: Boolean) = onTables.getOrPut(board to composing) {
        EngineState.tableKeyboardState.value = TableKeyboard(InputMethodCatalog.ERBI, ";,.".toSet(), lookingUp = false, KeyLabels.NONE, null, board = TABLES.getValue(board).first)
        val keyboard = keyboardMakers({ PlaceholderStrings(RuntimeEnvironment.getApplication()) }, { TestThemes.PixelLight })
            .getValue(TABLES.getValue(board).second)(null)
        keyboard.onInputMethodUpdate(InputMethodEntry(InputMethodCatalog.ERBI, "二笔", "", "二", "zh_CN"))
        OnTable(keyboard.laidOut()).also { (keyboard as? T9Keyboard)?.show(T9State(composing = composing)) }
    }

    private fun typing(board: String): String {
        val context = PlaceholderStrings(RuntimeEnvironment.getApplication())
        val theme = TestThemes.PixelLight
        val keyboard: TypingKeys = when (board) {
            "Table18", "Table14", "TableNine" -> return typed(onTable(board, composing = false).keyboard as TypingKeys)
            "Pinyin14" -> GroupedKeyboard(context, theme).laidOut()
            "Pinyin18" -> GroupedKeyboard(context, theme, ImKeyboards.Layout.PINYIN18).laidOut()
            "Shuangpin14" -> GroupedKeyboard(context, theme, ImKeyboards.Layout.SHUANGPIN14).laidOut()
            "Shuangpin18" -> GroupedKeyboard(context, theme, ImKeyboards.Layout.SHUANGPIN18, semicolon = true).laidOut()
            "ZhuyinNine", "ZhuyinFull" -> ZhuyinKeyboard(context, theme, nine = board == "ZhuyinNine").laidOut()
            else -> T9Keyboard(context, theme, english = board == "EnglishNine", shuangpin = board == "ShuangpinNine", semicolon = false).laidOut()
        }
        return typed(keyboard)
    }

    private fun typed(keyboard: TypingKeys): String {
        return keyboard.typingKeys().map { "${it.key.id}=U+%04X".format(it.char.code) }.distinct().sorted().joinToString(" ")
    }

    private companion object {
        val TABLES = mapOf(
            "Table18" to (TableBoard.KEYS18 to GroupedKeyboard.NameTable18),
            "Table14" to (TableBoard.KEYS14 to GroupedKeyboard.NameTable14),
            "TableNine" to (TableBoard.NINE to T9Keyboard.TableName),
        )
        val KINDS = mapOf(
            "Pinyin14" to ImKeyboards.Layout.PINYIN14, "Pinyin18" to ImKeyboards.Layout.PINYIN18, "Shuangpin18" to ImKeyboards.Layout.SHUANGPIN18,
            "Shuangpin14" to ImKeyboards.Layout.SHUANGPIN14, "PinyinNine" to ImKeyboards.Layout.PINYIN_NINE, "ShuangpinNine" to ImKeyboards.Layout.SHUANGPIN_NINE,
            "EnglishNine" to ImKeyboards.Layout.ENGLISH_NINE, "ZhuyinNine" to ImKeyboards.Layout.ZHUYIN_NINE, "ZhuyinFull" to ImKeyboards.Layout.ZHUYIN_FULL,
            "Table18" to ImKeyboards.Layout.TABLE18, "Table14" to ImKeyboards.Layout.TABLE14, "TableNine" to ImKeyboards.Layout.TABLE_NINE,
        )
    }
}
