/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

// What of the theme maker's library (web/theme-maker/src/engine/engine.js) is still Kotlin's: theme 3.0 and skins.
@file:OptIn(ExperimentalJsExport::class)

import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.Problem
import org.fcitx.fcitx5.android.scene.layout.LayoutCheck
import org.fcitx.fcitx5.android.scene.look.LookTheme
import org.fcitx.fcitx5.android.scene.look.ThemeLookReader
import org.fcitx.fcitx5.android.scene.skin.Pixels
import org.fcitx.fcitx5.android.scene.skin.PixelsImage
import org.fcitx.fcitx5.android.scene.skin.SkinConverter
import org.fcitx.fcitx5.android.scene.skin.SkinError
import org.fcitx.fcitx5.android.scene.skin.SkinImage
import org.fcitx.fcitx5.android.scene.skin.SkinLimits
import org.fcitx.fcitx5.android.scene.skin.SkinOutput
import org.fcitx.fcitx5.android.scene.skin.SkinPlatform
import org.khronos.webgl.ArrayBuffer
import org.khronos.webgl.Int8Array
import org.khronos.webgl.Uint8Array
import org.khronos.webgl.Uint8ClampedArray

/** Answers as YoumoEngine's: `{ok, problems: [{line, message}], warnings, …}`, never a throw on a user's file. */
@JsExport
object YoumoSkins {
    /** `{ok, problems, xml, name, dark, files: [[path in the 3.0 file, name in the 4.0]]}`. */
    fun convert30(json: dynamic): dynamic = checked {
        when (val read = ThemeLookReader.read(text(json, "json"))) {
            is Parsed.Failed -> failed(read.problems)
            is Parsed.Ok -> {
                val f = read.value
                val name = LookTheme.themeName(f.name)
                obj(
                    "ok" to true,
                    "problems" to emptyArray<dynamic>(),
                    "warnings" to emptyArray<dynamic>(),
                    "xml" to LookTheme.xml(f.look, name, f.dark),
                    "name" to name,
                    "dark" to f.dark,
                    "files" to LookTheme.fileNames(f.look).entries.map { arrayOf(it.key, it.value) }.toTypedArray(),
                )
            }
        }
    }

    /** What the page holds a skin's file to before the engine has it ([SkinLimits]), and Sogou's cipher in hex. */
    fun skinFormat(): dynamic = obj(
        "archiveBytes" to SkinLimits.MAX_ARCHIVE_BYTES.toDouble(),
        "entries" to SkinLimits.MAX_ENTRIES,
        "entryBytes" to SkinLimits.MAX_ENTRY_BYTES.toDouble(),
        "totalBytes" to SkinLimits.MAX_TOTAL_BYTES.toDouble(),
        "ratio" to SkinLimits.MAX_RATIO,
        "ratioFrom" to SkinLimits.RATIO_FROM.toDouble(),
        "imagePixels" to SkinLimits.MAX_IMAGE_PIXELS.toDouble(),
        "textBytes" to SkinLimits.MAX_TEXT_BYTES,
        "sogouKey" to SkinPlatform.SOGOU_KEY,
        "sogouIv" to SkinPlatform.SOGOU_IV,
    )

    /** The [SkinFormat] id of a format told apart by [fileName] and [names] (`[name]`, none: by the name alone) and not converted, else null. */
    fun skinUnsupported(fileName: dynamic, names: dynamic): String? = SkinConverter.unsupported(text(fileName, "fileName"), names(names))

    /** Whether a reader takes the files [names] as they are: a ZIP that is a skin, not one holding one (SkinZip.readSkin). */
    fun skinTaken(names: dynamic): Boolean = SkinConverter.folder(names(names)) != null

    /**
     * [entries] (`[{name, bytes}]`, a skin's files) as SkinConverter.open gives a reader them: `{ok, entries}`, else
     * `{ok: false, reason, detail}` (SkinError's). [prepared] `{name: payload}` (no prototype: a name is a skin's): a
     * Sogou container's decrypted and inflated by the page (WebCrypto is asynchronous), `"too-big"` where its stated
     * length is past what is left to open.
     */
    fun skinOpen(entries: dynamic, prepared: dynamic): dynamic = skinChecked {
        val (files, names) = skinEntries(entries)
        val platform = object : SkinPlatform {
            override fun image(bytes: ByteArray): SkinImage? = null

            override fun legacyText(bytes: ByteArray): String = gb18030(bytes)

            override fun sogouPlain(container: ByteArray, maxBytes: Int): ByteArray? {
                val name = names.get(container) as? String ?: return null
                val p = member(prepared, name) ?: return null
                if (jsTypeOf(p) == "string") throw SkinError(SkinError.Reason.UNPACKED_TOO_BIG)
                val b = signed(p, "prepared $name")
                if (b.size > maxBytes) throw SkinError(SkinError.Reason.UNPACKED_TOO_BIG)
                return b
            }
        }
        val opened = SkinConverter.open(files, platform)
        obj("ok" to true, "problems" to emptyArray<dynamic>(), "warnings" to emptyArray<dynamic>(), "entries" to opened.map { (n, b) -> obj("name" to n, "bytes" to unsigned(b)) }.toTypedArray())
    }

    /**
     * [entries] as [skinOpen] gave them, converted ([SkinConverter.convertOpened]); [decoded] by name what the page read
     * of its files: an image as `{width, height, data}` (RGBA not premultiplied, ImageData's), a font as `{font: whether
     * it opens}`, null what reads as neither; [fileName] the file's own name, [layoutSources] the app's boards and
     * fragments (`{layouts, fragments}`, each text by id). Files asked for that [decoded] does not tell of are all that
     * is answered, `{ok: false, wanted: [name]}`: to be read and asked again, so a skin's other pictures never are.
     * `{ok, name, themeXml, themeXmlWithLayouts, files: [{name, bytes} | {name, width, height, rgba, maxBytes, shrink}],
     * layouts: [{id, xml}], notes: [{id, args}]}`, else `{ok: false, reason, detail}`.
     */
    fun convertSkin(entries: dynamic, decoded: dynamic, fileName: dynamic, layoutSources: dynamic): dynamic = skinChecked {
        val (files, names) = skinEntries(entries)
        val wanted = LinkedHashSet<String>()

        fun read(bytes: ByteArray): dynamic {
            val name = names.get(bytes) as? String ?: return null
            if (decoded[name] === undefined) wanted += name
            return member(decoded, name)
        }
        val platform = object : SkinPlatform {
            override fun image(bytes: ByteArray): SkinImage? = pixels(read(bytes))?.let(::PixelsImage)

            override fun fontReads(bytes: ByteArray): Boolean = member(read(bytes), "font") != false

            override fun legacyText(bytes: ByteArray): String = gb18030(bytes)

            override fun layoutSources(): LayoutCheck.Sources = LayoutCheck.Sources(texts(layoutSources.layouts), texts(layoutSources.fragments))
        }
        val converted = runCatching { SkinConverter.convertOpened(files, platform, text(fileName, "fileName")) }
        if (wanted.isNotEmpty()) return@skinChecked obj("ok" to false, "wanted" to wanted.toTypedArray())
        val c = converted.getOrThrow()
        obj(
            "ok" to true, "problems" to emptyArray<dynamic>(), "warnings" to emptyArray<dynamic>(),
            "name" to c.name, "themeXml" to c.themeXml, "themeXmlWithLayouts" to c.themeXmlWithLayouts,
            "files" to c.files.map { f ->
                when (f) {
                    is SkinOutput.Bytes -> obj("name" to f.name, "bytes" to unsigned(f.bytes))
                    is SkinOutput.Image -> obj(
                        "name" to f.name, "width" to f.pixels.width, "height" to f.pixels.height, "rgba" to rgba(f.pixels),
                        "maxBytes" to f.maxBytes.toDouble(), "shrink" to f.shrink,
                    )
                }
            }.toTypedArray(),
            "layouts" to c.layouts.map { (id, xml) -> obj("id" to id, "xml" to xml) }.toTypedArray(),
            "notes" to c.notes.map { (n, args) -> obj("id" to n.name, "args" to args.toTypedArray()) }.toTypedArray(),
        )
    }

    /** [image] (`{width, height, rgba}`, as [convertSkin] gives one) at [width]×[height], as the app halves a skin's picture (Pixels.resized). */
    fun skinResized(image: dynamic, width: dynamic, height: dynamic): dynamic {
        val p = pixels(obj("width" to member(image, "width"), "height" to member(image, "height"), "data" to member(image, "rgba")))
            ?: throw NotOfType("image: not {width, height, rgba}")
        val r = p.resized(whole(width, "width").coerceAtLeast(1), whole(height, "height").coerceAtLeast(1))
        return obj("width" to r.width, "height" to r.height, "rgba" to rgba(r))
    }

    private fun texts(byId: dynamic): Map<String, String> {
        val ids: Array<String> = js("Object.keys")(byId)
        return ids.associateWith { byId[it] as String }
    }

    private fun obj(vararg members: Pair<String, Any?>): dynamic {
        val o: dynamic = js("({})")
        for ((k, v) in members) o[k] = v
        return o
    }

    private class NotOfType(message: String) : Exception(message)

    // a skin's numbers past what a reader holds them to are a broken file, never a page's crash
    @Suppress("TooGenericExceptionCaught")
    private inline fun skinChecked(answer: () -> dynamic): dynamic = checked {
        try {
            answer()
        } catch (e: NotOfType) {
            throw e
        } catch (e: SkinError) {
            skinFailed(e.reason, e.detail)
        } catch (e: Throwable) {
            skinFailed(SkinError.Reason.BROKEN, e.message.orEmpty())
        }
    }

    private fun skinFailed(reason: SkinError.Reason, detail: String): dynamic =
        obj("ok" to false, "reason" to reason.name, "detail" to detail, "problems" to arrayOf(obj("line" to 0, "message" to "$reason $detail".trim())), "warnings" to emptyArray<dynamic>())

    // the files by name, the first of a name twice (as SkinZip's), and each array's name: a reader hands the platform
    // the very array it was given, and a JS Map finds it by that, not by its bytes
    private fun skinEntries(entries: dynamic): Pair<Map<String, ByteArray>, dynamic> {
        val files = LinkedHashMap<String, ByteArray>()
        val names: dynamic = js("new Map()")
        array(entries, "entries").forEachIndexed { i, e ->
            val name = text(member(e, "name"), "entries[$i].name")
            if (name in files) return@forEachIndexed
            val b = signed(member(e, "bytes"), "entries[$i].bytes")
            files[name] = b
            names.set(b, name)
        }
        return files to names
    }

    private fun names(v: dynamic): Set<String> = if (v == null) emptySet() else array(v, "names").mapIndexedTo(LinkedHashSet()) { i, n -> text(n, "names[$i]") }

    // a view of [view]'s bytes, not a copy; no instanceof: the page's realm may not be ours
    private fun signed(view: dynamic, what: String): ByteArray {
        if (view == null || jsTypeOf(view.byteLength) != "number") throw NotOfType("$what: not a Uint8Array")
        return if (view.buffer == null) {
            Int8Array(view.unsafeCast<ArrayBuffer>()).unsafeCast<ByteArray>()
        } else {
            Int8Array(view.buffer.unsafeCast<ArrayBuffer>(), view.byteOffset as Int, view.byteLength as Int).unsafeCast<ByteArray>()
        }
    }

    private fun unsigned(b: ByteArray): Uint8Array = b.unsafeCast<Int8Array>().let { Uint8Array(it.buffer, it.byteOffset, it.length) }

    private fun gb18030(bytes: ByteArray): String {
        val decoder: dynamic = js("new TextDecoder('gb18030')")
        return decoder.decode(unsigned(bytes)) as String
    }

    // ImageData's {width, height, data}: null where it is not one, or past what a skin's image may be
    private fun pixels(d: dynamic): Pixels? {
        if (d == null) return null
        val data = member(d, "data")
        if (jsTypeOf(member(d, "width")) != "number" || jsTypeOf(member(d, "height")) != "number" || data == null) return null
        val width = whole(d.width, "width")
        val height = whole(d.height, "height")
        if (width <= 0 || height <= 0 || width.toLong() * height > SkinLimits.MAX_IMAGE_PIXELS) return null
        val b = signed(data, "data")
        if (b.size != width * height * RGBA) return null
        val argb = IntArray(width * height) { i ->
            val at = i * RGBA
            (b[at + ALPHA].toInt() and BYTE shl ALPHA_SHIFT) or (b[at].toInt() and BYTE shl RED_SHIFT) or
                (b[at + 1].toInt() and BYTE shl GREEN_SHIFT) or (b[at + 2].toInt() and BYTE)
        }
        return Pixels(width, height, argb)
    }

    // the bytes written as signed are the RGBA a Uint8ClampedArray over them reads
    private fun rgba(p: Pixels): Uint8ClampedArray {
        val out = ByteArray(p.argb.size * RGBA)
        for ((i, c) in p.argb.withIndex()) {
            val at = i * RGBA
            out[at] = (c ushr RED_SHIFT).toByte()
            out[at + 1] = (c ushr GREEN_SHIFT).toByte()
            out[at + 2] = c.toByte()
            out[at + ALPHA] = (c ushr ALPHA_SHIFT).toByte()
        }
        return out.unsafeCast<Int8Array>().let { Uint8ClampedArray(it.buffer, it.byteOffset, it.length) }
    }

    private const val RGBA = 4
    private const val ALPHA = 3
    private const val BYTE = 0xFF
    private const val ALPHA_SHIFT = 24
    private const val RED_SHIFT = 16
    private const val GREEN_SHIFT = 8

    private inline fun checked(answer: () -> dynamic): dynamic = try {
        answer()
    } catch (e: NotOfType) {
        failed(listOf(Problem(0, e.message.orEmpty())))
    }

    private fun member(o: dynamic, name: String): dynamic {
        if (o == null || o == undefined) return null
        val v = o[name]
        return if (v == null || v == undefined) null else v
    }

    private fun text(v: dynamic, what: String): String = if (jsTypeOf(v) == "string") v as String else throw NotOfType("$what: not a string")

    private fun number(v: dynamic, what: String): Double {
        val d = if (jsTypeOf(v) == "number") (v as Number).toDouble() else Double.NaN
        return if (d.isFinite()) d else throw NotOfType("$what: not a number")
    }

    private fun whole(v: dynamic, what: String): Int {
        val d = number(v, what)
        return if (d == kotlin.math.floor(d) && kotlin.math.abs(d) <= Int.MAX_VALUE) d.toInt() else throw NotOfType("$what: not a whole number")
    }

    private fun array(v: dynamic, what: String): List<dynamic> {
        val isArray: dynamic = js("Array.isArray")
        if (!(isArray(v) as Boolean)) throw NotOfType("$what: not a list")
        return (v as Array<dynamic>).toList()
    }

    private fun failed(problems: List<Problem>): dynamic =
        obj("ok" to false, "problems" to problems.map { obj("line" to it.line, "message" to it.message) }.toTypedArray(), "warnings" to emptyArray<dynamic>())
}
