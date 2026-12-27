/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.input.layout.LayoutThumbnail
import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.engine.Env
import org.fcitx.fcitx5.android.scene.keys.KeyboardVariant
import org.fcitx.fcitx5.android.scene.keys.NodeFacts
import org.fcitx.fcitx5.android.scene.layout.Fragment
import org.fcitx.fcitx5.android.scene.layout.KeyData
import org.fcitx.fcitx5.android.scene.layout.Layout
import org.fcitx.fcitx5.android.scene.layout.LayoutCheck
import org.fcitx.fcitx5.android.scene.layout.PackLayouts
import org.fcitx.fcitx5.android.scene.layout.PackSeparator
import org.fcitx.fcitx5.android.scene.look.Keys
import org.fcitx.fcitx5.android.scene.look.ThemeLookFile
import org.fcitx.fcitx5.android.scene.theme.BlankKeys
import org.fcitx.fcitx5.android.scene.theme.Meta
import org.fcitx.fcitx5.android.scene.theme.RasterIcon
import org.fcitx.fcitx5.android.scene.theme.SoundFile
import org.fcitx.fcitx5.android.scene.theme.SvgSubset
import org.fcitx.fcitx5.android.scene.theme.SystemColors
import org.fcitx.fcitx5.android.scene.theme.Theme

/** What [SceneFiles] was asked, or why there is no answer: nothing is thrown at whoever asks. */
sealed interface Answer<out T> {
    class Of<out T>(val value: T) : Answer<T>

    /** The code broke on this file (a panic, no memory, too large): [why] for the log, nothing a user can read. */
    class Broken(val why: String) : Answer<Nothing>

    /** The library did not load, whatever the file is. */
    data object NoLibrary : Answer<Nothing>

    fun orNull(): T? = (this as? Of)?.value
}

/** A layout with all the keyboard asks of it, read once. */
sealed interface LayoutDrawn {
    /** As it is drawn, or a refused one of the user's would be; null where it does not read. */
    val shown: Done?

    /** [layout] and [fragments] with their keys' data, [texts] the two as files again; the rest as the app's `SceneLayout` has them. */
    class Done(
        val layout: Layout,
        val fragments: Map<String, Fragment>,
        val base: String,
        val fallback: String,
        val nodes: List<Pair<String, NodeFacts>>,
        val form: KeyboardVariant.Form,
        val ignored: List<KeyData.Ignored>,
        /** The codes a table can be typed by, and what each built-in table lacks of them: a user's layout's alone. */
        val typed: String,
        val tables: Map<String, String>,
        val texts: Texts,
    ) : LayoutDrawn {
        override val shown: Done get() = this
    }

    class Texts(val layout: String, val fragments: Map<String, String>)

    /** [why] with [problems] for the log, [findings] for the user; [fallback] the board drawn in its place, where it says one. */
    class Not(
        val why: String,
        val problems: List<String>,
        val findings: List<LayoutCheck.Finding>,
        val fallback: String?,
        /** A user's that reads: its list shows and previews it all the same. A fragment it lacks is not in it. */
        val refused: Done?,
    ) : LayoutDrawn {
        override val shown: Done? get() = refused

        override fun toString(): String = "$why $problems $findings"
    }

    companion object {
        /** [Not.why] of a pack's file that is a fragment (files_door.rs's `A_FRAGMENT`). */
        const val A_FRAGMENT = "a fragment"
    }
}

/** An older theme's json. */
sealed interface LookRaised {
    /** [older]: than 3.0, so to be saved again. */
    class Done(val file: ThemeLookFile, val older: Boolean) : LookRaised

    data object NotJson : LookRaised

    /** A later app's, or none of ours. */
    class UnknownVersion(val version: String) : LookRaised

    class Not(val problems: List<String>) : LookRaised
}

/** theme.xml of a 3.0 look, and the name each of its files has there by its path. */
class LookXml(val xml: String, val fileNames: Map<String, String>)

/** A theme's text as a layout is checked over it. */
class ThemeSource(val text: String, val dark: Boolean, val system: SystemColors)

/**
 * Layout, theme and look files read by the Rust engine (files_door.rs). Any thread; no lock, and JNA is not waited for.
 * A file's text goes as it was read, its byte-order mark too.
 */
object SceneFiles {
    enum class From { PACK, OWN, APP }

    /** Whether the library loaded: the same for the process's life. */
    val loaded: Boolean get() = TouchLibrary.loaded

    fun layoutRead(text: String): Answer<Parsed<Layout>> = asked(LAYOUT_READ, { text(text) }) { parsed { layout() } }

    /** [theme]: told of the keys it leaves blank. */
    fun layoutCheck(text: String, appVersion: String, theme: ThemeSource? = null, strict: Boolean = true): Answer<LayoutCheck.Report> =
        asked(
            LAYOUT_CHECK,
            {
                text(text)
                text(appVersion)
                flag(strict)
                opt(theme) {
                    text(it.text)
                    flag(it.dark)
                    system(it.system)
                }
            },
        ) { report() }

    /** [id]'s file [text]; [pack]: a pack's other layout files' texts by their ids. */
    fun layoutDrawn(id: String, text: String, from: From, appVersion: String, pack: Map<String, String> = emptyMap()): Answer<LayoutDrawn> =
        asked(
            LAYOUT_DRAWN,
            {
                text(id)
                text(text)
                int(from.ordinal)
                text(appVersion)
                texts(pack)
            },
        ) { drawn() }

    /** Its rows' heights in [env]; null where it does not expand. */
    fun layoutRows(texts: LayoutDrawn.Texts, env: Env): Answer<List<Double>?> =
        asked(
            LAYOUT_ROWS,
            {
                text(texts.layout)
                texts(texts.fragments)
                text(SceneEnvJson.write(env))
            },
        ) { opt { list { number() } } }

    /** None where it is not drawn. */
    fun layoutCells(text: String): Answer<List<LayoutThumbnail.Cell>> = asked(LAYOUT_CELLS, { text(text) }) {
        fun side() = number().toFloat()
        list { LayoutThumbnail.Cell(side(), side(), side(), side(), LayoutThumbnail.kind(text())) }
    }

    @Suppress("LongParameterList")
    fun packConvert(
        theme: String,
        meta: Meta?,
        id: String,
        text: String,
        pack: Map<String, String>,
        appVersion: String,
        newId: String? = null,
    ): Answer<PackLayouts.Converted> = asked(
        PACK_CONVERT,
        {
            text(theme)
            opt(meta) { m -> listOf(m.author, m.version, m.license, m.minApp, m.preview).forEach(::textOpt) }
            text(id)
            text(text)
            texts(pack)
            text(appVersion)
            textOpt(newId)
        },
    ) { converted() }

    fun packSeparator(qwerty: String, pack: Map<String, String>): Answer<PackSeparator.Rewrite> =
        asked(
            PACK_SEPARATOR,
            {
                text(qwerty)
                texts(pack)
            },
        ) { if (flag()) PackSeparator.Rewrite.Done(text()) else PackSeparator.Rewrite.Kept(text()) }

    /** [appVersion]: a theme asking for a later app is refused; null, a build not told apart. */
    fun themeRead(text: String, system: SystemColors, appVersion: String?, maxStyles: Int): Answer<Parsed<Theme>> =
        asked(
            THEME_READ,
            {
                text(text)
                system(system)
                textOpt(appVersion)
                int(maxStyles)
            },
        ) { parsed { theme(system, text) } }

    /** Whether it is a later app's, and not only broken. */
    fun themeLater(text: String, appVersion: String?): Answer<Boolean> =
        asked(
            THEME_LATER,
            {
                text(text)
                textOpt(appVersion)
            },
        ) { flag() }

    /** The number of [themeBlank]'s rule: a theme judged by another is asked of again. */
    fun blankRule(): Answer<Int> = asked(BLANK_RULE, {}) { int() }

    /** The first required key it hides, on the app's boards and [pack]'s, or [BlankKeys.TOO_MANY]. */
    fun themeBlank(text: String, system: SystemColors, pack: Map<String, String>): Answer<List<BlankKeys.Blank>> =
        asked(
            THEME_BLANK,
            {
                text(text)
                system(system)
                texts(pack)
            },
        ) { list { blank() } }

    /** A 3.0 json, strictly. */
    fun lookRead(json: String, maxOverrides: Int = Keys.MAX_OVERRIDES): Answer<Parsed<ThemeLookFile>> =
        asked(
            LOOK_READ,
            {
                text(json)
                int(maxOverrides)
            },
        ) { parsed { look() } }

    /** Broken for an animated picture, which 3.0 has no word for. */
    fun lookXml(file: ThemeLookFile): Answer<LookXml> =
        asked(LOOK_XML, { look(file) }) { LookXml(text(), list { units() to units() }.toMap()) }

    /** 3.0's json. */
    fun lookSaved(file: ThemeLookFile): Answer<String> = asked(LOOK_SAVED, { look(file) }) { text() }

    /** A json of any version of ours as 3.0. */
    fun lookRaised(json: String): Answer<LookRaised> = asked(LOOK_RAISED, { text(json) }) { raised() }

    fun iconRead(svg: String): Answer<Parsed<SvgSubset.Icon>> = asked(ICON_READ, { text(svg) }) { parsed { icon() } }

    /** Null: neither a PNG nor a WebP. */
    fun rasterHeader(file: ByteArray): Answer<RasterIcon.Header?> =
        asked(RASTER_HEADER, {}, file) { opt { RasterIcon.Header(int(), int(), flag()) } }

    fun soundRead(name: String, file: ByteArray): Answer<Parsed<SoundFile.Info>> =
        asked(SOUND_READ, { text(name) }, file) { parsed { SoundFile.Info(SoundFile.Format.entries[tag()], int(), int(), int()) } }

    // no library is an answer of its own
    @Suppress("TooGenericExceptionCaught", "SwallowedException")
    private inline fun <T> asked(op: Int, args: FileOut.() -> Unit, file: ByteArray? = null, read: FileIn.() -> T): Answer<T> = try {
        if (!TouchLibrary.loaded) {
            Answer.NoLibrary
        } else {
            val answer = FileIn(ask(op, FileOut().apply(args).bytes(), file) ?: error("no answer"))
            answer.why()?.let { Answer.Broken(it) } ?: Answer.Of(answer.read())
        }
    } catch (e: LinkageError) {
        Answer.NoLibrary
    } catch (e: OutOfMemoryError) {
        Answer.Broken(e.toString())
    } catch (e: Exception) {
        Answer.Broken(e.toString())
    }

    @JvmStatic
    private external fun ask(op: Int, args: ByteArray, file: ByteArray?): ByteArray?

    private const val LAYOUT_READ = 0
    private const val LAYOUT_CHECK = 1
    private const val LAYOUT_DRAWN = 2
    private const val LAYOUT_ROWS = 3
    private const val LAYOUT_CELLS = 4
    private const val PACK_CONVERT = 5
    private const val PACK_SEPARATOR = 6
    private const val THEME_READ = 7
    private const val THEME_LATER = 8
    private const val THEME_BLANK = 9
    private const val LOOK_READ = 10
    private const val LOOK_XML = 11
    private const val LOOK_SAVED = 12
    private const val LOOK_RAISED = 13
    private const val ICON_READ = 14
    private const val RASTER_HEADER = 15
    private const val SOUND_READ = 16
    private const val BLANK_RULE = 17
}
