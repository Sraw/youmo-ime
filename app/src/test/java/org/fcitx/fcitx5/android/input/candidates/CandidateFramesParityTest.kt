/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.candidates

import android.text.Layout
import android.text.Spanned
import android.text.TextUtils
import android.view.View
import android.view.ViewGroup
import android.widget.TextView
import androidx.core.view.isVisible
import androidx.core.view.marginStart
import androidx.recyclerview.widget.GridLayoutManager
import androidx.recyclerview.widget.RecyclerView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.SCREENSHOT_SDK
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.handwriting.InkReading
import org.fcitx.fcitx5.android.engine.reading.ReadingStyle
import org.fcitx.fcitx5.android.engine.rs.RustBar
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.candidates.expanded.ExpandedCandidateLayout
import org.fcitx.fcitx5.android.input.candidates.expanded.GridPagingCandidateViewAdapter
import org.fcitx.fcitx5.android.input.candidates.horizontal.CandidateBarCount
import org.fcitx.fcitx5.android.input.handwriting.HandwritingRecognition
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneThemesRule
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File
import kotlin.random.Random

/**
 * Where the keyboard's views put the candidates, for the Rust bar's layout: parity/bar/candidate-frames.txt. Each case
 * is what the platform measured (a line of `bar`, `list`, `word`, `grid`), then where the views are (a line starting
 * with =), all in px. `-Pparity.record=true` writes it anew. contract: read by lib/engine-rs/replay/src/bar_frames.rs.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
// text is a little narrower or wider at minSdk 29
@Config(sdk = [SCREENSHOT_SDK], application = FcitxApplication::class)
class CandidateFramesParityTest {

    @get:Rule
    val prefs = PrefsRule()

    @get:Rule
    val themes = SceneThemesRule()

    // the app's recognizer is native, not on the JVM, and one that cannot load turns handwriting off
    private val reader = HandwritingRecognition.shared.reader.also {
        HandwritingRecognition.shared.reader = object : HandwritingRecognition.Reader {
            override val loadable = true
            override fun load() = Unit
            override fun read(strokes: List<FloatArray>): InkReading? = null
        }
    }

    @After
    fun putBack() {
        HandwritingRecognition.shared.reader = reader
        EngineState.candidateReadingState.value = ReadingStyle.OFF
    }

    private class Setup(
        val display: String,
        val textSp: Int = 20,
        val reading: ReadingStyle = ReadingStyle.OFF,
        val english: Boolean = false,
        val style: String? = null,
        val handwriting: Boolean = false,
        // at the bar's start, its end, or none
        val pet: Boolean? = null,
        val most: CandidateBarCount = CandidateBarCount.Auto,
    )

    private val random = Random(SEED)
    private val out = mutableListOf<String>()

    private fun <T> pick(from: List<T>): T = from[random.nextInt(from.size)]

    @Test
    fun theViewsAreWhereTheGoldenFileSays() {
        SETUPS.forEach(::frames)
        val file = File(System.getProperty("parity.dir") ?: "../lib/engine-rs/parity", "bar/candidate-frames.txt")
        if (System.getProperty("parity.record") == "true") {
            file.parentFile!!.mkdirs()
            file.writeText(out.joinToString("") { "$it\n" })
        }
        val golden = file.readLines()
        val at = (0 until maxOf(golden.size, out.size)).firstOrNull { golden.getOrNull(it) != out.getOrNull(it) }
        if (at != null) assertEquals("$file line ${at + 1}", golden.getOrNull(at), out.getOrNull(at))
    }

    private fun frames(s: Setup) {
        RuntimeEnvironment.setQualifiers(s.display)
        prefs.set(ThemeManager.prefs.candidateTextSize, s.textSp)
        prefs.set(ThemeManager.prefs.candidateBarCount, s.most)
        prefs.set(AppPrefs.getInstance().internal.handwritingOpen, s.handwriting)
        EngineState.candidateReadingState.value = s.reading
        if (s.style != null) themes.styled(s.style) else themes.real()
        KeyboardHarness(im = if (s.english) KeyboardHarness.ENGLISH else KeyboardHarness.PINYIN).use { h ->
            h.start()
            s.pet?.let { h.inputView.kawaiiBar.petRoom(it, PET_PX) }
            repeat(LISTS) { list(h, s) }
        }
    }

    private fun word(s: Setup, long: Boolean): CandidateWord {
        val text = when {
            s.english -> pick(ENGLISH)
            random.nextInt(8) == 0 -> pick(ODD)
            else -> {
                val from = random.nextInt(SENTENCE.length - LONGEST)
                SENTENCE.substring(from, from + if (long) random.nextInt(5, LONGEST) else random.nextInt(1, 5))
            }
        }
        val read = (s.reading != ReadingStyle.OFF || random.nextInt(4) == 0) && text.all { it in SENTENCE }
        val readings = if (read) text.map { pick(if (s.reading == ReadingStyle.ZHUYIN) ZHUYIN else PINYIN) } else emptyList()
        return CandidateWord("", text, if (random.nextInt(6) == 0) pick(COMMENTS) else "", random.nextBoolean(), readings)
    }

    private fun list(h: KeyboardHarness, s: Setup) {
        val longs = random.nextInt(4)
        val words = List(pick(listOf(1, 2, 3, 3, 4, 6, 10, 16, 70))) { word(s, long = random.nextInt(4) < longs) }.distinct()
        val rv = h.inputView.findViewById<RecyclerView>(R.id.candidate_view)
        val predicting = random.nextInt(3) == 0
        val lead = if (predicting && random.nextBoolean()) -1 else 0
        // as the bar reads it when the list comes, the × of the list before still there
        val slots = if (s.english) "${rv.width}" else "-"
        h.api.candidates = words.toTypedArray()
        h.emit(HostEvent.Candidates(words.size, words.take(BULK), predicting, lead))
        // the long ones are cut anew in a post where the bar was resized
        repeat(2) { h.relayout() }
        bar(h, s, rv, predicting)
        val theme = ThemeManager.activeTheme
        val look = SceneBar.of(rv.context, theme)
        out += line("list", words.size, lead, slots)
        val lines = words.take(BULK).mapIndexed { i, w ->
            // as the bar's own, uncut
            val ui = CandidateItemUi(rv.context, theme, look).apply { updateCandidate(w, i, lit = i == lead) }
            // cut, as the bar draws it: its start laid out alone, its readings' line over the start and not the whole word's
            val cut = CandidateItemUi(rv.context, theme, look)
            Line(w, SceneBar.label(look.labelStyle, i).length, (ui.root as ViewGroup).getChildAt(0) as TextView) { e ->
                val start = w.text.substring(0, e)
                cut.updateCandidate(w.copy(text = "$start…", readings = w.readings.take(start.codePointCount(0, e))), i, lit = i == lead)
                cut.drawnText
            }
        }
        lines.forEach { out += it.measured() }
        out += line("=row", (0 until rv.childCount).joinToString(" ") { i ->
            val cell = rv.getChildAt(i) as ViewGroup
            assertEquals(i, rv.getChildAdapterPosition(cell))
            assertEquals(rv.height, cell.height)
            val text = cell.getChildAt(0) as TextView
            "${cell.left},${cell.right},${text.left},${text.right},${lines[i].cutIn(text.text.toString())}"
        })
        val expand = h.inputView.findViewById<View>(R.id.expand_candidate_btn)
        assertEquals("⌄", rv.childCount < words.size, expand.isVisible)
        if (expand.isVisible) expanded(h, expand)
    }

    private fun bar(h: KeyboardHarness, s: Setup, rv: RecyclerView, predicting: Boolean) {
        val root = rv.parent as ViewGroup
        val look = SceneBar.of(rv.context, ThemeManager.activeTheme)
        val reach = h.inputView.kawaiiBar.endSlotPx + PET_PX
        val paint = (CandidateItemUi(rv.context, ThemeManager.activeTheme, look).root.getChildAt(0) as TextView).paint
        out += line(
            "bar", root.width, rv.resources.displayMetrics.density, s.textSp, s.reading, look.heightPercent,
            look.padding?.let { "${it.left},${it.right}" } ?: "-", look.gapDp, one(predicting), one(s.handwriting),
            if (s.pet == true) reach else 0, if (s.pet == false) reach else 0, paint.measureText("…"),
            // the lines before the cap kept as they were
            *listOfNotNull(s.most.count.takeIf { it > 0 }).toTypedArray(),
        )
        assertEquals(s.handwriting, root.findViewById<View>(R.id.candidate_handwriting_btn).isVisible)
        fun place(id: Int) = root.findViewById<View>(id).let { if (it.visibility == View.GONE) "-" else "${it.left},${it.right}" }
        assertEquals(rv.left, rv.marginStart)
        out += line("=room", root.height, "${rv.left},${rv.right}", place(R.id.drop_predictions_btn), place(R.id.candidate_handwriting_btn), place(R.id.expand_candidate_btn))
    }

    private fun expanded(h: KeyboardHarness, button: View) {
        h.tap(button)
        h.after(SETTLE_MS)
        h.relayout()
        val page = h.inputView.findViewById<ExpandedCandidateLayout>(R.id.expanded_candidate_view)
        val rv = page.recyclerView
        val grid = rv.layoutManager as GridLayoutManager
        assertTrue("the page's cells", rv.childCount > 0)
        val top = cells(rv, grid)
        rv.scrollToPosition(grid.itemCount - 1)
        repeat(2) { h.relayout() }
        val end = cells(rv, grid)
        val adapter = rv.adapter as GridPagingCandidateViewAdapter
        out += line("grid", page.width, rv.height, grid.spanCount, (0 until adapter.itemCount).joinToString(" ") { "${adapter.measureWidth(it)}" })
        out += line("=grid", rv.width, top, end)
        h.tap(button)
        h.after(SETTLE_MS)
        h.relayout()
    }

    /** The first and last whole in view, then each shown. */
    private fun cells(rv: RecyclerView, grid: GridLayoutManager) =
        (0 until rv.childCount).map(rv::getChildAt).sortedBy(rv::getChildAdapterPosition).joinToString(
            " ", "${grid.findFirstCompletelyVisibleItemPosition()},${grid.findLastCompletelyVisibleItemPosition()} ",
        ) { "${rv.getChildAdapterPosition(it)},${it.left},${it.top},${it.right},${it.bottom}" }

    /** A candidate's whole line as [view] has it: its label, word and comment. */
    private class Line(val word: CandidateWord, label: Int, val view: TextView, val cutAt: (Int) -> CharSequence) {
        private val whole = view.text as Spanned
        private val label = whole.subSequence(0, label)
        private val drawn = whole.subSequence(label, label + word.text.length)
        private val comment = whole.subSequence(label + word.text.length, whole.length)

        private fun width(s: CharSequence) = Layout.getDesiredWidth(s, view.paint)

        /** The whole, what is beside the word, and for a word that may be cut at each place: its start alone, the line then. */
        fun measured(): String {
            val text = word.text
            val ends = if (text.codePointCount(0, text.length) <= RustBar.NEVER_CUT) emptyList() else {
                (1 until text.length).filterNot { text[it].isLowSurrogate() && text[it - 1].isHighSurrogate() }
            }
            return line(
                "word", text, width(whole), width(TextUtils.concat(label, comment)), width(drawn),
                ends.joinToString(" ") { e ->
                    val shown = cutAt(e)
                    "$e:${width(shown.subSequence(label.length, label.length + e))}:${width(shown)}"
                },
            )
        }

        fun cutIn(shown: String): String {
            if (shown == whole.toString()) return "-"
            val cut = shown.length - label.length - comment.length - 1
            assertEquals("$label${word.text.take(cut)}…$comment", shown)
            return "$cut"
        }
    }

    private companion object {
        const val SEED = 41
        const val LISTS = 24
        // updateCandidatesBulk's
        const val BULK = 16
        const val PET_PX = 37
        const val SETTLE_MS = 500L
        const val LONGEST = 22

        fun line(vararg fields: Any) = fields.joinToString("\t")

        fun one(on: Boolean) = if (on) 1 else 0

        const val PHONE = "w393dp-h851dp-port-440dpi"
        const val SMALL = "w323dp-h640dp-port-320dpi"
        const val LARGE = "w412dp-h915dp-port-560dpi"
        const val ACROSS = "w851dp-h393dp-land-440dpi"
        const val NUMBERED = "<style select=\"candidate\" gap=\"4dp\" label-style=\"number\"/>"
        const val DOTTED = "<style select=\"candidate\" label-style=\"dot\" padding=\"0 14dp\" weight=\"700\"/>\n<style select=\"bar\" height=\"120%\"/>"
        const val LEFT = "<style select=\"candidate\" padding=\"0 3dp 0 9.5dp\" gap=\"2.5dp\"/>\n<style select=\"candidate:first\" weight=\"700\"/>"

        val SETUPS = listOf(
            Setup(PHONE),
            Setup(PHONE, reading = ReadingStyle.PINYIN),
            Setup(PHONE, reading = ReadingStyle.ZHUYIN, textSp = 24),
            Setup(PHONE, english = true),
            Setup(PHONE, style = NUMBERED),
            Setup(PHONE, style = DOTTED, pet = false),
            Setup(PHONE, handwriting = true, pet = true),
            Setup(SMALL, textSp = 14),
            Setup(SMALL, textSp = 28, reading = ReadingStyle.PINYIN, handwriting = true),
            Setup(SMALL, english = true, textSp = 28, style = LEFT),
            Setup(LARGE, textSp = 17, style = LEFT),
            Setup(LARGE, textSp = 21, handwriting = true, pet = false),
            Setup(ACROSS),
            Setup(ACROSS, textSp = 26, style = NUMBERED, pet = true),
            Setup(ACROSS, english = true),
            Setup(PHONE, most = CandidateBarCount.Four),
            Setup(SMALL, textSp = 14, most = CandidateBarCount.Six, reading = ReadingStyle.PINYIN),
            Setup(PHONE, english = true, most = CandidateBarCount.Four),
            Setup(ACROSS, most = CandidateBarCount.Eight, pet = true),
        )

        const val SENTENCE = "今天晚上我们一起去海边看星星然后吃烧烤明天早上再坐第一班火车回家休息两天不然老板又要打电话来催了真是没办法啊"
        val PINYIN = listOf("", "hǎo", "a", "zhuāng", "xíng/háng", "yī", "lè/yuè/yào…")
        val ZHUYIN = listOf("", "ㄏㄠˇ", "ㄧ", "˙ㄇㄚ", "ㄓㄨㄤ", "ㄒㄧㄥˊ/ㄏㄤˊ")
        val COMMENTS = listOf("注", "hao", "wqvb", "五笔 98")
        val ODD = listOf(
            "😀", "👨‍👩‍👧‍👦", "❤️", "🇨🇳🇯🇵🇰🇷🇺🇸🇫🇷🇩🇪🇮🇹🇪🇸", "哈哈哈哈👨‍👩‍👧‍👦👨‍👩‍👧‍👦👨‍👩‍👧‍👦好了好了好了好了", "，", "。", "ok", "https://example.org/a/long/path/of/words",
            "𠮷野家", "𠮷𠮷𠮷𠮷𠮷𠮷𠮷𠮷𠮷𠮷", "(╯°□°)╯︵ ┻━┻ (╯°□°)╯︵ ┻━┻", "iPhone手机壳", "ééééééééééééééééééééééééé",
        )
        val ENGLISH = listOf(
            "a", "I", "the", "then", "they'll", "keyboard", "something", "somewhere", "international", "internationalization", "don't", "we", "Wednesday",
            "incomprehensibilities", "supercalifragilisticexpialidocious", "pneumonoultramicroscopicsilicovolcanoconiosis", "on", "once", "😀", "WWWWWWWWWWWWWW",
        )
    }
}
