/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.perf

import android.content.Context
import android.util.Log
import android.view.ContextThemeWrapper
import android.view.View
import android.view.View.MeasureSpec
import android.view.ViewGroup
import android.widget.FrameLayout
import androidx.paging.PagingData
import androidx.recyclerview.widget.GridLayoutManager
import androidx.recyclerview.widget.RecyclerView
import androidx.test.platform.app.InstrumentationRegistry
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.daemon.HostDaemon
import org.fcitx.fcitx5.android.data.layout.CustomKeyboards
import org.fcitx.fcitx5.android.data.layout.CustomLayouts
import org.fcitx.fcitx5.android.data.theme.BuiltinPacks
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.data.theme.ThemePackFiles
import org.fcitx.fcitx5.android.input.candidates.SceneBar
import org.fcitx.fcitx5.android.input.candidates.expanded.GridPagingCandidateViewAdapter
import org.fcitx.fcitx5.android.input.candidates.expanded.SpanHelper
import org.fcitx.fcitx5.android.input.candidates.horizontal.CandidateRowLayoutManager
import org.fcitx.fcitx5.android.input.candidates.horizontal.HorizontalCandidateViewAdapter
import org.fcitx.fcitx5.android.input.keyboard.KeyboardArea
import org.fcitx.fcitx5.android.input.keyboard.canvas.BuiltInLayouts
import org.fcitx.fcitx5.android.input.keyboard.canvas.PopupScenes
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneKeyCell
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneLayouts
import org.fcitx.fcitx5.android.input.picker.EmojiPickerPolicy
import org.fcitx.fcitx5.android.input.picker.EmojiSearchUi
import org.fcitx.fcitx5.android.input.picker.PickerData
import org.fcitx.fcitx5.android.input.popup.PopupEntryUi
import org.fcitx.fcitx5.android.scene.layout.KeyAttrs
import org.fcitx.fcitx5.android.scene.layout.Text
import org.fcitx.fcitx5.android.ui.main.settings.KeyCaps
import org.junit.Assume.assumeNotNull
import org.junit.Test
import java.io.File

/**
 * What the interface's own work costs the main thread, a line a thing: `InterfaceCosts` in logcat, tab separated, name,
 * samples, median and p95 in ms, the largest. A recorder, not a check: skips without `-e costs 1`. What is done once a
 * process (the emoji, a user's layout) has one sample a run: `am instrument` it several times.
 */
class InterfaceCostsTest {

    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val app: Context = instrumentation.targetContext.applicationContext
    private val ctx = ContextThemeWrapper(app, R.style.Theme_InputViewTheme)
    private val theme get() = ThemeManager.activeTheme

    private fun told(name: String, ns: List<Long>, note: String = "") {
        val s = ns.sorted()
        fun at(p: Double) = s[((s.size - 1) * p).toInt()] / NS
        Log.i(TAG, "%s\t%d\t%.3f\t%.3f\t%.3f\t%s".format(name, s.size, at(0.5), at(0.95), s.last() / NS, note))
    }

    private fun <T> onMain(block: () -> T): T {
        var got: Result<T>? = null
        instrumentation.runOnMainSync { got = runCatching(block) }
        return got!!.getOrThrow()
    }

    private inline fun ns(block: () -> Unit): Long {
        val start = System.nanoTime()
        block()
        return System.nanoTime() - start
    }

    private fun lay(v: View, w: Int, h: Int) {
        v.measure(MeasureSpec.makeMeasureSpec(w, MeasureSpec.EXACTLY), MeasureSpec.makeMeasureSpec(h, MeasureSpec.EXACTLY))
        v.layout(0, 0, w, h)
    }

    @Test
    fun record() {
        assumeNotNull(InstrumentationRegistry.getArguments().getString("costs"))
        // first what only a new process shows
        customLayout()
        restoredLayouts()
        emoji()
        packs()
        host()
        for (width in listOf(1080, 2340)) candidates(width)
        caps()
        cells()
        bubbles()
        search()
        expanded(readings = false)
        expanded(readings = true)
        screens()
        Log.i(TAG, "done")
    }

    /** A backup's 20 layouts of 26 keys put back, off the main thread as a restore does: the process's first, then again. */
    private fun restoredLayouts() {
        val from = File(app.cacheDir, "costs-backup").apply { deleteRecursively(); mkdirs() }
        val to = File(app.cacheDir, "costs-restored")
        val text = BuiltInLayouts(app).text("qwerty")!!
        for (i in 1..RESTORED) File(from, "costs-$i.xml").writeText(text.replaceFirst("id=\"qwerty\"", "id=\"costs-$i\" based-on=\"qwerty\""))
        fun once(): Long {
            to.deleteRecursively()
            return ns { check(CustomLayouts.restore(from, to, null).isEmpty()) }
        }
        told("layouts.restore first", listOf(once()))
        told("layouts.restore", List(RESTORES) { once() })
        listOf(from, to).forEach { it.deleteRecursively() }
    }

    private fun customLayout() {
        val dir = File(app.cacheDir, "costs-layouts").apply { deleteRecursively(); mkdirs() }
        val text = BuiltInLayouts(app).text("qwerty")!!.replaceFirst("id=\"qwerty\"", "id=\"costs\" based-on=\"qwerty\"")
        File(dir, "costs.xml").writeText(text)
        val was = CustomKeyboards.dir
        CustomKeyboards.dir = { dir }
        onMain {
            var stamp = ""
            told("layout.choice", listOf(ns { stamp = CustomKeyboards.choice("costs")!!.also { check(it.drawn) }.stamp }))
            told("layout.scene", listOf(ns { checkNotNull(SceneLayouts.custom("costs", stamp)) }))
        }
        CustomKeyboards.dir = was
        dir.deleteRecursively()
    }

    private fun emoji() = onMain {
        val policy = EmojiPickerPolicy()
        var all = emptyList<Pair<PickerData.Category, Array<String>>>()
        told("emoji.read", listOf(ns { all = PickerData.Emoji }))
        var kept = 0
        told("emoji.filter first", listOf(ns { kept = all.sumOf { (_, e) -> e.count(policy::filter) } }), "$kept of ${all.sumOf { it.second.size }}")
        told("emoji.filter again", List(WARM) { ns { all.sumOf { (_, e) -> e.count(policy::filter) } } })
    }

    private fun packs() {
        val builtin = ThemePackFiles.folder(BuiltinPacks.dir(app)).listFiles()!!.filter { File(it, ThemePackFiles.THEME_XML).isFile }.sortedBy { it.name }
        for (n in listOf(20, 50, 100)) {
            val root = File(app.cacheDir, "costs-themes").apply { deleteRecursively() }
            repeat(n) { i ->
                val from = builtin[i % builtin.size]
                val to = File(ThemePackFiles.folder(root), "costs$i")
                from.copyRecursively(to)
                File(to, ".checked").delete()
                val xml = File(to, ThemePackFiles.THEME_XML)
                xml.writeText(xml.readText().replaceFirst(Regex("name=\"[^\"]*\""), "name=\"costs$i\""))
            }
            fun list() = ThemePackFiles.list(root, ThemeManager.BuiltinThemes)
            // each checked once, as an import does: what is timed is a listing of packs checked before
            check(onMain { list() }.isNotEmpty())
            val until = System.nanoTime() + CHECKED_WAIT_NS
            while (ThemePackFiles.folder(root).listFiles()!!.any { !File(it, ".checked").isFile } && System.nanoTime() < until) Thread.sleep(50)
            ThemePackFiles.forgetListings()
            onMain {
                told("packs.list $n first", listOf(ns { list() }))
                told("packs.list $n again", List(WARM) { ns { list() } })
            }
            root.deleteRecursively()
        }
        onMain { told("packs.refreshThemes", List(WARM) { ns { ThemeManager.refreshThemes() } }) }
    }

    private fun host() {
        val fcitx = HostDaemon.connect("costs")
        onMain {
            told("host.cached idle", List(HOST) { ns { fcitx.cached { inputMethodEntryCached } } })
        }
        // every background thread at work, as at a cold start
        val busy = CoroutineScope(Dispatchers.Default + Job())
        repeat(Runtime.getRuntime().availableProcessors() * 2) {
            busy.launch {
                while (isActive) {
                    val until = System.nanoTime() + BUSY_NS
                    while (System.nanoTime() < until) Unit
                    kotlinx.coroutines.yield()
                }
            }
        }
        onMain {
            told("host.cached busy", List(BUSY_ASKS) { ns { fcitx.cached { inputMethodEntryCached } } })
        }
        busy.cancel()
        HostDaemon.disconnect("costs")
    }

    private fun words(n: Int, at: Int, letters: Int = 1, read: Boolean = false) = List(n) { i ->
        val text = String(CharArray(letters) { l -> (0x4E00 + (at * n + i) * 7 + l * 1301).let { 0x4E00 + (it - 0x4E00) % 5000 }.toChar() })
        CandidateWord("", text, "", readings = if (read) List(letters) { "zhuang" } else emptyList())
    }

    private fun candidates(width: Int) = onMain {
        var made = 0
        val shown = object : HorizontalCandidateViewAdapter(theme, SceneBar.of(ctx, theme)) {
            override fun onCreateViewHolder(parent: ViewGroup, viewType: Int) = super.onCreateViewHolder(parent, viewType).also { made++ }
        }
        val bar = RecyclerView(ctx).apply {
            itemAnimator = null
            adapter = shown
            layoutManager = CandidateRowLayoutManager()
        }
        val room = FrameLayout(ctx).apply { addView(bar) }
        fun key(at: Int) = ns { shown.updateCandidates(words(20, at), 100); lay(room, width, 130) }
        repeat(KEYS_WARM) { key(it) }
        val before = made
        told("candidates $width", List(KEYS) { key(KEYS_WARM + it) }, "${bar.childCount} shown, ${(made - before).toDouble() / KEYS} made a key")
    }

    private fun caps() = onMain {
        val letters = ('a'..'z').map { "full/$it" }
        repeat(ROUNDS) { round ->
            val cells = letters.map { name -> SceneKeyCell(ctx, theme).apply { board = KeyCaps.board(ctx, name) } }
            told("caps.26 keys $round", listOf(ns { cells.forEach { lay(it, 120, 160); checkNotNull(it.scene) } }))
        }
    }

    private fun cells() = onMain {
        val e = PickerData.Emoji.flatMap { it.second.toList() }.take(CELLS)
        val cell = SceneKeyCell(ctx, theme, ownSize = true).also { lay(it, 150, 130) }
        fun scene(it: String) = ns {
            cell.attrs = KeyAttrs(label = Text.Literal(it), kind = "letter", textSize = 28.0, a11y = Text.Literal(it))
            checkNotNull(cell.scene)
        }
        told("cells.first seen", e.map(::scene))
        told("cells.seen before", e.map(::scene))
    }

    private fun bubbles() = onMain {
        val scenes = PopupScenes(FrameLayout(ctx).also { lay(it, 1080, 700) }, theme)
        val popup = PopupEntryUi(ctx, scenes)
        val letters = ('a'..'z').map { it.toString() }
        letters.forEach { popup.showScene(it, null, 108) }
        told("bubble", List(4) { letters }.flatten().map { ns { check(popup.showScene(it, null, 108)) } })
    }

    private fun search() = onMain {
        val ui = EmojiSearchUi(ctx, theme)
        lay(ui, 1080, 900)
        val e = PickerData.Emoji.flatMap { it.second.toList() }
        val policy = EmojiPickerPolicy()
        told("search.64 results", List(WARM) { i ->
            val found = e.drop(i * 13).take(64)
            ns { ui.show("x", found.filter(policy::filter).map(policy::transform)); lay(ui, 1080, 900) }
        })
    }

    private fun expanded(readings: Boolean) {
        val grid = onMain {
            object : GridPagingCandidateViewAdapter(theme) {}
        }
        val spans = onMain { GridLayoutManager(ctx, 6).let { m -> SpanHelper(grid, m).also { m.spanSizeLookup = it } } }
        for (n in listOf(48, 240, 480, 960)) {
            val job = CoroutineScope(Dispatchers.Main).launch { grid.submitData(PagingData.from(words(n, 0, letters = 2, read = readings))) }
            val until = System.nanoTime() + CHECKED_WAIT_NS
            while (onMain { grid.itemCount } != n && System.nanoTime() < until) Thread.sleep(5)
            check(onMain { grid.itemCount } == n)
            onMain {
                told("expanded.${if (readings) "read " else ""}$n", List(WARM) { ns { spans.invalidateSpanIndexCache(); spans.getSpanSize(n - 1) } })
            }
            job.cancel()
        }
    }

    private fun screens() = onMain { told("toolbar.screens", List(200) { ns { KeyboardArea.screens(ctx) } }) }

    private companion object {
        const val TAG = "InterfaceCosts"
        const val NS = 1e6
        const val WARM = 10
        const val ROUNDS = 4
        const val HOST = 2000
        const val BUSY_ASKS = 100
        const val BUSY_NS = 2_000_000L
        const val KEYS_WARM = 10
        const val KEYS = 100
        const val CELLS = 200
        const val CHECKED_WAIT_NS = 30_000_000_000L
        const val RESTORED = 20
        const val RESTORES = 5
    }
}
