/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import java.io.File
import java.lang.reflect.Modifier
import java.util.zip.ZipInputStream
import kotlin.random.Random
import org.fcitx.fcitx5.android.input.layout.LayoutThumbnail
import org.fcitx.fcitx5.android.input.scene.SceneGroups
import org.fcitx.fcitx5.android.scene.Box
import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.engine.Env
import org.fcitx.fcitx5.android.scene.engine.Expand
import org.fcitx.fcitx5.android.scene.engine.FixedMeasurer
import org.fcitx.fcitx5.android.scene.engine.Input
import org.fcitx.fcitx5.android.scene.engine.SceneBuilder
import org.fcitx.fcitx5.android.scene.keys.DefaultMarks
import org.fcitx.fcitx5.android.scene.layout.Fragment
import org.fcitx.fcitx5.android.scene.layout.Include
import org.fcitx.fcitx5.android.scene.layout.KeyData
import org.fcitx.fcitx5.android.scene.layout.Layout
import org.fcitx.fcitx5.android.scene.layout.LayoutCheck
import org.fcitx.fcitx5.android.scene.layout.LayoutReader
import org.fcitx.fcitx5.android.scene.layout.LayoutWriter
import org.fcitx.fcitx5.android.scene.layout.PackLayouts
import org.fcitx.fcitx5.android.scene.layout.PackSeparator
import org.fcitx.fcitx5.android.scene.layout.TableKeys
import org.fcitx.fcitx5.android.scene.look.KeyKind
import org.fcitx.fcitx5.android.scene.look.LookTheme
import org.fcitx.fcitx5.android.scene.look.RandomLooks
import org.fcitx.fcitx5.android.scene.look.ThemeLookFile
import org.fcitx.fcitx5.android.scene.look.ThemeLookReader
import org.fcitx.fcitx5.android.scene.look.ThemeLookWriter
import org.fcitx.fcitx5.android.scene.theme.Argb
import org.fcitx.fcitx5.android.scene.theme.BlankKeys
import org.fcitx.fcitx5.android.scene.theme.Meta
import org.fcitx.fcitx5.android.scene.theme.RasterIcon
import org.fcitx.fcitx5.android.scene.theme.SoundFile
import org.fcitx.fcitx5.android.scene.theme.SvgSubset
import org.fcitx.fcitx5.android.scene.theme.SystemColors
import org.fcitx.fcitx5.android.scene.theme.Theme
import org.fcitx.fcitx5.android.scene.theme.ThemeReader

/** One question of [SceneFiles] beside Kotlin's own answer, both written out by [dump]. */
class DoorCase(val what: String, val input: String, val kotlin: String, val rust: String)

private const val BOM = "\uFEFF"

private inline fun door(what: String, input: String, kotlin: () -> Any?, rust: () -> Answer<Any?>): DoorCase {
    @Suppress("TooGenericExceptionCaught")
    val said = try {
        dump(kotlin())
    } catch (e: Exception) {
        "Kotlin threw $e"
    }
    val made = when (val a = rust()) {
        is Answer.Of -> dump(a.value)
        is Answer.Broken -> "broken: ${a.why}"
        Answer.NoLibrary -> "no library"
    }
    return DoorCase(what, input, said, made)
}

/** A value with all it holds, by its fields: most of the scene's classes are not data classes. */
fun dump(v: Any?): String = StringBuilder().apply { dumped(v) }.toString()

private fun StringBuilder.dumped(v: Any?) {
    when (v) {
        null, is Number, is Boolean, is Char -> append(v)
        is String -> append('"').append(v).append('"')
        is Enum<*> -> append(v.name)
        is ByteArray -> append(SamenessFolder.hash(v))
        is Map<*, *> -> v.entries.joinTo(this, ",\n", "{", "}") { "${dump(it.key)}: ${dump(it.value)}" }
        is Set<*> -> v.map(::dump).sorted().joinTo(this, ", ", "#{", "}")
        is Iterable<*> -> v.joinTo(this, ",\n", "[", "]") { dump(it) }
        is Pair<*, *> -> append(dump(v.first)).append(" to ").append(dump(v.second))
        else -> {
            append(v.javaClass.simpleName).append('(')
            for (f in fieldsOf(v.javaClass)) append(f.name).append('=').append(dump(f.get(v))).append(' ')
            append(')')
        }
    }
}

private val fields = HashMap<Class<*>, List<java.lang.reflect.Field>>()

private fun fieldsOf(c: Class<*>) = synchronized(fields) {
    fields.getOrPut(c) {
        c.declaredFields.filter {
            !Modifier.isStatic(it.modifiers) && !Lazy::class.java.isAssignableFrom(it.type) && !Function::class.java.isAssignableFrom(it.type)
        }.onEach { it.isAccessible = true }
    }
}

/** The layouts, themes, icons and sounds of the app, the web page, the tests and the themes shipped. */
object UserFiles {
    private val repo = File(System.getProperty("repo.dir")!!)
    private val scene = File(System.getProperty("scene.src")!!)

    private val packs: List<Map<String, ByteArray>> =
        listOf("app/src/main/res/raw", "web/theme-maker/test/testdata").flatMap { File(repo, it).listFiles().orEmpty().sorted() }
            .filter { it.name.endsWith(".theme") }.map(::unzipped)

    private fun unzipped(f: File): Map<String, ByteArray> = buildMap {
        ZipInputStream(f.inputStream()).use { zip -> generateSequence { zip.nextEntry }.filter { !it.isDirectory }.forEach { put(it.name, zip.readBytes()) } }
    }

    private fun texts(dir: File, vararg ends: String) =
        dir.walk().filter { f -> f.isFile && ends.any { f.name.endsWith(it) } }.sorted().map { it.readText() }.toList()

    val builtIn: Map<String, String> = File(scene, "commonMain/layouts").listFiles()!!.sorted().associate { it.nameWithoutExtension to it.readText() }

    val fragments = builtIn.filterKeys { it in PackLayouts.FRAGMENTS }

    val sources = LayoutCheck.Sources(builtIn - PackLayouts.FRAGMENTS, fragments)

    val layouts: List<String> = (builtIn - PackLayouts.FRAGMENTS).values +
        texts(File(scene, "commonTest/data"), "qwerty-060.xml", ".layout") +
        texts(File(repo, "uat/fixtures/layouts"), ".layout") + texts(File(repo, "web/theme-maker/examples/layouts"), ".layout") +
        packs.flatMap { p -> p.filterKeys { it.startsWith("layouts/") }.values.map { it.decodeToString() } }

    val themes: List<String> = texts(File(scene, "commonMain/themes"), ".xml") +
        texts(File(scene, "commonTest/data"), ".xml").filter { "<theme" in it } + texts(File(repo, "uat/fixtures/theme-sounds-icons"), "theme.xml") +
        packs.mapNotNull { it["theme.xml"]?.decodeToString() }

    private fun files(vararg ends: String): List<Pair<String, ByteArray>> =
        (File(repo, "uat/fixtures/theme-sounds-icons").walk().filter { it.isFile }.sorted().map { it.name to it.readBytes() } + packs.flatMap { it.toList() })
            .filter { f -> ends.any { f.first.endsWith(it) } }.toList()

    val icons = files(".svg")
    val pictures = files(".png", ".webp")
    val sounds = files(".ogg", ".wav", ".mp3")
}

/** An XML file with a few of its words another file's, its elements gone or twice, or its text cut. */
class XmlSpoiler(files: List<String>) {
    private val values: Map<String, List<String>> =
        files.flatMap { f -> ATTRIBUTE.findAll(f).map { it.groupValues[1] to it.groupValues[2] } }.groupBy({ it.first }, { it.second }).mapValues { it.value.distinct() }

    fun spoil(text: String, r: Random): String {
        var out = text
        repeat(r.nextInt(1, 3)) { out = once(out, r) }
        return out
    }

    private fun once(text: String, r: Random): String = when (r.nextInt(12)) {
        in 0..5 -> changed(text, ATTRIBUTE, r) { m -> "${m.groupValues[1]}=\"${value(m.groupValues[1], m.groupValues[2], r)}\"" }
        6 -> changed(text, ATTRIBUTE, r) { "" }
        // one it had not
        7 -> changed(text, ATTRIBUTE, r) { m -> values.entries.random(r).let { (name, of) -> "${m.value} $name=\"${of.random(r)}\"" } }
        8 -> changed(text, ELEMENT, r) { "" }
        9 -> changed(text, ELEMENT, r) { it.value + it.value }
        10 -> if (r.nextInt(6) == 0) text.take(r.nextInt(text.length)) else BOM + text
        else -> if (r.nextInt(3) == 0) text.replaceRange(r.nextInt(text.length), text.length, "") else text.replace('\n', ' ')
    }

    private fun value(name: String, was: String, r: Random): String = when (r.nextInt(8)) {
        0 -> ODD.random(r)
        1 -> was + values.getValue(name).random(r)
        2 -> was.replace(Regex("[0-9]+")) { r.nextInt(-3, 500).toString() }
        else -> values.getValue(name).random(r)
    }

    private fun changed(text: String, what: Regex, r: Random, to: (MatchResult) -> String): String {
        val m = what.findAll(text).toList().ifEmpty { return text }.random(r)
        return text.replaceRange(m.range, to(m))
    }

    private companion object {
        val ATTRIBUTE = Regex("([a-z][a-z0-9-]*)=\"([^\"]*)\"")
        val ELEMENT = Regex("<(key|row|style|meta|include|gap|slot|color|variant|item|path|icon|sound|defaults)\\b[^>]*/>")
        val ODD = listOf("", " ", "0", "-1", "1e9", "NaN", "\uD83D\uDE00", "a b", "{case:a}", "{", "&#55357;", "&amp;", "commit:\u200B", "99.0.0", "!table", "composing, table", "true", "系统", "#fff", "none", "mix(#000, \$key, 50%)")
    }
}

/** Layouts, the user's and the packs', asked every way a keyboard, its list and an import ask. */
object LayoutDoorSameness {
    private val spoiler = XmlSpoiler(UserFiles.layouts + UserFiles.fragments.values)
    private val VERSIONS = listOf("0.8.1", "0.6.0", "0.7.3", "99.0.0")
    private val BOARDS = UserFiles.builtIn.keys - PackLayouts.FRAGMENTS

    private fun bare(text: String) = text.removePrefix(BOM)

    private fun idOf(text: String) = (LayoutReader.layout(bare(text)) as? Parsed.Ok)?.value?.id

    private val app: Map<String, Pair<Layout, Map<String, Fragment>>> = BOARDS.associateWith { id ->
        val layout = (LayoutReader.layout(UserFiles.builtIn.getValue(id)) as Parsed.Ok).value
        layout to layout.parts.filterIsInstance<Include>().associate { it.src to UserFiles.sources.fragment(it.src)!! }
    }

    fun case(i: Int): List<DoorCase> {
        val r = Random(i)
        val whole = UserFiles.layouts[i % UserFiles.layouts.size]
        val text = if (i < UserFiles.layouts.size) whole else spoiler.spoil(whole, r)
        val version = VERSIONS.random(r)
        val pack = if (r.nextInt(3) > 0) emptyMap() else UserFiles.fragments.mapValues { spoiler.spoil(it.value, r) }
        val id = idOf(text) ?: "qwerty"
        val theme = UserFiles.themes.random(r).takeIf { r.nextInt(4) == 0 }?.let { ThemeSource(it, r.nextBoolean(), SystemColors.NONE) }
        val strict = r.nextBoolean()
        return listOf(
            door("read", text, { LayoutReader.layout(bare(text)) }) { SceneFiles.layoutRead(text) },
            door("check", text, { LayoutCheck.check(text, UserFiles.sources, version, theme?.let(::read), strict) }) {
                SceneFiles.layoutCheck(text, version, theme, strict)
            },
            door("own", text, { told(own(id, text, version)) }) { told(SceneFiles.layoutDrawn(id, text, SceneFiles.From.OWN, version)) },
            door("pack", text, { told(pack(id, text, pack)) }) { told(SceneFiles.layoutDrawn(id, text, SceneFiles.From.PACK, version, pack)) },
            // the packs write the boards a user picks too, which only their ids tell
            door("app", text, { told(app(id, text)) }) { told(SceneFiles.layoutDrawn(id, text, SceneFiles.From.APP, version)) },
            door("rows", text, { rows(text, env(Random(i))) }) {
                SceneFiles.layoutRows(LayoutDrawn.Texts(text, UserFiles.fragments), env(Random(i)))
            },
            door("cells", text, { cells(text).map(::rounded) }) { SceneFiles.layoutCells(text).map { all -> all.map(::rounded) } },
            convert(text, pack, version, r),
            separator(text, pack),
        )
    }

    private fun read(t: ThemeSource) = (ThemeReader.theme(t.text.removePrefix(BOM), t.system, maxStyles = Int.MAX_VALUE) as? Parsed.Ok)?.value?.variant(t.dark)

    // as SceneLayouts.load does
    private fun own(id: String, text: String, version: String): LayoutDrawn {
        val layout = (LayoutReader.layout(bare(text)) as? Parsed.Ok)?.value ?: return not()
        val instead = LayoutCheck.baseId(layout, UserFiles.sources)
        val findings = LayoutCheck.loaded(layout, UserFiles.sources, version)
        val whole = fragments(layout, emptyMap())
        val fragments = whole ?: layout.parts.filterIsInstance<Include>().mapNotNull { inc -> UserFiles.sources.fragment(inc.src)?.let { inc.src to it } }.toMap()
        val base = layout.basedOn ?: id
        val shape = instead ?: id
        val held = KeyData.of(id, layout, fragments, KeyData.Mode.Own, layout.basedOn, shape = shape)
        val nodes = DefaultMarks.ownNodes(held.layout, held.fragments, base) { app[it] }
        val typed = TableKeys.typed(held.layout, held.fragments)
        // what keyboards are chosen by was read of the layout as written
        check(typed == TableKeys.typed(layout, fragments))
        check(SceneGroups.of(layout, fragments) == SceneGroups.of(held.layout, held.fragments))
        val done = done(held, base, shape, nodes, typed, TableKeys.of(held.layout, held.fragments))
        return if (whole == null || findings.isNotEmpty()) not(findings, instead, done) else done.also { check(instead != null) }
    }

    private fun pack(id: String, written: String, pack: Map<String, String>): LayoutDrawn {
        if (!PackLayouts.replaces(id)) return not()
        val text = PackLayouts.aliased(id, bare(written))
        val layout = (LayoutReader.layout(text) as? Parsed.Ok)?.value ?: return not()
        val fragments = fragments(layout, pack) ?: return not()
        PackLayouts.judge(id, layout, fragments, app[id]?.first, app[id]?.second.orEmpty())?.let { return not() }
        val held = KeyData.of(id, layout, fragments, KeyData.Mode.Pack, basedOn = null)
        return done(held, id, id, DefaultMarks.nodes(held.layout, held.fragments))
    }

    private fun app(id: String, text: String): LayoutDrawn {
        val layout = (LayoutReader.layout(bare(text)) as? Parsed.Ok)?.value ?: return not()
        val fragments = fragments(layout, emptyMap()) ?: return not()
        return done(KeyData.Result(layout, fragments, emptyList()), id, id, DefaultMarks.nodes(layout, fragments))
    }

    private fun fragments(layout: Layout, pack: Map<String, String>): Map<String, Fragment>? =
        layout.parts.filterIsInstance<Include>().map { it.src }.distinct().associateWith { src ->
            val text = pack[src]?.let(::bare) ?: UserFiles.builtIn[src] ?: return null
            (LayoutReader.fragment(text) as? Parsed.Ok)?.value ?: return null
        }

    @Suppress("LongParameterList")
    private fun done(
        held: KeyData.Result,
        base: String,
        fallback: String,
        nodes: List<Pair<String, org.fcitx.fcitx5.android.scene.keys.NodeFacts>>,
        typed: String = "",
        tables: Map<String, String> = emptyMap(),
    ) = LayoutDrawn.Done(
        held.layout, held.fragments, base, fallback, nodes, DefaultMarks.variantOf(held.layout, fallback).form, held.ignored, typed, tables,
        LayoutDrawn.Texts(LayoutWriter.write(held.layout), held.fragments.mapValues { LayoutWriter.write(it.value) }),
    )

    private fun not(findings: List<LayoutCheck.Finding> = emptyList(), fallback: String? = null, refused: LayoutDrawn.Done? = null) =
        LayoutDrawn.Not("", emptyList(), findings, fallback, refused)

    // why is for the log
    private fun told(d: LayoutDrawn): LayoutDrawn = if (d is LayoutDrawn.Not) not(d.findings, d.fallback, d.refused) else d

    private fun told(a: Answer<LayoutDrawn>): Answer<LayoutDrawn> = a.map(::told)

    private fun <T, U> Answer<T>.map(f: (T) -> U): Answer<U> = when (this) {
        is Answer.Of -> Answer.Of(f(value))
        is Answer.Broken -> this
        Answer.NoLibrary -> Answer.NoLibrary
    }

    private fun env(r: Random) = Env(
        r.nextInt(300, 2400).toDouble(), r.nextInt(200, 1200).toDouble(), 2.625, landscape = r.nextBoolean(),
        input = Input(
            ime = listOf("pinyin", "shuangpin", "table", "zhuyin", "stroke").random(r), table = "wbx".takeIf { r.nextInt(3) == 0 }, composing = r.nextBoolean(),
        ),
    )

    private fun rows(text: String, env: Env): List<Double>? {
        val layout = (LayoutReader.layout(bare(text)) as? Parsed.Ok)?.value ?: return null
        val fragments = UserFiles.fragments.mapValues { (LayoutReader.fragment(it.value) as Parsed.Ok).value }
        return (Expand.rows(layout, fragments, env) as? Parsed.Ok)?.value?.map { it.height }
    }

    // a theme of nothing but what a theme file must have: only where the keys go is asked
    private val PLAIN = Theme("thumbnail", false, "4.0", ThemeReader.REQUIRED_COLORS.associateWith { Argb(0) }, emptyList(), emptyMap(), emptyMap(), null)

    private fun cells(text: String): List<LayoutThumbnail.Cell> {
        val layout = (LayoutReader.layout(bare(text)) as? Parsed.Ok)?.value ?: return emptyList()
        val pads = if (layout.family == "number") layout.pads ?: listOf("full") else emptyList()
        val env = LayoutCheck.scenes(layout, emptyList(), pads).first().env
        val s = (SceneBuilder(PLAIN, env, FixedMeasurer).build(layout, fragments(layout, emptyMap()) ?: return emptyList()) as? Parsed.Ok)?.value
        if (s == null || s.width <= 0 || s.height <= 0) return emptyList()
        fun cell(b: Box, kind: KeyKind) =
            LayoutThumbnail.Cell((b.left / s.width).toFloat(), (b.top / s.height).toFloat(), (b.right / s.width).toFloat(), (b.bottom / s.height).toFloat(), kind)
        return s.keys.map { cell(it.bounds, LayoutThumbnail.kind(it.kind)) } + s.slots.map { cell(it.bounds, KeyKind.Function) }
    }

    // shares taken in floats and in doubles
    private fun rounded(c: LayoutThumbnail.Cell) = listOf(c.left, c.top, c.right, c.bottom).joinToString(" ") { "%.4f".format(it) } + " ${c.kind}"

    private fun convert(text: String, pack: Map<String, String>, version: String, r: Random): DoorCase {
        val id = (KeyData.LISTED + "zhuyin").random(r).let { any -> idOf(text)?.takeIf { it in KeyData.LISTED } ?: any }
        val theme = asFile(RandomLooks.names.random(r))
        val meta = Meta("我", "1.0", null, "0.6.0", null).takeIf { r.nextBoolean() }
        val newId = "mine".takeIf { r.nextBoolean() }
        val bared = pack.mapValues { bare(it.value) }
        return door("convert", text, {
            PackLayouts.convert(theme, meta, id, text, bared, UserFiles.sources, version, newId ?: PackLayouts.idOf(theme, id))
        }) { SceneFiles.packConvert(theme, meta, id, text, pack, version, newId) }
    }

    private fun separator(text: String, pack: Map<String, String>): DoorCase {
        val (qwerty, fragments) = app.getValue("qwerty")
        val bared = pack.mapValues { bare(it.value) }
        return door("separator", text, { PackSeparator.addSeparator(bare(text), bared::get, UserFiles.builtIn::get, qwerty, fragments) }) {
            SceneFiles.packSeparator(text, pack)
        }
    }

    val boards = BOARDS_IN_ORDER.map { id -> app.getValue(id).let { BlankKeys.Board(it.first, it.second, id) } }
}

// the app's BuiltInLayouts.RAW
private val BOARDS_IN_ORDER = listOf(
    "qwerty", "k14", "k18", "luan17", "zhuyin", "zhuyin-nine", "stroke", "number", "nine", "symbols", "emoji", "emoticon", "emoji-search",
    "expanded-side", "expanded-bottom", "number-row", "wide-pad", "wide-columns",
)

object ThemeDoorSameness {
    private val spoiler = XmlSpoiler(UserFiles.themes)
    private val ROLES = listOf("accent1_500", "neutral1_50", "primary", "surface", "onSurface")

    fun case(i: Int): List<DoorCase> {
        val r = Random(i)
        val whole = UserFiles.themes[i % UserFiles.themes.size]
        val text = if (i < UserFiles.themes.size) whole else spoiler.spoil(whole, r)
        val system = if (r.nextBoolean()) SystemColors.NONE else SystemColors(colours(r), colours(r))
        val version = listOf(null, "0.8.1", "0.6.0").random(r)
        val most = listOf(ThemeReader.MAX_STYLES, LookTheme.MAX_STYLES, 20).random(r)
        val bare = text.removePrefix(BOM)
        val theme = (ThemeReader.theme(bare, system, null, Int.MAX_VALUE) as? Parsed.Ok)?.value
        return listOfNotNull(
            door("theme", text, { ThemeReader.theme(bare, system, version, most) }) { SceneFiles.themeRead(text, system, version, most) }
                // Kotlin's reader does not keep the text
                .let { DoorCase(it.what, it.input, it.kotlin, it.rust.replace("source=${dump(text)}", "source=null")) },
            LATER.random(r).let { (was, later) -> bare.replace(was, later) }.let { asked ->
                door("later", asked, { ThemeReader.laterBuilds(asked, version) }) { SceneFiles.themeLater(asked, version) }
            },
            // slow in Kotlin
            theme?.takeIf { i < UserFiles.themes.size || i % BLANK_EACH == 0 }?.let {
                val pack = if (r.nextBoolean()) emptyMap() else mapOf("zhuyin" to UserFiles.builtIn.getValue("zhuyin").replace("kind=\"letter\"", "kind=\"function\""))
                door("blank", text, { BlankKeys.find(theme, PackLayouts.drawn(LayoutDoorSameness.boards, pack, UserFiles.builtIn::get)) }) {
                    SceneFiles.themeBlank(text, system, pack)
                }
            },
        )
    }

    private const val BLANK_EACH = 5
    private val LATER = listOf(Regex("min-app=\"[^\"]*\"") to "min-app=\"0.7.3\"", Regex("(<theme[^>]* version=)\"[^\"]*\"") to "$1\"5.0\"", Regex("$") to "")

    private fun colours(r: Random) = ROLES.filter { r.nextBoolean() }.associateWith { Argb(r.nextInt()) }
}

// half a surrogate pair is `?` in a file
private fun asFile(s: String) = s.encodeToByteArray().decodeToString()

/** 3.0's values both ways through the bytes. */
object LookDoorSameness {
    fun case(i: Int): List<DoorCase> {
        val r = Random(i)
        val file = ThemeLookFile(RandomLooks.names.random(r), r.nextBoolean(), RandomLooks.look(r))
        val json = asFile(ThemeLookWriter.write(file))
        val spoiled = if (r.nextBoolean()) asFile(RandomLooks.typo(json, r)) else json
        return listOfNotNull(
            door("look", spoiled, { ThemeLookReader.read(spoiled) }) { SceneFiles.lookRead(spoiled) },
            door("xml", json, { LookXml(asFile(LookTheme.xml(file.look, file.name, file.dark)), LookTheme.fileNames(file.look)) }) { SceneFiles.lookXml(file) },
            door("saved", json, { ThemeLookReader.read(json) }) {
                when (val saved = SceneFiles.lookSaved(file)) {
                    is Answer.Of -> SceneFiles.lookRead(saved.value)
                    else -> saved
                }
            },
            // one of the same key twice is raised, the last kept, as an older file's reader does
            (ThemeLookReader.read(json) as? Parsed.Ok)?.value?.let { read ->
                door("raised", json, { LookRaised.Done(read, older = false) }) { SceneFiles.lookRaised(json) }
            },
        )
    }
}

/** Each icon and sound, and each cut short or changed. */
object MediaDoorSameness {
    fun case(i: Int): List<DoorCase> {
        val r = Random(i)
        fun <T> at(all: List<T>) = all[i % all.size]
        fun bytes(all: List<Pair<String, ByteArray>>): Pair<String, ByteArray> {
            val (name, b) = at(all)
            return name to when {
                i < all.size || b.isEmpty() -> b
                r.nextBoolean() -> b.copyOf(r.nextInt(b.size))
                else -> b.copyOf().also { c -> repeat(r.nextInt(1, 5)) { c[r.nextInt(minOf(c.size, HEAD))] = r.nextInt().toByte() } }
            }
        }
        val icon = at(UserFiles.icons).second.decodeToString().let { if (i < UserFiles.icons.size) it else svg.spoil(it, r) }
        val (sound, heard) = bytes(UserFiles.sounds)
        val (_, seen) = bytes(UserFiles.pictures)
        return listOf(
            door("icon", icon, { SvgSubset.read(icon) }) { SceneFiles.iconRead(icon) }.let { DoorCase(it.what, it.input, half(near(it.kotlin)), near(it.rust)) },
            door("sound", sound, { SoundFile.read(sound, heard) }) { SceneFiles.soundRead(sound, heard) },
            door("raster", "", { RasterIcon.header(seen) }) { SceneFiles.rasterHeader(seen) },
        )
    }

    // the last bit of an arc's sines is the machine's
    private fun near(dumped: String) = DECIMAL.replace(dumped) { "%.9f".format(it.value.toDouble()) }

    // Kotlin's message has the first half of a pair where Rust's has the character
    private fun half(dumped: String) = dumped.replace("\uD83D' at", "\uD83D\uDE00' at")

    private val DECIMAL = Regex("-?[0-9]+\\.[0-9]+(E-?[0-9]+)?")
    private const val HEAD = 400
    private val svg = XmlSpoiler(UserFiles.icons.map { it.second.decodeToString() })
}

/** The corner marks a layout has before any setting. */
object MarkSameness : SceneSamenessTest.Part {
    override val kind = "marks"

    override fun cases(count: Int, folder: SamenessFolder) = UserFiles.layouts.asSequence().map { it.removePrefix(BOM) }.map { text ->
        val layout = (LayoutReader.layout(text) as? Parsed.Ok)?.value
        val fragments = UserFiles.fragments.mapValues { (LayoutReader.fragment(it.value) as Parsed.Ok).value }
        SceneSamenessTest.Case(
            listOf(text),
            layout?.let { listOf(true, false).map { up -> DefaultMarks.json(DefaultMarks.shortcuts(it, fragments, firstUp = up)) } } ?: listOf("does not read"),
        )
    }
}
