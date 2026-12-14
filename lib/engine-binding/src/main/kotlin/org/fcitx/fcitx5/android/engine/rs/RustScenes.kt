/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.rs.ffi.CellAction
import org.fcitx.fcitx5.android.engine.rs.ffi.CellAttrs
import org.fcitx.fcitx5.android.engine.rs.ffi.CellText
import org.fcitx.fcitx5.android.engine.rs.ffi.PopupAsk
import org.fcitx.fcitx5.android.engine.rs.ffi.PopupCell
import org.fcitx.fcitx5.android.engine.rs.ffi.SceneLayout
import org.fcitx.fcitx5.android.engine.rs.ffi.SceneMeasurer
import org.fcitx.fcitx5.android.engine.rs.ffi.SceneSize
import org.fcitx.fcitx5.android.engine.rs.ffi.SceneTheme
import org.fcitx.fcitx5.android.engine.rs.ffi.sceneBuild
import org.fcitx.fcitx5.android.engine.rs.ffi.scenePanics
import org.fcitx.fcitx5.android.engine.rs.ffi.scenePopup
import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.Scene
import org.fcitx.fcitx5.android.scene.engine.Env
import org.fcitx.fcitx5.android.scene.engine.MenuCell
import org.fcitx.fcitx5.android.scene.engine.PopupKeys
import org.fcitx.fcitx5.android.scene.engine.PopupMotion
import org.fcitx.fcitx5.android.scene.engine.Popups
import org.fcitx.fcitx5.android.scene.engine.TextMeasurer
import org.fcitx.fcitx5.android.scene.layout.Fragment
import org.fcitx.fcitx5.android.scene.layout.KeyAttrs
import org.fcitx.fcitx5.android.scene.layout.Layout
import org.fcitx.fcitx5.android.scene.layout.LayoutWriter
import org.fcitx.fcitx5.android.scene.layout.Text
import org.fcitx.fcitx5.android.scene.theme.Theme
import org.fcitx.fcitx5.android.scene.theme.ThemeWriter

/**
 * The keyboard's scenes, built by the Rust scene engine (lib/engine-rs/scene): what `SceneBuilder.build` answers.
 * A theme and a layout are handed over once each (by instance: the app keeps its own) as their files' text; the text
 * sizes a build lacks are measured here and told to Rust, kept per measurer.
 */
object RustScenes {
    private const val KEPT_THEMES = 4
    private const val KEPT_LAYOUTS = 16
    private const val KEPT_MEASURERS = 4

    // a size that depends on another takes one build more: most boards take 2 on a new measurer, the emoji panel split
    // 10 (its labels shrunk a step at a time); after that the sizes are known
    private const val MAX_ROUNDS = 32

    // by the pack's theme too: the same theme handed over first without its pack would name its files wrongly
    private val themes = ArrayDeque<Pair<Pair<Theme, Theme?>, SceneTheme>>()
    private val layouts = ArrayDeque<Pair<Pair<Layout, Map<String, Fragment>>, SceneLayout>>()
    private val measurers = ArrayDeque<Pair<TextMeasurer, SceneMeasurer>>()

    /** [pack]: where [theme] is a pack's, the theme as read and its directory, by whose paths [theme] names its files. */
    fun build(
        theme: Theme,
        layout: Layout,
        fragments: Map<String, Fragment>,
        env: Env,
        measurer: TextMeasurer,
        pack: Pair<Theme, String>? = null,
    ): Parsed<Scene> =
        built(theme, pack, env, measurer) {
            kept(layouts, layout to fragments, KEPT_LAYOUTS) {
                SceneLayout(LayoutWriter.write(layout), fragments.mapValues { (_, f) -> LayoutWriter.write(f) })
            }
        }

    /** SceneKeyCell's one key of [attrs], made as it is: no file could say all a grid's cell may have. */
    fun cell(theme: Theme, attrs: KeyAttrs, env: Env, measurer: TextMeasurer, pack: Pair<Theme, String>? = null): Parsed<Scene> {
        if (attrs.width != null) return Parsed.Failed(0, "a cell's width is the cell's")
        // a grid makes dozens: freed now, not when the GC's cleaner gets to them
        var made: SceneLayout? = null
        return try {
            built(theme, pack, env, measurer) { cellLayout(attrs).also { made = it } }
        } finally {
            made?.close()
        }
    }

    private fun cellLayout(attrs: KeyAttrs) = SceneLayout.cell(
        CellAttrs(
            attrs.rows, attrs.label?.let(::cellText), attrs.alt?.let(::cellText), attrs.icon?.let(::cellText), attrs.kind, attrs.role,
            attrs.classes, attrs.textSize, attrs.compactTextScale, attrs.bold, attrs.face?.xml, attrs.margin,
            attrs.a11y?.let(::cellText), attrs.sound, attrs.badge?.let(::cellText), attrs.actions.map { (n, v) -> CellAction(n, v) },
            attrs.shortcut, attrs.mark, attrs.splitAfter,
        ),
    )

    private fun cellText(t: Text) = CellText(if (t is Text.Literal) t.text else t.toString(), t is Text.Binding)

    /** A popup's scenes and sizes, as `SceneBuilder(theme, env, measurer)`'s popup methods answer: one env, theme and measurer. */
    fun popups(theme: Theme, env: Env, measurer: TextMeasurer, pack: Pair<Theme, String>? = null): RustPopups =
        // no popup is of the board's size, and the view asking may not be laid out yet (EnvJson wants sizes above 0)
        RustPopups(theme, SceneEnvJson.write(env.copy(width = env.width.coerceAtLeast(1.0), height = env.height.coerceAtLeast(1.0))), env.density, measurer, pack)

    class RustPopups internal constructor(
        private val theme: Theme,
        private val env: String,
        private val density: Double,
        private val measurer: TextMeasurer,
        private val pack: Pair<Theme, String>?,
    ) {
        fun preview(text: String, keyWidth: Double, size: Double? = null): Parsed<Scene> =
            ask(PopupAsk.Preview(text, keyWidth, size), SceneBytes::popupScene)

        fun popupMotion(widget: String): Parsed<PopupMotion?> = ask(PopupAsk.Motion(widget), SceneBytes::popupMotion)

        fun previewWordsSize(): Parsed<Pair<Double, Double>> = numbers(PopupAsk.WordsSize, 2) { it[0] to it[1] }

        fun previewPadding(): Parsed<Double> = numbers(PopupAsk.Padding, 1) { it[0] }

        fun previewWidth(text: String, size: Double): Parsed<Double> = numbers(PopupAsk.PreviewWidth(text, size), 1) { it[0] }

        fun popupKeys(
            labels: List<String>,
            columns: Int,
            room: Double?,
            minWidth: Double = Popups.px(Popups.KEY_MIN_WIDTH_DP, density),
            height: Double = Popups.px(Popups.KEY_HEIGHT_DP, density),
        ): Parsed<PopupKeys> = numbers(PopupAsk.Keys(labels, columns, room, minWidth, height), 3) { PopupKeys(it[0], it[1], it[2]) }

        fun popup(labels: List<String>, rows: List<List<Int>>, keys: PopupKeys, selected: Int): Parsed<Scene> =
            ask(PopupAsk.Popup(labels, rows, keys.width, keys.height, keys.size, selected), SceneBytes::popupScene)

        fun menuKeys(cells: List<MenuCell>): Parsed<PopupKeys> =
            numbers(PopupAsk.MenuKeys(cells.map(::cell)), 3) { PopupKeys(it[0], it[1], it[2]) }

        fun menu(cells: List<MenuCell>, order: List<Int>, selected: Int, disabled: Set<Int> = emptySet()): Parsed<Scene> =
            ask(PopupAsk.Menu(cells.map(::cell), order, selected, disabled.toList()), SceneBytes::popupScene)

        private fun cell(c: MenuCell) = PopupCell(c.label, c.icon)

        // the answer's kind and length checked as it is read, inside answered's catch: a mismatch fails this call, not the
        // view using the value
        private fun <T> ask(a: PopupAsk, read: (ByteArray, (String, String, Int, Double, Double) -> Unit) -> Parsed<T>?): Parsed<T> =
            answered(theme, pack, measurer, { t, m -> scenePopup(t, env, m, a) }, read)

        private fun <T> numbers(a: PopupAsk, count: Int, of: (List<Double>) -> T): Parsed<T> =
            ask(a) { b, lacking -> SceneBytes.popupNumbers(b, lacking, count, of) }
    }

    // the layout made inside answered's catch: a library not loaded first fails there
    private inline fun built(theme: Theme, pack: Pair<Theme, String>?, env: Env, measurer: TextMeasurer, crossinline layout: () -> SceneLayout): Parsed<Scene> {
        val e = SceneEnvJson.write(env)
        var l: SceneLayout? = null
        return answered(theme, pack, measurer, { t, m -> sceneBuild(t, l ?: layout().also { l = it }, e, m) }, SceneBytes::read)
    }

    /** The scene calls Rust caught panicking so far (the debug provider's), 0 where the library is not loaded. */
    val panics: Int
        get() = if (unloaded != null) 0 else runCatching { scenePanics().toInt() }.getOrDefault(0)

    /** Latched as the library first fails to load (as the engine's `EngineUnavailable`): no scene, JNA not touched again. */
    @Volatile
    internal var unloaded: LinkageError? = null

    // the sizes a call lacks measured and told, then asked again. Nothing thrown reaches the keyboard drawing: a measurer
    // that throws, a Rust panic (InternalException) or bytes misread refuse the scene, as Kotlin's builder did
    @Suppress("TooGenericExceptionCaught")
    private fun <T> answered(
        theme: Theme,
        pack: Pair<Theme, String>?,
        measurer: TextMeasurer,
        call: (SceneTheme, SceneMeasurer) -> ByteArray,
        read: (ByteArray, (String, String, Int, Double, Double) -> Unit) -> Parsed<T>?,
    ): Parsed<T> {
        unloaded?.let { return Parsed.Failed(0, "the scene library is not loaded: $it") }
        return try {
            val t = try {
                kept(themes, theme to pack?.first, KEPT_THEMES) {
                    val read = pack?.first ?: theme
                    SceneTheme(ThemeWriter.write(read), read.dark, colors(read.systemColors.light), colors(read.systemColors.dark), pack?.second)
                }
            } catch (e: IllegalArgumentException) {
                // a theme the writer cannot say (one never read from a file)
                return Parsed.Failed(0, "the theme could not be handed over: ${e.message}")
            }
            val m = kept(measurers, measurer, KEPT_MEASURERS) { SceneMeasurer() }
            repeat(MAX_ROUNDS) {
                val sizes = ArrayList<SceneSize>()
                read(call(t, m)) { text, font, weight, size, spacing ->
                    val x = try {
                        measurer.measure(text, font, weight, size, spacing)
                    } catch (e: LinkageError) {
                        // the measurer's own (a font or Paint call missing on some device): this scene fails, the library is loaded
                        throw IllegalStateException("the measurer failed", e)
                    }
                    sizes += SceneSize(text, font, weight, size, spacing, x.advance, x.ink.left, x.ink.top, x.ink.right, x.ink.bottom, x.top, x.bottom)
                }?.let { return it }
                m.tell(sizes)
            }
            Parsed.Failed(0, "the scene's text sizes were not all known after $MAX_ROUNDS builds")
        } catch (e: LinkageError) {
            // the library's only (the measurer's are rethrown above): missing, the wrong ABI, JNA broken —
            // ExceptionInInitializerError first, NoClassDefFoundError after
            unloaded = e
            Parsed.Failed(0, "the scene library is not loaded: $e")
        } catch (e: Exception) {
            Parsed.Failed(0, "the scene could not be built: ${e.stackTraceToString()}")
        }
    }

    private fun colors(m: Map<String, org.fcitx.fcitx5.android.scene.theme.Argb>): Map<String, Int> = m.mapValues { it.value.value }

    // by instance: equal themes and layouts are compared whole otherwise, every scene
    private inline fun <K, V> kept(list: ArrayDeque<Pair<K, V>>, key: K, max: Int, make: () -> V): V = synchronized(list) {
        val i = list.indexOfFirst { same(it.first, key) }
        if (i >= 0) return list.removeAt(i).also { list.addLast(it) }.second
        val v = make()
        if (list.size >= max) list.removeFirst()
        list.addLast(key to v)
        v
    }

    private fun same(a: Any?, b: Any?): Boolean =
        if (a is Pair<*, *> && b is Pair<*, *>) a.first === b.first && a.second === b.second else a === b
}
