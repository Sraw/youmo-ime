/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard.canvas

import org.fcitx.fcitx5.android.scene.engine.MarkContent
import org.fcitx.fcitx5.android.scene.engine.MarkSettings
import org.fcitx.fcitx5.android.scene.engine.Texts
import org.fcitx.fcitx5.android.scene.engine.Input
import org.fcitx.fcitx5.android.scene.engine.Env
import org.fcitx.fcitx5.android.engine.rs.RustScenes
import org.fcitx.fcitx5.android.scene.SceneIconNames
import org.fcitx.fcitx5.android.engine.rs.TestScenes
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.view.View
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.double
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.SCREENSHOT_SDK
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.theme.BoardImages
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.data.theme.ThemeMakerTestdata
import org.fcitx.fcitx5.android.input.bar.BarIcons
import org.fcitx.fcitx5.android.input.bar.ToolbarButtonLooks
import org.fcitx.fcitx5.android.scene.Box
import org.fcitx.fcitx5.android.scene.Op
import org.fcitx.fcitx5.android.scene.Scene
import org.fcitx.fcitx5.android.scene.engine.FixedMeasurer
import org.fcitx.fcitx5.android.scene.engine.MenuCell
import org.fcitx.fcitx5.android.ui.main.settings.theme.VectorIconJson
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File
import kotlin.math.atan2
import kotlin.math.roundToInt
import kotlin.math.roundToLong

/**
 * Some of the library's shots (lib/keyboard-scene's facade/shots.json) drawn by [ScenePainter] on a canvas that
 * writes down what it draws: web/theme-maker/test/testdata/paint.txt, which the page's engine.test.mjs holds its
 * CanvasPainter to. What a canvas cannot say of itself (a blur's sigma, a band less its face, an icon) is written
 * as the op says it. The icons go to the page as generated/youmo-engine-icons.json, each shot's picture to
 * build/w1-pixel for web/theme-maker/test/pixel-smoke.mjs.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, sdk = [SCREENSHOT_SDK])
class EnginePaintTest {
    private val context = RuntimeEnvironment.getApplication()
    private val look = TestThemes.PixelLight.look

    @Test
    fun theLibrarysShotsAreDrawnAsWrittenDown() {
        val shots = readShots()
        val out = StringBuilder()
        val pixels = File(System.getProperty("enginePaint.out") ?: "build/w1-pixel").apply { mkdirs() }
        for ((name, pressed) in PAINTED) {
            val shot = shots[name.removePrefix(PRESSED_PREFIX)] ?: error("no shot $name in shots.json")
            val scene = scene(shot)
            val bitmap = Bitmap.createBitmap(scene.width.roundToInt(), scene.height.roundToInt(), Bitmap.Config.ARGB_8888)
            val canvas = RecordingCanvas(bitmap)
            val painter = ScenePainter(View(context), look, BoardImages.NONE, SceneFonts(look))
            val ops = scene.base + scene.slots.flatMap { it.ops } + scene.keys.flatMap { it.ops(it.id == pressed) }
            ops.forEach { op ->
                canvas.op = op
                painter.draw(canvas, listOf(op))
            }
            out.append("== ").append(name).append(' ').append(shot.name).append(" pressed=").append(pressed ?: "-").append('\n')
            canvas.lines.forEach { out.append(it).append('\n') }
            File(pixels, "$name.png").outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, PNG_QUALITY, it) }
        }
        ThemeMakerTestdata.check("paint.txt", out.toString())
    }

    @Test
    fun theIconsTheScenesNameAreThePages() {
        val json = SceneIcons.names.sorted().mapNotNull { name ->
            SceneIcons.of(name)?.let { id -> "\"$name\":" + VectorIconJson.of(context.resources.getResourceEntryName(id)) }
        }.joinToString(",\n", "{\n", "\n}")
        ThemeMakerTestdata.block("youmo-engine-icons", json)
    }

    // the icon page's groups by where a name is drawn, the bar's own image of a name whose key's differs, the menu key's ⌄
    // turned: `youmo-bar-icons`
    @Test
    @Uat("ST-131")
    fun theBarsIconsAreThePages() {
        fun list(names: List<String>) = names.distinct().joinToString(",", "[", "]") { "\"$it\"" }
        val groups = linkedMapOf(
            "return" to SceneIconNames.RETURN, "keys" to SceneIconNames.KEYS + SceneIconNames.SHORT_TEXT, "commands" to SceneIconNames.COMMANDS,
            "bar" to BarIcons.BAR.map { it.name }, "panel" to BarIcons.PANELS.map { it.name },
        )
        assertEquals(SceneIconNames.ALL, groups.values.flatten().toSet())
        val own = (BarIcons.BAR + BarIcons.PANELS).distinct().filter { ToolbarButtonLooks.drawable(it.fallback) != SceneIcons.of(it.name) }
        assertEquals(setOf("hide-keyboard", "choose-keyboard"), own.map { it.name }.toSet())
        val fallback = own.sortedBy { it.name }.joinToString(",\n", "{\n", "\n}") { i ->
            "\"${i.name}\":" + VectorIconJson.of(context.resources.getResourceEntryName(ToolbarButtonLooks.drawable(i.fallback)))
        }
        val json = "{\n\"groups\":" + groups.entries.joinToString(",\n", "{\n", "\n}") { (k, v) -> "\"$k\":" + list(v) } +
            ",\n\"toolbarFallback\":" + fallback +
            ",\n\"turned\":{\"${BarIcons.TOOLBAR_EXPAND.name}\":-90,\"${BarIcons.TOOLBAR_COLLAPSE.name}\":90}\n}"
        ThemeMakerTestdata.block("youmo-bar-icons", json)
    }

    private class Shot(val name: String, val board: String?, val theme: JsonObject, val env: JsonObject, val request: JsonObject?)

    private fun readShots(): Map<String, Shot> {
        val file = listOf("../lib/keyboard-scene", "lib/keyboard-scene").map { File(it, "src/commonTest/data/facade/shots.json") }.first { it.exists() }
        val root = Json.parseToJsonElement(file.readText()).jsonObject
        fun shot(o: JsonObject, popup: Boolean) = Shot(
            o.getValue("name").jsonPrimitive.content,
            if (popup) null else o.getValue("board").jsonPrimitive.content,
            o.getValue("theme").jsonObject,
            o.getValue("env").jsonObject,
            if (popup) o.getValue("request").jsonObject else null,
        )
        return (root.getValue("shots").jsonArray.map { shot(it.jsonObject, false) } + root.getValue("popups").jsonArray.map { shot(it.jsonObject, true) })
            .associateBy { it.name }
    }

    // as Rust's tests/common/shots.rs: the file, its fonts after its colours, its styles at its end
    private fun theme(t: JsonObject): org.fcitx.fcitx5.android.scene.theme.Theme {
        val dir = listOf("../lib/keyboard-scene", "lib/keyboard-scene").map { File(it, "src/commonTest/data") }.first { it.exists() }
        val text = File(dir, t.getValue("file").jsonPrimitive.content).readText()
        val styles = (t["styles"] as JsonArray?)?.map { it.jsonPrimitive.content }.orEmpty()
        val fonts = (t["fonts"] as JsonPrimitive?)?.content.orEmpty()
        val made = if (styles.isEmpty() && fonts.isEmpty()) {
            text
        } else {
            text.replace("</colors>", "</colors>$fonts").replace("</theme>", styles.joinToString("\n", postfix = "\n</theme>"))
        }
        return TestScenes.theme(made)
    }

    private fun scene(shot: Shot): Scene {
        val env = env(shot.env)
        val theme = theme(shot.theme).variant(env.dark)
        val b = RustScenes.popups(theme, env, FixedMeasurer)
        val r = shot.request ?: return requireNotNull(SceneLayouts.of(context, shot.board!!)).let { layout ->
            TestScenes.scene(theme, layout.texts, env)
        }
        fun ints(name: String) = r.getValue(name).jsonArray.map { it.jsonPrimitive.int }
        fun strings(name: String) = r.getValue(name).jsonArray.map { it.jsonPrimitive.content }
        return TestScenes.ok(when (r.getValue("kind").jsonPrimitive.content) {
            "preview" -> {
                val size = if (r["size"]?.jsonPrimitive?.content == "words") TestScenes.ok(b.previewWordsSize()).first else null
                b.preview(r.getValue("text").jsonPrimitive.content, r.getValue("keyWidth").jsonPrimitive.content.toDouble(), size)
            }
            "keys" -> {
                val labels = strings("labels")
                val keys = TestScenes.ok(b.popupKeys(labels, r.getValue("columns").jsonPrimitive.int, r.getValue("room").jsonPrimitive.content.toDouble()))
                b.popup(labels, r.getValue("rows").jsonArray.map { row -> row.jsonArray.map { it.jsonPrimitive.int } }, keys, r.getValue("selected").jsonPrimitive.int)
            }
            else -> {
                val cells = r.getValue("cells").jsonArray.map { c ->
                    val o = c.jsonObject
                    MenuCell(o.getValue("label").jsonPrimitive.content, (o["icon"] as JsonPrimitive?)?.content)
                }
                b.menu(cells, ints("order"), r.getValue("selected").jsonPrimitive.int, ints("disabled").toSet())
            }
        })
    }

    private fun words(of: JsonElement) = of.jsonObject.mapValues { it.value.jsonPrimitive.content }

    private fun texts(of: JsonObject) = of.entries.fold(Texts()) { t, (k, x) ->
        when (k) {
            "imeName" -> t.copy(imeName = x.jsonPrimitive.content)
            "comma" -> t.copy(comma = x.jsonPrimitive.content)
            "period" -> t.copy(period = x.jsonPrimitive.content)
            "returnLabel" -> t.copy(returnLabel = x.jsonPrimitive.content)
            "alts" -> t.copy(alts = words(x))
            "punctuation" -> t.copy(punctuation = words(x))
            "a11yGrouped" -> t.copy(a11yGrouped = x.jsonPrimitive.content)
            "a11ySpace" -> t.copy(a11ySpace = x.jsonPrimitive.content)
            else -> error("texts $k")
        }
    }

    // what the painted shots' environments say; more is an error, not drawn otherwise
    private fun env(of: JsonObject): Env {
        var env = Env(0.0, 0.0, 0.0)
        for ((name, v) in of) env = when (name) {
            "width" -> env.copy(width = v.jsonPrimitive.double)
            "height" -> env.copy(height = v.jsonPrimitive.double)
            "density" -> env.copy(density = v.jsonPrimitive.double)
            "floating" -> env.copy(floating = v.jsonPrimitive.double)
            "flat" -> env.copy(flat = v.jsonPrimitive.boolean)
            "dark" -> env.copy(dark = v.jsonPrimitive.boolean)
            "landscape" -> env.copy(landscape = v.jsonPrimitive.boolean)
            "compact" -> env.copy(compact = v.jsonPrimitive.boolean)
            "input" -> env.copy(input = v.jsonObject.entries.fold(Input()) { i, (k, x) -> when (k) { "ime" -> i.copy(ime = x.jsonPrimitive.content); "pad" -> i.copy(pad = x.jsonPrimitive.content); else -> error("input $k") } })
            "texts" -> env.copy(texts = texts(v.jsonObject))
            "marks" -> env.copy(marks = MarkSettings(shortcuts = v.jsonObject.also { check(it.keys == setOf("shortcuts")) }.getValue("shortcuts").jsonObject.mapValues { (_, m) ->
                val (kind, text) = words(m).entries.singleOrNull() ?: return@mapValues MarkContent.Empty
                if (kind == "icon") MarkContent.Icon(text) else MarkContent.Symbol(text)
            }))
            else -> error("env $name")
        }
        return env
    }

    /** A line per thing drawn, device pixels to one decimal, colours `#aarrggbb`; what a canvas cannot tell is taken from [op]. */
    private class RecordingCanvas(bitmap: Bitmap) : Canvas(bitmap) {
        val lines = ArrayList<String>()

        /** An icon's line written as it is set, where the app has the icon (ScenePainter draws none else). */
        var op: Op? = null
            set(value) {
                field = value
                if (value is Op.Icon && SceneIcons.of(value.name) != null) lines += "icon ${value.name} ${iconBox(value.box)} ${color(value.tint.value)}"
            }

        private val clipped = ArrayList<Boolean>()
        private val bounds = RectF()
        private val m = Matrix()

        override fun save(): Int {
            clipped += false
            return super.save()
        }

        override fun restore() {
            if (clipped.removeLastOrNull() == true && !quiet()) lines += "unclip"
            super.restore()
        }

        override fun clipPath(path: Path): Boolean {
            if (!quiet()) {
                lines += "clip ${box(path)}"
                if (clipped.isNotEmpty()) clipped[clipped.size - 1] = true
            }
            return super.clipPath(path)
        }

        override fun drawPath(path: Path, paint: Paint) {
            super.drawPath(path, paint)
            if (quiet()) return
            val o = op
            lines += when {
                o is Op.Fill && o.less != null -> "fill ${box(o.shape.bounds)} ${color(paint.color)} less=${box(o.less!!.bounds)}"
                paint.shader != null -> "gradient ${box(path)}"
                paint.style == Paint.Style.STROKE -> "stroke ${box(path)} ${color(paint.color)} w=${n(paint.strokeWidth * scale())}"
                else -> "fill ${box(path)} ${color(paint.color)}" + blur(paint)
            }
        }

        override fun drawText(text: String, x: Float, y: Float, paint: Paint) {
            super.drawText(text, x, y, paint)
            if (quiet()) return
            @Suppress("DEPRECATION")
            getMatrix(m)
            val p = floatArrayOf(x, y)
            m.mapPoints(p)
            val v = FloatArray(MATRIX).also(m::getValues)
            val rotation = Math.toDegrees(atan2(v[Matrix.MSKEW_Y].toDouble(), v[Matrix.MSCALE_X].toDouble()))
            val stroke = if (paint.style == Paint.Style.FILL_AND_STROKE) " stroke=${n(paint.strokeWidth * scale())}" else ""
            lines += "text \"$text\" ${n(p[0])},${n(p[1])} w=${paint.typeface?.weight ?: NORMAL} s=${n(paint.textSize * scale())} " +
                "sx=${n2(paint.textScaleX.toDouble())} ls=${n2(paint.letterSpacing.toDouble())} ${color(paint.color)}$stroke${blur(paint)}" +
                (if (rotation.roundToInt() != 0) " rot=${rotation.roundToInt()}" else "")
        }

        private fun quiet(): Boolean = op is Op.Icon

        // a radius of none has no mask
        private fun blur(paint: Paint): String {
            if (paint.maskFilter == null) return ""
            val radius = when (val o = op) {
                is Op.Shadow -> o.blur
                is Op.InnerShadow -> o.blur
                is Op.Text -> o.shadow?.blur ?: 0.0
                else -> 0.0
            }
            return " blur=${n((SIGMA_SCALE * radius + SIGMA_BIAS) * scale())}"
        }

        private fun scale(): Float {
            @Suppress("DEPRECATION")
            getMatrix(m)
            return m.mapRadius(1f)
        }

        private fun box(path: Path): String {
            path.computeBounds(bounds, true)
            @Suppress("DEPRECATION")
            getMatrix(m)
            m.mapRect(bounds)
            return "${n(bounds.left)},${n(bounds.top)},${n(bounds.right)},${n(bounds.bottom)}"
        }

        private fun box(b: Box): String {
            bounds.set(b.left.toFloat(), b.top.toFloat(), b.right.toFloat(), b.bottom.toFloat())
            @Suppress("DEPRECATION")
            getMatrix(m)
            m.mapRect(bounds)
            return "${n(bounds.left)},${n(bounds.top)},${n(bounds.right)},${n(bounds.bottom)}"
        }

        // ScenePainter's: whole pixels from the box's corners, turned about its middle
        private fun iconBox(b: Box): String {
            val left = b.left.roundToInt()
            val top = b.top.roundToInt()
            val w = b.right.roundToInt() - left
            val h = b.bottom.roundToInt() - top
            val turn = Matrix().apply {
                @Suppress("DEPRECATION")
                getMatrix(this)
                preTranslate(left.toFloat(), top.toFloat())
                (op as Op.Icon).rotation.takeIf { it != 0.0 }?.let { preRotate(it.toFloat(), w / 2f, h / 2f) }
            }
            bounds.set(0f, 0f, w.toFloat(), h.toFloat())
            turn.mapRect(bounds)
            return "${n(bounds.left)},${n(bounds.top)},${n(bounds.right)},${n(bounds.bottom)}"
        }
    }

    private companion object {
        // the key held down in each (none: null); a name PRESSED_PREFIX + a shot's is that shot with it
        val PAINTED: List<Pair<String, String?>> = listOf(
            "qwerty-block" to null,
            "${PRESSED_PREFIX}qwerty-block" to "q",
            "qwerty-dark-flat" to null,
            "nine-block" to null,
            "zhuyin-block" to null,
            "number-block" to null,
            "qwerty-floating-landscape" to null,
            "qwerty-stroke-shadow" to null,
            "qwerty-letter-spacing" to null,
            "qwerty-fonts" to null,
            "qwerty-path" to null,
            "qwerty-inner-shadow" to null,
            "qwerty-depth" to null,
            "qwerty-cap" to null,
            "popup-preview-symbol-block" to null,
            "popup-preview-words-floating" to null,
            "popup-preview-bubble-block" to null,
            "popup-keys-selected-border-block" to null,
            "popup-menu-icons-block" to null,
            "popup-menu-words-flat" to null,
        )

        const val PRESSED_PREFIX = "pressed-"
        const val PNG_QUALITY = 100
        const val MATRIX = 9
        const val NORMAL = 400
        const val SIGMA_SCALE = 0.57735
        const val SIGMA_BIAS = 0.5
        const val TENTHS = 10.0
        const val HUNDREDTHS = 100.0

        /** To a tenth, as the page's test writes it: `-0.5`, `12.0`. */
        fun n(v: Float): String = n(v.toDouble())

        fun n(v: Double): String = fixed((v * TENTHS).roundToLong(), 1)

        fun n2(v: Double): String = fixed((v * HUNDREDTHS).roundToLong(), 2)

        private fun fixed(units: Long, places: Int): String {
            val sign = if (units < 0) "-" else ""
            val a = kotlin.math.abs(units).toString().padStart(places + 1, '0')
            return sign + a.dropLast(places) + "." + a.takeLast(places)
        }

        fun color(c: Int): String = "#%08x".format(c)
    }
}
