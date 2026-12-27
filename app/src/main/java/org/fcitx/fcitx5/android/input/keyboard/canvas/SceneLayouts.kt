/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard.canvas

import android.content.Context
import androidx.annotation.VisibleForTesting
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.layout.CustomKeyboards
import org.fcitx.fcitx5.android.data.theme.ThemePackLayouts
import org.fcitx.fcitx5.android.engine.rs.Answer
import org.fcitx.fcitx5.android.engine.rs.LayoutDrawn
import org.fcitx.fcitx5.android.engine.rs.SceneFiles
import org.fcitx.fcitx5.android.input.keyboard.KeyboardHeightCap
import org.fcitx.fcitx5.android.input.keyboard.TextKeyboard
import org.fcitx.fcitx5.android.input.theme.KeyNames
import org.fcitx.fcitx5.android.scene.engine.Env
import org.fcitx.fcitx5.android.scene.engine.MarkSettings
import org.fcitx.fcitx5.android.scene.engine.Texts
import org.fcitx.fcitx5.android.scene.keys.KeyboardVariant
import org.fcitx.fcitx5.android.scene.keys.NodeFacts
import org.fcitx.fcitx5.android.scene.layout.Fragment
import org.fcitx.fcitx5.android.scene.layout.Layout
import timber.log.Timber

/**
 * Where a keyboard's layout XML text is read from, by id (`qwerty`, `k14`, a fragment's `grouped-bottom`);
 * null for none. Ids are kept as they are: a theme's styles name them.
 */
interface LayoutSource {
    fun text(id: String): String?

    /** Each source its own, the same each time it is made: a changed pack is read again by its key alone. */
    val key: String

    /** [id]'s as the keyboard draws it, or why not; null where there is none. Asked of the engine once ([SceneLayouts] keeps it). */
    fun drawn(id: String): Answer<LayoutDrawn>? = text(id)?.let { SceneFiles.layoutDrawn(id, it, SceneFiles.From.APP, CustomKeyboards.appVersion) }
}

/**
 * lib/keyboard-scene's commonMain/layouts, copied by the build as raw resources (copySceneLayouts, `-`
 * made `_`), so Robolectric reads them too; a new one adds its line.
 */
class BuiltInLayouts(private val context: Context) : LayoutSource {
    override fun text(id: String): String? =
        RAW[id]?.let { res -> context.resources.openRawResource(res).use { it.readBytes().decodeToString() } }

    override val key: String get() = KEY

    companion object {
        const val KEY = "built-in"

        fun has(id: String): Boolean = id in RAW

        /** Fragments a keyboard includes, not read as a keyboard's layout. */
        val FRAGMENTS: Set<String> = setOf("grouped-bottom")

        // named, not looked up by name (Resources.getIdentifier): the build keeps what is used
        val RAW: Map<String, Int> = mapOf(
            "qwerty" to R.raw.scene_layout_qwerty,
            "k14" to R.raw.scene_layout_k14,
            "k18" to R.raw.scene_layout_k18,
            "luan17" to R.raw.scene_layout_luan17,
            "zhuyin" to R.raw.scene_layout_zhuyin,
            "zhuyin-nine" to R.raw.scene_layout_zhuyin_nine,
            "stroke" to R.raw.scene_layout_stroke,
            "grouped-bottom" to R.raw.scene_layout_grouped_bottom,
            "number" to R.raw.scene_layout_number,
            "nine" to R.raw.scene_layout_nine,
            "symbols" to R.raw.scene_layout_symbols,
            "emoji" to R.raw.scene_layout_emoji,
            "emoticon" to R.raw.scene_layout_emoticon,
            "emoji-search" to R.raw.scene_layout_emoji_search,
            "expanded-side" to R.raw.scene_layout_expanded_side,
            "expanded-bottom" to R.raw.scene_layout_expanded_bottom,
            "number-row" to R.raw.scene_layout_number_row,
            "wide-pad" to R.raw.scene_layout_wide_pad,
            "wide-columns" to R.raw.scene_layout_wide_columns,
        )
    }
}

/** [users]: a layout of the user's, not the app's or a pack's. */
class SceneLayout(val id: String, private val drawn: LayoutDrawn.Done, private val users: Boolean = false) {
    val layout: Layout get() = drawn.layout
    val fragments: Map<String, Fragment> get() = drawn.fragments

    /** What the engine is given again to build its scenes. */
    val texts: LayoutDrawn.Texts get() = drawn.texts

    /** The board whose marks, defaults and theme styles it has: its own id, or a user's layout's `based-on=`. */
    val base: String get() = drawn.base

    /**
     * The app's board drawn where it cannot be: a user's layout on another family's board falls back to its own
     * family's (a grouped layout on qwerty to k18); shape-bound defaults (corners, 18's L with its `:`) are its too.
     */
    val fallback: String get() = drawn.fallback

    val form: KeyboardVariant.Form get() = drawn.form

    /** In a user's layout a key of an app name is the app's key, whatever letters it writes. */
    val nodes: List<Pair<String, NodeFacts>> get() = drawn.nodes

    /** 按键字符和快捷键 has a tab of it: a board of keys all its own, or a layout of the user's an input method is typed on. */
    val tabbed: Boolean get() = id == KeyNames.STROKE || id == TextKeyboard.LUAN17 || own != null

    /** Such a layout's id. */
    val own: String? get() = id.takeIf { users && layout.family != NUMBER }

    /** The env's `base`: none for the app's. Read by SceneBoard and SceneKeyCell both. */
    val stylesOf: String? get() = base.takeIf { it != id }

    // the last asked, by its [placing]: typing asks the engine nothing
    @Volatile
    private var units: Pair<Env, Double>? = null

    /** Its rows in units of the tallest ([KeyboardHeightCap.rowUnits]). */
    fun rowUnits(env: Env): Double {
        val placing = env.placing()
        units?.takeIf { it.first == placing }?.let { return it.second }
        val heights = SceneFiles.layoutRows(texts, placing).orNull()
        return (heights?.let(KeyboardHeightCap::rowUnits) ?: KeyboardHeightCap.DEFAULT_ROWS).also { units = placing to it }
    }

    private companion object {
        const val NUMBER = "number"
    }
}

private val NO_TEXTS = Texts()
private val NO_MARKS = MarkSettings()

/** An env's facts, all a `when=` asks and so all a layout's rows come from (size, form, field, input method, typing, Shift), not what keys show. */
internal fun Env.placing(): Env = copy(texts = NO_TEXTS, marks = NO_MARKS, states = emptyMap())

/**
 * Kept by id and [stamp], so a replaced file is read anew. The file is not trusted: held to what it must be, refused
 * whole with the base drawn instead. What it does not write is its base's. The engine's answer is the one it was chosen by.
 */
class CustomLayoutSource(private val id: String, private val stamp: String) : LayoutSource {
    override fun text(id: String): String? = if (id == this.id) CustomKeyboards.text(id) else null

    override val key: String = "$PREFIX$id@$stamp"

    override fun drawn(id: String): Answer<LayoutDrawn>? = if (id == this.id) CustomKeyboards.drawn(id, stamp) else null

    companion object {
        /** [SceneLayouts] keeps them while a theme changes. */
        const val PREFIX = "custom:"
    }
}

/**
 * Each read once a process per source (main thread), failures too (logged once): [source]'s, else the
 * app's own. A layout that does not read draws nothing.
 */
object SceneLayouts {
    private sealed interface Read {
        class Ok(val layout: SceneLayout) : Read

        data object Unread : Read
    }

    private val read = HashMap<Pair<String, String>, Read>()

    private var current: String? = null

    /** Asked each time, so a theme change is followed. Set, those read are read again. */
    @VisibleForTesting
    var source: (Context) -> LayoutSource = ThemePackLayouts::current
        set(value) {
            field = value
            read.clear()
        }

    /** For a layout [source] lacks or cannot read: the app's own; a test's. */
    @VisibleForTesting
    var fallback: (Context) -> LayoutSource = ::BuiltInLayouts
        set(value) {
            field = value
            read.clear()
        }

    /** One step back to [fallback] (a source of the same key not read again); null where neither reads. */
    fun of(context: Context, id: String): SceneLayout? {
        val app = context.applicationContext ?: context
        val first = source(app)
        val back = fallback(app)
        // a pack left (re-imported, another in use): what was read of it dropped
        if (first.key != current) {
            current = first.key
            read.keys.removeAll { it.first != first.key && it.first != back.key && !it.first.startsWith(CustomLayoutSource.PREFIX) }
        }
        return readFrom(first, id) ?: readFrom(back, id)
    }

    /** What a keyboard that cannot take its source's layout draws instead (a grouping it cannot type). */
    fun builtIn(context: Context, id: String): SceneLayout? = fallback(context.applicationContext ?: context).let { readFrom(it, id) }

    /** Null where it does not read or is refused (logged): the keyboard draws its base then. An older stamp's dropped. */
    fun custom(id: String, stamp: String): SceneLayout? {
        val source = CustomLayoutSource(id, stamp)
        read.keys.removeAll { it.first.startsWith("${CustomLayoutSource.PREFIX}$id@") && it.first != source.key }
        return readFrom(source, id)
    }

    /** Else the user's layout [id] as its file is now ([custom]). */
    fun board(context: Context, id: String): SceneLayout? =
        of(context, id) ?: CustomKeyboards.choice(id)?.takeIf { it.drawn }?.let { custom(id, it.stamp) }

    /** The cache (main thread only) left alone: for checks off the main thread (a pack's import). */
    fun parseBuiltIn(context: Context, id: String): SceneLayout? = fallback(context.applicationContext ?: context).let { load(it, id) }

    internal val cached: Int get() = read.size

    /** Null: all of them. */
    fun invalidate(key: String? = null) {
        if (key == null) read.clear() else read.keys.removeAll { it.first == key }
    }

    private fun readFrom(source: LayoutSource, id: String): SceneLayout? =
        when (val r = read.getOrPut(source.key to id) { load(source, id)?.let(Read::Ok) ?: Read.Unread }) {
            is Read.Ok -> r.layout
            Read.Unread -> null
        }

    private fun load(source: LayoutSource, id: String): SceneLayout? {
        val answer = runCatching { source.drawn(id) }.onFailure { Timber.e(it, "scene layout %s unread", id) }.getOrNull() ?: return null
        val why = when (answer) {
            is Answer.Of -> when (val d = answer.value) {
                is LayoutDrawn.Done -> return SceneLayout(id, d, users = source is CustomLayoutSource)
                is LayoutDrawn.Not -> d.toString()
            }
            is Answer.Broken -> answer.why
            Answer.NoLibrary -> "the engine library is not loaded"
        }
        return null.also { Timber.e("scene layout %s of %s not taken: %s", id, source.key, why) }
    }
}
