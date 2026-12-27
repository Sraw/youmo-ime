/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import java.io.File
import java.lang.management.ManagementFactory
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.atomic.AtomicInteger
import org.fcitx.fcitx5.android.engine.rs.ffi.SceneLayout
import org.fcitx.fcitx5.android.engine.rs.ffi.SceneMeasurer
import org.fcitx.fcitx5.android.engine.rs.ffi.SceneSize
import org.fcitx.fcitx5.android.engine.rs.ffi.SceneTheme
import org.fcitx.fcitx5.android.engine.rs.ffi.sceneBuild
import org.fcitx.fcitx5.android.scene.KeyNode
import org.fcitx.fcitx5.android.scene.KeyState
import org.fcitx.fcitx5.android.pack.TestPacks
import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.Scene
import org.fcitx.fcitx5.android.scene.SlotNode
import org.fcitx.fcitx5.android.scene.engine.Env
import org.fcitx.fcitx5.android.scene.engine.FixedMeasurer
import org.fcitx.fcitx5.android.scene.engine.Input
import org.fcitx.fcitx5.android.scene.engine.KeyStyleOver
import org.fcitx.fcitx5.android.scene.engine.LetterCase
import org.fcitx.fcitx5.android.scene.engine.MarkContent
import org.fcitx.fcitx5.android.scene.engine.MarkSettings
import org.fcitx.fcitx5.android.scene.engine.MenuCell
import org.fcitx.fcitx5.android.scene.engine.Shift
import org.fcitx.fcitx5.android.scene.engine.TextMeasurer
import org.fcitx.fcitx5.android.scene.engine.Texts
import org.fcitx.fcitx5.android.scene.keys.ScrollItem
import org.fcitx.fcitx5.android.scene.layout.Face
import org.fcitx.fcitx5.android.scene.layout.Key
import org.fcitx.fcitx5.android.scene.layout.KeyAttrs
import org.fcitx.fcitx5.android.scene.layout.Row
import org.fcitx.fcitx5.android.scene.layout.Text
import org.fcitx.fcitx5.android.scene.rules.KeyMarks
import org.fcitx.fcitx5.android.scene.rules.SplitKeyboard
import org.fcitx.fcitx5.android.scene.theme.Argb
import org.fcitx.fcitx5.android.scene.theme.SystemColors
import org.fcitx.fcitx5.android.scene.theme.Theme
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test

/** What the binding makes of the Rust scenes: every built-in theme × layout × env. The scenes themselves are the Rust crate's own snapshots'. */
class RustScenesTest {
    @get:Rule
    val t = Told()

    private val src = File(System.getProperty("scene.src"))

    private val themes: List<Theme> = File(src, "commonMain/themes").listFiles()!!.sorted().flatMap { f ->
        val read = TestScenes.theme(f.readText())
        read.variants.map { read.variant(it) }
    }

    private fun text(id: String) = File(src, "commonMain/layouts/$id.xml").readText()

    // the same instance each time, as the app keeps them
    private val layouts: Map<String, LayoutDrawn.Texts> = File(src, "commonMain/layouts").listFiles()!!.sorted().map { it.nameWithoutExtension }
        .filter { "<keyboard" in text(it) }.associateWith { id ->
            LayoutDrawn.Texts(text(id), Regex("<include src=\"([^\"]*)\"").findAll(text(id)).map { it.groupValues[1] }.associateWith(::text))
        }

    private val qwerty = layouts.getValue("qwerty")

    // flat beside the key style's own, as Android says both: told by that alone, Rust draws for iPhone and HarmonyOS
    private val rich = Env(
        1080.0, 760.0, 2.625, dark = true, flat = true, shift = Shift.Once, oneHanded = SplitKeyboard.Dock.LEFT,
        input = Input(ime = "shuangpin", scheme = "Ziranma", schemeTypes = setOf("a", "b"), field = "email", voice = true, composing = true),
        texts = Texts(imeName = "双拼", returnLabel = "发送", letterCase = LetterCase.Upper, alts = mapOf("a" to "\"á\"\\\n"), other = mapOf("x" to "y")),
        marks = MarkSettings(
            upAt = KeyMarks.At.Top, symbols = false,
            shortcuts = mapOf("fn/q:up" to MarkContent.Text("复制", "复", MarkContent.Icon("copy")), "fn/w:down" to MarkContent.Icon("paste"),
                "fn/e:up" to MarkContent.Symbol("@"), "fn/r:up" to MarkContent.Empty),
            user = setOf("fn/q:up"),
        ),
        states = mapOf("shift" to setOf(KeyState.Shifted, KeyState.On)),
        board = "qwerty", typed = setOf("im=pinyin", "x"), keyStyle = KeyStyleOver(KeyStyleOver.Level(4, 3), null, 6.5, flat = true),
        base = "k18", scrollItems = mapOf("emoji" to listOf(ScrollItem.Text("😀", asIs = true), ScrollItem.Command("back"))),
    )

    private val envs = listOf(
        Env(1080.0, 720.0, 2.625),
        Env(2400.0, 640.0, 2.75, landscape = true, shift = Shift.Lock),
        Env(1080.0, 720.0, 2.625, floating = 0.8, input = Input(ime = "table", table = "wubi86", roots = true)),
        Env(1600.0, 700.0, 2.0, split = true, flat = true, keyStyle = KeyStyleOver(null, KeyStyleOver.Level(2, 2), null)),
        rich.copy(typed = null, board = null, base = null),
    )

    private fun rust(t: Theme, l: LayoutDrawn.Texts, env: Env, m: TextMeasurer = FixedMeasurer) = RustScenes.build(t, l, env, m)

    // all of [of]'s answer, in a digest
    private fun told(what: String, of: Parsed<Any?>) {
        t += "$what " + if (of is Parsed.Ok) dump(of.value).let { "${it.length} ${TestPacks.sha256(it.toByteArray()).take(DIGITS)}" } else "refused"
    }

    @Test
    fun anEnvIsWrittenWhole() = (envs + rich).forEach { t += SceneEnvJson.write(it) }

    // a chat app's own label for its return key, cut inside an emoji
    @Test
    fun halfACharacterInAnAppsTextDrawsAll() {
        fun drawn(label: String) = rust(themes.first(), qwerty, envs.first().let { it.copy(texts = it.texts.copy(returnLabel = label)) })
        assertEquals(dump((drawn("发?") as Parsed.Ok).value), dump((drawn("发\uD83D") as Parsed.Ok).value))
    }

    @Test
    fun everyBuiltInScene() {
        var drawn = 0
        themes.forEachIndexed { i, theme ->
            for ((id, l) in layouts) envs.forEachIndexed { e, env ->
                val r = rust(theme, l, env)
                if (r is Parsed.Ok) drawn++
                told("$i $id $e", r)
            }
        }
        assertTrue("$drawn", drawn >= themes.size * layouts.size * envs.size / 2)
    }

    // SceneKeyCell's: one key, with what no layout file can say (a literal brace, a Float's many decimals)
    @Test
    fun aKeyCell() {
        val keys = TestScenes.layout(text("qwerty")).parts.filterIsInstance<Row>().flatMap { it.cells }.filterIsInstance<Key>().take(6).map { it.attrs } +
            KeyAttrs(label = Text.Literal("{^_^}"), kind = "letter", textSize = 19.2f.toDouble(), face = Face.None, margin = false, a11y = Text.Literal("{"))
        for (attrs in keys) {
            val r = RustScenes.cell(themes.first(), attrs, Env(160.0, 160.0, 2.625), FixedMeasurer)
            assertTrue("$attrs: $r", r is Parsed.Ok)
            told("cell", r)
        }
        assertEquals("{^_^}", (RustScenes.cell(themes.first(), keys.last(), Env(160.0, 160.0, 2.625), FixedMeasurer) as Parsed.Ok).value.keys.single().label)
    }

    // PopupScenes': a preview, a long press's keys and a menu, each asked as the app asks
    @Test
    fun everyBuiltInPopup() {
        val labels = listOf("a", "á", "à", "â", "ä", "ã", "å", "ā", "{")
        val cells = listOf(MenuCell("复制", "copy"), MenuCell("粘贴", null), MenuCell("全选很长很长的一项", "select_all"))
        for (theme in themes) for (env in envs) {
            val r = RustScenes.popups(theme, env, FixedMeasurer)
            told("preview", r.preview("a", 96.0))
            told("preview", r.preview("很长的预览", 96.0, 40.0))
            for (w in listOf("popup", "preview", "menu")) told("motion $w", r.popupMotion(w))
            told("words", r.previewWordsSize())
            told("padding", r.previewPadding())
            told("width", r.previewWidth("候选词", 42.0))
            val keys = r.popupKeys(labels, 5, 600.0)
            told("keys", keys)
            told("keys", r.popupKeys(labels, 3, null, 80.0, 100.0))
            val rows = listOf(listOf(5, 6, 7, 8), listOf(0, 1, 2, 3, 4))
            for (sel in listOf(-1, 0, 7)) told("popup $sel", r.popup(labels, rows, (keys as Parsed.Ok).value, sel))
            told("menu keys", r.menuKeys(cells))
            told("menu", r.menu(cells, listOf(2, 0, 1), 1, setOf(2)))
        }
    }

    @Test
    fun aMeasurerThatThrowsRefusesTheScene() {
        val broken = TextMeasurer { _, _, _, _ -> error("no font") }
        assertTrue(RustScenes.popups(themes.first(), envs.first(), broken).preview("a", 96.0) is Parsed.Failed)
        assertTrue(rust(themes.first(), qwerty, envs.first(), broken) is Parsed.Failed)
        // not latched: the next scene is made
        assertTrue(rust(themes.first(), qwerty, envs.first()) is Parsed.Ok)
    }

    // review 3: a library that does not load refuses every scene from then on, never a throw into the keyboard. Thrown as
    // the theme is handed over, before any measurer: the measurer's own LinkageError is not the library's (re-review 3)
    @Test
    fun aLibraryNotLoadedRefusesEveryScene() {
        val unlinked = object : AbstractMap<String, Argb>() {
            override val entries: Set<Map.Entry<String, Argb>> get() = throw UnsatisfiedLinkError("no youmo_engine_ffi")
        }
        val theme = themes.first().let { Theme(it.name, it.dark, it.version, it.colors, it.styles, it.fonts, it.icons, it.picture, systemColors = SystemColors(unlinked, unlinked), source = it.source) }
        try {
            assertTrue(rust(theme, qwerty, envs.first()) is Parsed.Failed)
            assertTrue(RustScenes.unloaded is UnsatisfiedLinkError)
            assertTrue(rust(themes.first(), qwerty, envs.first()) is Parsed.Failed)
            assertTrue(RustScenes.popups(themes.first(), envs.first(), FixedMeasurer).previewPadding() is Parsed.Failed)
        } finally {
            RustScenes.unloaded = null
        }
    }

    // re-review 3: a measurer's NoSuchMethodError fails that scene only
    @Test
    fun aMeasurersLinkageErrorIsNotTheLibrarys() {
        val missing = TextMeasurer { _, _, _, _ -> throw NoSuchMethodError("Paint.measureText") }
        try {
            assertTrue(rust(themes.first(), qwerty, envs.first(), missing) is Parsed.Failed)
            assertEquals(null, RustScenes.unloaded)
            assertTrue(rust(themes.first(), qwerty, envs.first()) is Parsed.Ok)
        } finally {
            RustScenes.unloaded = null
        }
    }

    // re-review 3: a popup answer of another kind or length throws as it is read (inside RustScenes' catch), never as used
    @Test
    fun popupAnswersOfAnotherKindOrLengthThrowAsRead() {
        fun numbers(vararg x: Double) = ByteBuffer.allocate(7 + 8 * x.size).order(ByteOrder.LITTLE_ENDIAN)
            .put(2).put(0).put(2).putInt(x.size).apply { x.forEach { putDouble(it) } }.array()
        val keys = { b: ByteArray -> SceneBytes.popupNumbers(b, { _, _, _, _, _ -> }, 3) { it[0] + it[1] + it[2] } }
        assertEquals(Parsed.Ok(6.0), keys(numbers(1.0, 2.0, 3.0)))
        assertTrue(runCatching { keys(numbers(1.0, 2.0)) }.isFailure)
        // a motion's None where numbers were asked, numbers where a scene was
        assertTrue(runCatching { keys(byteArrayOf(2, 0, 1, 0)) }.isFailure)
        assertTrue(runCatching { SceneBytes.popupScene(numbers(1.0)) { _, _, _, _, _ -> } }.isFailure)
        assertEquals(Parsed.Ok(null), SceneBytes.popupMotion(byteArrayOf(2, 0, 1, 0)) { _, _, _, _, _ -> })
    }

    @Test
    fun bytesMisreadThrowSoTheyAreCaught() {
        assertTrue(runCatching { SceneBytes.read(byteArrayOf(2, 0, 1)) { _, _, _, _, _ -> } }.isFailure)
        assertTrue(runCatching { SceneBytes.read(byteArrayOf(2, 7)) { _, _, _, _, _ -> } }.isFailure)
    }

    @Test
    fun aRefusedLayoutIsRefused() {
        val broken = LayoutDrawn.Texts(qwerty.layout.replace("</keyboard>", "<include src=\"none\"/></keyboard>"), emptyMap())
        assertTrue(rust(themes.first(), broken, envs.first()) is Parsed.Failed)
    }

    // SceneBytes names each field: one added to a node must be added there too, not left at its default
    @Test
    fun everyFieldIsNamed() {
        fun params(c: Class<*>) = c.constructors.filter { k -> k.parameterTypes.none { it.simpleName == "DefaultConstructorMarker" } }.maxOf { it.parameterCount }
        assertEquals(listOf(9, 29, 8), listOf(Scene::class.java, KeyNode::class.java, SlotNode::class.java).map(::params))
    }

    // the app's two paths the built-in themes do not take: a pack's files named by their directory, and the system's colours
    @Test
    fun aPackThemeAndSystemColours() {
        val dir = File("/data/user/0/x/files/theme/pack")
        val text = File(src, "commonMain/themes/pixel.xml").readText()
            .replaceFirst("<style ", "<picture src=\"bg.png\"><cut orientation=\"portrait\" file=\"bg-p.png\"/></picture>\n<font name=\"kai\" src=\"kai.ttf\"/>\n<style ")
            .replace(
                "</theme>",
                listOf(
                    "<style select=\"key\" fill=\"image(k.png, 4 4 4 4)\" font-han=\"kai\"/>",
                    "<style select=\"qwerty/q\" sticker=\"st-q.png\"/>",
                    "<style select=\"key:pressed\" effect=\"particles(star.png, 12, 24dp, 600ms)\"/>",
                    "<sounds><sound key=\"keys\" src=\"q.wav\"><key select=\"qwerty/q\" src=\"q.wav\"/></sound></sounds>",
                ).joinToString("\n", postfix = "\n</theme>"),
            )
        val read = TestScenes.theme(text).let { it.variant(it.variants.first()) }
        val drawn = read.withPaths { File(dir, it).path }
        val system = SystemColors(
            mapOf("primary" to Argb(0xff123456.toInt()), "surface-container" to Argb(0xff654321.toInt())),
            mapOf("primary" to Argb(0xffabcdef.toInt()), "surface-container" to Argb(0xff0f0f0f.toInt())),
        )
        val monet = File(src, "commonMain/themes/monet.xml").readText()
        val coloured = listOf(SystemColors.NONE, system).map { sc ->
            TestScenes.theme(monet, sc).let { read -> read.variants.map { read.variant(it) } }
        }
        for (env in envs) {
            val r = (RustScenes.build(drawn, qwerty, env, FixedMeasurer, pack = dir.path) as Parsed.Ok).value
            told("pack", Parsed.Ok(r))
            assertEquals("q.wav", r.keys.first { it.id == "q" }.ownSound?.let { File(it).name })
            assertTrue("the pack's files drawn", File(dir, "st-q.png").path in dump(r))
            for ((plain, theme) in coloured[0].zip(coloured[1])) {
                val rc = (rust(theme, qwerty, env) as Parsed.Ok).value
                told("system ${theme.dark}", Parsed.Ok(rc))
                assertTrue("the system's colours drawn", dump(rc) != dump((rust(plain, qwerty, env) as Parsed.Ok).value))
            }
        }
    }

    @Test
    fun bytesOfAnotherFormatOrLeftOverAreRefused() {
        val refused = byteArrayOf(2, 1, 0, 0, 0, 0)
        assertTrue(SceneBytes.read(refused) { _, _, _, _, _ -> } is Parsed.Failed)
        assertTrue(runCatching { SceneBytes.read(byteArrayOf(1, 1, 0, 0, 0, 0)) { _, _, _, _, _ -> } }.isFailure)
        assertTrue(runCatching { SceneBytes.read(refused + 0) { _, _, _, _, _ -> } }.isFailure)
    }

    /** Per scene through the binding: time, bytes allocated, the measurer's calls; `-Pscene.bench=true`. */
    @Test
    fun timed() {
        assumeTrue(System.getProperty("scene.bench") == "true")
        val bean = ManagementFactory.getThreadMXBean() as com.sun.management.ThreadMXBean
        val cases = themes.take(4).flatMap { theme -> layouts.values.map { theme to it } }
        val out = StringBuilder("round\tscenes\tms_per_scene\tbytes_per_scene\tmeasures_per_scene\n")
        // one measurer throughout, as the app keeps one a theme
        val calls = AtomicInteger()
        val m = TextMeasurer { text, font, weight, size -> calls.incrementAndGet(); FixedMeasurer.measure(text, font, weight, size) }
        repeat(ROUNDS) { round ->
            calls.set(0)
            val env = envs.first().copy(shift = if (round % 2 == 0) Shift.None else Shift.Once)
            val bytes = bean.getThreadAllocatedBytes(Thread.currentThread().id)
            val start = System.nanoTime()
            cases.forEach { (theme, l) -> rust(theme, l, env, m) }
            val ms = (System.nanoTime() - start) / 1e6 / cases.size
            val b = (bean.getThreadAllocatedBytes(Thread.currentThread().id) - bytes) / cases.size
            out.append("$round\t${cases.size}\t${"%.3f".format(ms)}\t$b\t${calls.get() / cases.size}\n")
        }
        // the binding's own share: the env's JSON, the call, the bytes read back; and the builds a measurer new to the
        // scene takes, each telling Rust the sizes it lacked
        val t0 = themes.first()
        val st = SceneTheme(t0.source!!, t0.dark, emptyMap(), emptyMap(), null)
        val sl = SceneLayout(qwerty.layout, emptyMap())
        val sm = SceneMeasurer()
        val e0 = SceneEnvJson.write(envs.first())
        var rounds = 0
        while (true) {
            rounds++
            val sizes = ArrayList<SceneSize>()
            val built = SceneBytes.read(sceneBuild(st, sl, e0, sm)) { text, font, weight, size, spacing ->
                val x = FixedMeasurer.measure(text, font, weight, size, spacing)
                sizes += SceneSize(text, font, weight, size, spacing, x.advance, x.ink.left, x.ink.top, x.ink.right, x.ink.bottom, x.top, x.bottom)
            }
            if (built != null) break
            sm.tell(sizes)
        }
        val n = 2000
        var json = 0L
        var call = 0L
        var read = 0L
        repeat(n) {
            val a = System.nanoTime()
            val j = SceneEnvJson.write(rich)
            val b = System.nanoTime()
            val bytes = sceneBuild(st, sl, e0, sm)
            val c = System.nanoTime()
            SceneBytes.read(bytes) { _, _, _, _, _ -> error("known") }
            val d = System.nanoTime()
            json += b - a
            call += c - b
            read += d - c
            check(j.isNotEmpty())
        }
        out.append("parts qwerty\tjson_us ${json / n / 1000}\tcall_us ${call / n / 1000}\tread_us ${read / n / 1000}\tcold_builds $rounds\n")
        // the texts one scene asks a measurer new to it for
        calls.set(0)
        rust(t0, qwerty, envs.first(), TextMeasurer { text, font, weight, size -> m.measure(text, font, weight, size) })
        out.append("cold qwerty\tmeasures ${calls.get()}\n")
        File("build/scene-bench.tsv").writeText(out.toString())
        println(out)
    }

    private companion object {
        const val ROUNDS = 8
        const val DIGITS = 16
    }
}
