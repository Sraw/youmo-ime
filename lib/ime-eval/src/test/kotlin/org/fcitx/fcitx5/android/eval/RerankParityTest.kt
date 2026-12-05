/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.rerank.GatedPicker
import org.fcitx.fcitx5.android.engine.rerank.LargeHandle
import org.fcitx.fcitx5.android.engine.rerank.Reranker
import org.fcitx.fcitx5.android.engine.rerank.SentenceModel
import org.fcitx.fcitx5.android.engine.rerank.SentencePicker
import org.fcitx.fcitx5.android.engine.rerank.expF
import org.fcitx.fcitx5.android.engine.rerank.geluF
import org.fcitx.fcitx5.android.engine.rerank.logF
import org.fcitx.fcitx5.android.engine.rerank.logSumF
import org.fcitx.fcitx5.android.engine.rerank.quantize
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.ByteArrayOutputStream
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.random.Random

/**
 * The Rust engine's golden files for the sentence reranker (lib/engine-rs/parity/rerank): two made-up models, the
 * float formulas on edge and random values, files that do not load and why, and a script of scorers, rerankers and
 * gated pickers with each score's bits and each pick, which `cargo test` holds the Rust reranker to.
 * `-Pparity.record=true` writes them anew.
 */
class RerankParityTest {

    @Test
    fun kotlinRerankerAsTheGoldenFilesSay() {
        val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity", "rerank")
        if (System.getProperty("parity.record") == "true") record(dir)
        for (name in FILES) {
            val e = File(dir, name).readText().lines().filter { it.isNotEmpty() }
            val a = replay(dir, name, e.map { it.substringBefore(RESULT) })
            val at = (0 until maxOf(e.size, a.size)).firstOrNull { e.getOrNull(it) != a.getOrNull(it) }
            assertEquals("$name line ${at?.plus(1)}", e.getOrNull(at ?: 0), a.getOrNull(at ?: 0))
        }
    }

    private fun record(dir: File) {
        dir.mkdirs()
        val random = Random(SEED)
        File(dir, "model-a.safetensors").writeBytes(ModelFile.a(java.util.Random(SEED)).bytes())
        File(dir, "model-b.safetensors").writeBytes(ModelFile.b(java.util.Random(SEED + 1)).bytes())
        val inputs = mapOf(
            "functions.tsv" to Functions.inputs(random),
            "loads.tsv" to Loads.inputs(),
            "script.tsv" to ScriptMaker(random).inputs(),
        )
        for (name in FILES) File(dir, name).writeText(replay(dir, name, inputs.getValue(name)).joinToString("\n", postfix = "\n"))
    }

    private fun replay(dir: File, name: String, inputs: List<String>): List<String> {
        val run: (List<String>) -> String = when (name) {
            "functions.tsv" -> Functions::run
            "loads.tsv" -> Loads::run
            else -> Script(dir)::run
        }
        return inputs.map { line -> line + RESULT + run(line.split('\t')) }
    }

    private companion object {
        const val SEED = 20261202L
        const val RESULT = "\t=\t"
        val FILES = listOf("functions.tsv", "loads.tsv", "script.tsv")
    }
}

/** Fields of the golden files: floats as bits (NaN as `nan`: its payload is no answer), text with tabs, newlines and lone surrogates escaped. */
internal object Texts {
    fun bits(f: Float): String = if (f.isNaN()) "nan" else "%08x".format(f.toRawBits())

    /** An input's bits, NaN's payload and all. */
    fun raw(f: Float): String = "%08x".format(f.toRawBits())

    fun float(s: String): Float = Float.fromBits(java.lang.Long.parseLong(s, 16).toInt())

    fun esc(s: String): String = buildString {
        var i = 0
        while (i < s.length) {
            val c = s[i]
            if (c.isHighSurrogate() && i + 1 < s.length && s[i + 1].isLowSurrogate()) {
                append(c).append(s[i + 1])
                i += 2
                continue
            }
            when {
                c == '\\' -> append("\\\\")
                c == '\t' -> append("\\t")
                c == '\n' -> append("\\n")
                c == '\r' -> append("\\r")
                c.isSurrogate() || c < ' ' -> append("\\u%04x".format(c.code))
                else -> append(c)
            }
            i++
        }
    }

    fun unesc(s: String): String = buildString {
        var i = 0
        while (i < s.length) {
            val c = s[i++]
            if (c != '\\') {
                append(c)
                continue
            }
            when (val e = s[i++]) {
                't' -> append('\t')
                'n' -> append('\n')
                'r' -> append('\r')
                'u' -> append(s.substring(i, i + 4).toInt(16).toChar()).also { i += 4 }
                else -> append(e)
            }
        }
    }

    /** Han characters, the first [VOCAB] of them in model a's vocabulary, the rest unknown to it. */
    const val HAN = "的一是不了人我在有他这中大来上国个到说们为子和你地出道也时年得就那要下以生会自着去之过家学对可里后小么心多天而能好都然没日于起还发成事" +
        "只作当想看文无开手十用主行方又如前所本见经头面公同三已老从动两长知民样现分将外但身些与高意进把法此实回二理美点月明其种声全工己话儿者向情部正名定女" +
        "问力机给等几很业最间新什打便位因重被走电四第门相次东政海口使教西再平真听世气信北少关并内加化由却代军产入先山五太水万市眼体别处总才场师书比住员九笑"
    const val VOCAB = 150
}

/** A made-up chinese-ime-lm model: Gaussian weights, the matrices not in [floats] as int8 with a scale per row. */
internal class ModelFile(private val random: java.util.Random, private val vocab: List<String>, dims: Dims, private val floats: Set<String>) {
    class Dims(val layers: Int, val heads: Int, val width: Int, val window: Int)

    private val layers = dims.layers
    private val heads = dims.heads
    private val width = dims.width
    private val window = dims.window
    val tensors = LinkedHashMap<String, Pair<IntArray, FloatArray>>()
    val matrices = HashSet<String>()
    val meta = LinkedHashMap<String, String>()

    private fun put(name: String, vararg shape: Int, scale: Float = 0.5f, around: Float = 0f) {
        tensors[name] = shape to FloatArray(shape.fold(1) { a, d -> a * d }) { around + (random.nextGaussian() * scale).toFloat() }
        if (shape.size == 2 && name != "pos.weight") matrices += name
    }

    init {
        val w = width
        put("tok.weight", vocab.size, w)
        // a row of zeros: its logits are 0 whatever the input
        java.util.Arrays.fill(tensors.getValue("tok.weight").second, (vocab.size - 1) * w, vocab.size * w, 0f)
        put("pos.weight", window, w, scale = 0.1f)
        for (i in 0 until layers) {
            val p = "blocks.$i."
            put(p + "ln1.weight", w, scale = 0.1f, around = 1f)
            put(p + "ln1.bias", w, scale = 0.1f)
            put(p + "qkv.weight", 3 * w, w)
            put(p + "qkv.bias", 3 * w, scale = 0.1f)
            put(p + "proj.weight", w, w)
            put(p + "proj.bias", w, scale = 0.1f)
            put(p + "ln2.weight", w, scale = 0.1f, around = 1f)
            put(p + "ln2.bias", w, scale = 0.1f)
            put(p + "fc.weight", 4 * w, w)
            put(p + "fc.bias", 4 * w, scale = 0.1f)
            put(p + "out.weight", w, 4 * w)
            put(p + "out.bias", w, scale = 0.1f)
        }
        put("ln_f.weight", w, scale = 0.1f, around = 1f)
        put("ln_f.bias", w, scale = 0.1f)
        meta["format"] = "chinese-ime-lm"
        meta["version"] = "1"
        // n_embd as 1.2e1 and the like: numbers as JSON may write them
        meta["config"] = "{\"vocab\":${vocab.size}, \"n_layer\":$layers,\"n_head\":${heads}.0,\"n_embd\":${width / 10}.${width % 10}e+1 ,\"context\":$window}"
        meta["vocab"] = vocab.joinToString(",", "[", "]") { json(it, escapeSome = true) }
        meta["license"] = "Apache-2.0 \"许可\"\t/"
        meta["attribution"] = "made up in a test, 测试 😀"
    }

    /** The header's entries as raw JSON values, in order, and the data after it. */
    fun parts(): Pair<LinkedHashMap<String, String>, ByteArray> {
        val data = ByteArrayOutputStream()
        val entries = LinkedHashMap<String, String>()
        fun write(name: String, dtype: String, shape: IntArray, bytes: ByteArray) {
            entries[name] = "{\"dtype\":\"$dtype\",\"shape\":[${shape.joinToString(",")}], \"data_offsets\":[${data.size()},${data.size() + bytes.size}]}"
            data.write(bytes)
        }
        for ((name, t) in tensors) {
            val (shape, f) = t
            if (name !in matrices || name in floats) {
                write(name, "F32", shape, floatBytes(f))
                continue
            }
            val columns = shape[1]
            val scales = FloatArray(shape[0]) { r ->
                var max = 0f
                for (c in 0 until columns) max = maxOf(max, Math.abs(f[r * columns + c]))
                if (max == 0f) 1f else max / 127
            }
            write(name, "I8", shape, ByteArray(f.size) { Math.round(f[it] / scales[it / columns]).toByte() })
            write("$name.scale", "F32", intArrayOf(shape[0]), floatBytes(scales))
        }
        val all = LinkedHashMap<String, String>()
        all["__metadata__"] = metaJson(meta)
        all.putAll(entries)
        return all to data.toByteArray()
    }

    fun bytes(): ByteArray = parts().let { (entries, data) -> file(header(entries), data) }

    companion object {
        fun a(random: java.util.Random): ModelFile {
            val chars = Texts.HAN.take(Texts.VOCAB).map { it.toString() }
            // a duplicate (the later id wins), several-unit entries (never a token), a lone surrogate (one)
            val vocab = listOf("<pad>", "<unk>", "<bos>") + chars + listOf("a", "b", "ab", "我", "𠀀", "\uD800", "z")
            val floats = setOf("blocks.0.proj.weight", "blocks.0.out.weight", "blocks.1.qkv.weight", "blocks.1.fc.weight")
            return ModelFile(random, vocab, Dims(layers = 2, heads = 3, width = 12, window = 32), floats)
        }

        fun b(random: java.util.Random): ModelFile {
            val chars = Texts.HAN.take(Texts.VOCAB + 30).map { it.toString() }.shuffled(Random(random.nextLong()))
            val vocab = listOf("<pad>", "<unk>", "<bos>") + chars.take(120) + listOf("z")
            return ModelFile(random, vocab, Dims(layers = 1, heads = 2, width = 16, window = 20), emptySet())
        }

        fun floatBytes(f: FloatArray): ByteArray =
            ByteBuffer.allocate(4 * f.size).order(ByteOrder.LITTLE_ENDIAN).apply { asFloatBuffer().put(f) }.array()

        // a third of the non-ASCII characters, never half of a pair
        private fun some(c: Char) = !c.isSurrogate() && c.code > 0x7f && c.code % 3 == 0

        /** [s] as a JSON string; with [escapeSome], some characters as `\u` escapes (a lone surrogate always). */
        fun json(s: String, escapeSome: Boolean = false): String = buildString {
            append('"')
            for (c in s) {
                when {
                    c == '"' || c == '\\' -> append('\\').append(c)
                    c == '\t' -> append("\\t")
                    c == '/' -> append("\\/")
                    c.isSurrogate() && s.length == 1 -> append("\\u%04X".format(c.code))
                    escapeSome && some(c) -> append("\\u%04x".format(c.code))
                    else -> append(c)
                }
            }
            append('"')
        }

        fun metaJson(meta: Map<String, String>): String = meta.entries.joinToString(",", "{", "}") { json(it.key) + ":" + json(it.value) }

        fun header(entries: Map<String, String>): String = entries.entries.joinToString(",", "{", "}") { json(it.key) + ":" + it.value }

        fun file(header: String, data: ByteArray, size: Long? = null): ByteArray {
            val h = header.toByteArray(Charsets.UTF_8)
            return ByteBuffer.allocate(8 + h.size + data.size).order(ByteOrder.LITTLE_ENDIAN)
                .putLong(size ?: h.size.toLong()).put(h).put(data).array()
        }
    }
}

/** expF, logF, geluF on edge and random values; logSumF and quantize on random runs. */
internal object Functions {
    private val EDGES = listOf(
        0f, -0f, 1f, -1f, 0.5f, -0.5f, Float.NaN, Float.POSITIVE_INFINITY, Float.NEGATIVE_INFINITY, Float.MIN_VALUE,
        -Float.MIN_VALUE, java.lang.Float.MIN_NORMAL, Float.MAX_VALUE, -Float.MAX_VALUE, -87.3f, 88.3f, -87.31f, 88.31f,
        -87f, 88f, 100f, -100f, 1e-40f, 1e-30f, 0.70710677f, 0.7071068f, 2.7182817f, 1e30f, -1e-7f, 1e-7f,
    )

    fun inputs(random: Random): List<String> {
        val out = ArrayList<String>()
        val values = EDGES + List(RANDOM) {
            when (it % 4) {
                0 -> random.nextDouble(-90.0, 90.0).toFloat()
                1 -> random.nextDouble(-5.0, 5.0).toFloat()
                2 -> Float.fromBits(random.nextInt())
                else -> random.nextDouble(0.0, 3.0).toFloat()
            }
        }
        for (f in listOf("exp", "gelu", "log")) for (v in values) out += "$f\t${Texts.raw(v)}"
        repeat(RUNS) { out += "logsum\t" + run(random, it).joinToString(",", transform = Texts::raw) }
        repeat(RUNS) { out += "quantize\t" + run(random, it + 1).joinToString(",", transform = Texts::raw) }
        return out
    }

    private fun run(random: Random, kind: Int): List<Float> {
        val n = 1 + random.nextInt(40)
        return List(n) {
            when {
                kind % 17 == 3 -> 0f
                kind % 29 == 5 && it == n / 2 -> listOf(Float.NaN, Float.POSITIVE_INFINITY, -0f, 1e-42f)[kind % 4]
                kind % 11 == 2 -> (random.nextInt(-200, 200) + 0.5f) / 127f * 127f
                kind % 7 == 1 -> Float.NEGATIVE_INFINITY.takeIf { _ -> random.nextInt(3) == 0 } ?: random.nextDouble(-30.0, 10.0).toFloat()
                kind % 13 == 4 -> random.nextDouble(-1e30, 1e30).toFloat()
                else -> random.nextDouble(-30.0, 10.0).toFloat()
            }
        }
    }

    fun run(f: List<String>): String {
        val args = f[1].split(',').filter { it.isNotEmpty() }.map(Texts::float)
        return when (f[0]) {
            "exp" -> Texts.bits(expF(args[0]))
            "gelu" -> Texts.bits(geluF(args[0]))
            "log" -> Texts.bits(logF(args[0]))
            "logsum" -> Texts.bits(logSumF(args.toFloatArray(), 0, args.size))
            else -> {
                val q = ByteArray(args.size)
                Texts.bits(quantize(args.toFloatArray(), 0, args.size, q)) + "\t" + q.joinToString(",")
            }
        }
    }

    private const val RANDOM = 700
    private const val RUNS = 200
}

/** Files that do not load, each with what the reader says, and some that do: a tiny model's header made wrong one way at a time. */
internal object Loads {
    private fun variant(
        floats: Set<String> = emptySet(),
        text: (String) -> String = { it },
        change: (LinkedHashMap<String, String>, LinkedHashMap<String, String>) -> Unit,
    ): ByteArray {
        val model = ModelFile(java.util.Random(7), listOf("<pad>", "<unk>", "<bos>", "我"), ModelFile.Dims(1, 1, 4, 2), floats)
        val meta = LinkedHashMap(model.meta)
        val (entries, data) = model.parts()
        change(meta, entries)
        entries["__metadata__"] = ModelFile.metaJson(meta)
        if (meta.isEmpty()) entries.remove("__metadata__")
        return ModelFile.file(text(ModelFile.header(entries)), data)
    }

    private fun raw(header: String, data: ByteArray = ByteArray(0), size: Long? = null) = ModelFile.file(header, data, size)

    private fun metaCases(): List<Pair<String, ByteArray>> = listOf(
        "ok" to variant { _, _ -> },
        "no-meta" to variant { m, _ -> m.clear() },
        "version" to variant { m, _ -> m["version"] = "2" },
        "no-config" to variant { m, _ -> m.remove("config") },
        "config-json" to variant { m, _ -> m["config"] = "{\"vocab\":4" },
        "config-list" to variant { m, _ -> m["config"] = "[]" },
        "config-head" to variant { m, _ -> m["config"] = m.getValue("config").replace("\"n_head\"", "\"heads\"") },
        "config-zero" to variant { m, _ -> m["config"] = "{\"vocab\":4,\"n_layer\":1,\"n_head\":1,\"n_embd\":0,\"context\":2}" },
        "config-half" to variant { m, _ -> m["config"] = "{\"vocab\":4,\"n_layer\":1,\"n_head\":1,\"n_embd\":4,\"context\":1.5}" },
        "config-big" to variant { m, _ -> m["config"] = "{\"vocab\":65537,\"n_layer\":1,\"n_head\":1,\"n_embd\":4,\"context\":2}" },
        "geometry" to variant { m, _ -> m["config"] = "{\"vocab\":4,\"n_layer\":1,\"n_head\":3,\"n_embd\":4,\"context\":2}" },
        "layers" to variant { m, _ -> m["config"] = "{\"vocab\":4,\"n_layer\":65,\"n_head\":1,\"n_embd\":4,\"context\":2}" },
        "vocab-2" to variant { m, _ -> m["config"] = "{\"vocab\":2,\"n_layer\":1,\"n_head\":1,\"n_embd\":4,\"context\":2}" },
        "no-vocab" to variant { m, _ -> m.remove("vocab") },
        "vocab-num" to variant { m, _ -> m["vocab"] = "[\"<pad>\",1,\"<bos>\",\"我\"]" },
        "vocab-obj" to variant { m, _ -> m["vocab"] = "{}" },
        "vocab-json" to variant { m, _ -> m["vocab"] = "[\"a\"" },
        "vocab-size" to variant { m, _ -> m["vocab"] = "[\"<pad>\",\"<unk>\",\"<bos>\"]" },
        "meta-values" to variant { m, _ -> m["license"] = "é\n\\u" },
    )

    private fun tensorCases(): List<Pair<String, ByteArray>> {
        fun entry(name: String, change: (String) -> String) = variant { _, e -> e[name] = change(e.getValue(name)) }
        return listOf(
            "no-tensor" to variant { _, e -> e.remove("pos.weight") },
            "not-object" to entry("pos.weight") { "[]" },
            "no-dtype" to entry("pos.weight") { it.replace("\"dtype\"", "\"type\"") },
            "dtype" to entry("pos.weight") { it.replace("F32", "F16") },
            "no-shape" to entry("pos.weight") { it.replace("\"shape\"", "\"form\"") },
            "shape-zero" to entry("pos.weight") { it.replace("[2,4]", "[0,4]") },
            "shape-half" to entry("pos.weight") { it.replace("[2,4]", "[2.5,4]") },
            "shape-text" to entry("pos.weight") { it.replace("[2,4]", "[\"2\",4]") },
            "shape-swapped" to entry("pos.weight") { it.replace("[2,4]", "[4,2]") },
            "no-offsets" to entry("pos.weight") { it.replace("\"data_offsets\"", "\"offsets\"") },
            "offsets-one" to entry("pos.weight") { it.replace(Regex("\"data_offsets\":\\[\\d+,"), "\"data_offsets\":[") },
            "offsets-past" to entry("pos.weight") { it.replace(Regex(",\\d+]}$"), ",100000]}") },
            "offsets-half" to entry("pos.weight") { it.replace(Regex("offsets\":\\[(\\d+),"), "offsets\":[$1.5,") },
            "offsets-backwards" to entry("pos.weight") { it.replace(Regex("\\[(\\d+),(\\d+)]}$"), "[$2,$1]}") },
            "size" to entry("pos.weight") { it.replace(Regex("offsets\":\\[(\\d+),"), "offsets\":[4,") },
            "i8-norm" to entry("ln_f.weight") { it.replace("F32", "I8").replace("[4]", "[16]") },
            "matrix-shape" to entry("tok.weight") { it.replace("[4,4]", "[2,8]") },
            "no-scale" to variant { _, e -> e.remove("tok.weight.scale") },
            "f32-matrix" to variant(setOf("tok.weight")) { _, _ -> },
            "extra" to variant { _, e -> e["extra"] = "{\"dtype\":\"F32\",\"shape\":[1],\"data_offsets\":[0,4]}" },
            "duplicate" to variant(text = { it.replaceFirst("\"pos.weight\":", "\"pos.weight\":{\"dtype\":\"F16\"}, \"pos.weight\":") }) { _, _ -> },
            "too-many" to variant { _, e -> repeat(1025) { e["t$it"] = "0" } },
        )
    }

    private fun jsonCases(): List<Pair<String, ByteArray>> {
        val deep = "{\"x\":" + "[".repeat(17) + "]".repeat(17) + "}"
        return listOf(
            "truncated" to ByteArray(5),
            "size-1" to raw("{}", size = 1),
            "size-big" to raw("{}", size = (1L shl 24) + 1),
            "size-past" to raw("{}", size = 3),
            "size-max" to raw("{}", size = 1L shl 24),
            "header-list" to raw("[1,2]"),
            "header-open" to raw("{"),
            "header-deep" to raw(deep),
            "header-key" to raw("{1:2}"),
            "header-colon" to raw("{\"a\" 1}"),
            "header-comma" to raw("{\"a\":1 \"b\":2}"),
            "header-array" to raw("{\"a\":[1 2]}"),
            "header-escape" to raw("{\"a\\x\":1}"),
            "header-u" to raw("{\"a\\u12g4\":1}"),
            "header-short-u" to raw("{\"a\\u12"),
            "header-string" to raw("{\"abc"),
            "header-escape-end" to raw("{\"abc\\"),
            "header-trailing" to raw("{} x"),
            "header-true" to raw("{\"a\":tru}"),
            "header-null" to raw("{\"a\":nul"),
            "header-number" to raw("{\"a\":1e}"),
            "header-dash" to raw("{\"a\":--1}"),
            "header-dots" to raw("{\"a\":1.2.3}"),
            "header-numbers" to raw("{\"a\":[1.5e3,-0.0,+2,.5,1.,1E-2,true,false,null,\"\\b\\f\\n\\r\\t\\/\\\"\\\\\"]} "),
            "header-empty" to raw("  {  }  "),
            "header-value" to raw("{\"a\":}"),
            "utf8" to run {
                val h = byteArrayOf(0x7b, 0x22, 0x61, 0xff.toByte(), 0xc3.toByte(), 0xe4.toByte(), 0xbd.toByte(), 0xed.toByte(), 0xa0.toByte(), 0x80.toByte(),
                    0xf0.toByte(), 0x9f.toByte(), 0x98.toByte(), 0xc0.toByte(), 0x80.toByte(), 0x22, 0x3a, 0x7d)
                ByteBuffer.allocate(8 + h.size).order(ByteOrder.LITTLE_ENDIAN).putLong(h.size.toLong()).put(h).array()
            },
        )
    }

    fun inputs(): List<String> = (jsonCases() + metaCases() + tensorCases()).map { (name, bytes) ->
        name + "\t" + bytes.joinToString("") { "%02x".format(it) }
    }

    fun run(f: List<String>): String {
        val bytes = ByteArray(f[1].length / 2) { f[1].substring(2 * it, 2 * it + 2).toInt(16).toByte() }
        return try {
            val m = SentenceModel.load(ByteBuffer.wrap(bytes))
            "ok\t${m.window}\t${Texts.esc(m.license)}\t${Texts.esc(m.attribution)}"
        } catch (e: IllegalArgumentException) {
            "error\t${Texts.esc(e.message.orEmpty())}"
        }
    }
}

/** A script of typing over scorers, rerankers and gated pickers, each line one call: what the golden file replays. */
internal class ScriptMaker(private val random: Random) {
    private val out = ArrayList<String>()
    private val known = Texts.HAN.take(Texts.VOCAB)
    private val unknown = Texts.HAN.drop(Texts.VOCAB)

    private fun char(): String = when (random.nextInt(60)) {
        0 -> unknown[random.nextInt(unknown.length)].toString()
        1 -> listOf("a", "b", "z", "😀", "𠀀", "\uD800", "\uDC00", "我")[random.nextInt(8)]
        else -> known[random.nextInt(known.length)].toString()
    }

    private fun text(n: Int) = buildString { repeat(n) { append(char()) } }

    /** Readings of a key: the typed prefix first, then variants sharing more or less of it. */
    private fun readings(prefix: String, n: Int): List<String> = listOf(prefix) + List(n - 1) {
        val chars = prefix.toMutableList()
        when (random.nextInt(8)) {
            0 -> return@List ""
            1 -> return@List prefix
            2 -> return@List prefix + text(1 + random.nextInt(3))
            3 -> return@List prefix.take(maxOf(1, prefix.length - 1 - random.nextInt(2)))
            else -> repeat(1 + random.nextInt(2)) { if (chars.isNotEmpty()) chars[random.nextInt(chars.size)] = char()[0] }
        }
        String(chars.toCharArray())
    }

    private fun scores(n: Int): List<Float> {
        var s = -random.nextDouble(2.0, 6.0).toFloat()
        return List(n) {
            if (random.nextInt(12) == 0 && it > 0) return@List s
            s -= random.nextDouble(0.0, 1.5).toFloat()
            if (random.nextInt(40) == 0) Float.NEGATIVE_INFINITY else s
        }
    }

    private fun line(vararg fields: Any) {
        out += fields.joinToString("\t") { if (it is String) Texts.esc(it) else it.toString() }
    }

    private fun session(target: (String, List<String>) -> Unit, contexts: Int, ahead: ((String) -> Unit)?) {
        var context = if (random.nextBoolean()) "" else text(random.nextInt(40))
        repeat(contexts) {
            ahead?.invoke(context)
            val sentence = text(2 + random.nextInt(12))
            var k = 1
            while (k <= sentence.length) {
                target(context, readings(sentence.substring(0, k), 1 + random.nextInt(7)))
                k += 1 + random.nextInt(2)
            }
            // mostly a short commit after the text before, so the tail read moves a little at a time
            context += sentence.take(1 + random.nextInt(if (random.nextBoolean()) 3 else sentence.length))
            if (random.nextInt(5) == 0) context = context.takeLast(random.nextInt(80))
            // a front cut past the window leaves the tail read as it was
            if (context.length > 60) context = context.takeLast(40 + random.nextInt(20))
        }
    }

    private fun scorers() {
        val made = listOf(
            listOf("s0", "a", 24, "-", 0), listOf("s1", "a", 8, 6, 1), listOf("s2", "a", 31, "-", 0),
            listOf("s3", "au", 12, 40, 1), listOf("s4", "b", 6, "-", 1), listOf("s5", "a", 40, 3, 0),
        )
        for (m in made) {
            val (id, model, room) = m
            val (limit, next) = m.drop(3)
            line("scorer", id, model, room, limit, next)
            // as Reranker's read ahead: the context, then the chain from where its tail moves to next
            val ahead: (String) -> Unit = { c ->
                if (random.nextInt(4) != 0) line("prewarm", id, c)
                if (next == 1 && random.nextInt(4) != 0) line("readNext", id, c)
            }
            session({ c, r -> line("score", id, random.nextInt(2), c, r.size, *r.toTypedArray()) }, contexts = if (id == "s0") 20 else 10, ahead)
        }
    }

    private fun pickers() {
        line("reranker", "r0", "a", Texts.bits(Reranker.WEIGHT), Reranker.LIMIT)
        line("reranker", "r1", "a", Texts.bits(1.3f), 3)
        line("reranker", "r2", "au", Texts.bits(0.4f), 8)
        line("reranker", "r3", "b", Texts.bits(0.7f), 5)
        line("gated", "g0", "a", "b", "full")
        line("gated", "g1", "a", "b", "nine")
        line("gated", "g2", "a", "b", "${Texts.bits(50f)},3,0")
        line("gated", "g3", "au", "-", "${Texts.bits(50f)},2,0")
        line("gated", "g4", "a", "b", "${Texts.bits(0.5f)},4,1")
        for (id in listOf("r0", "r1", "r2", "r3", "g0", "g1", "g2", "g3", "g4")) {
            val ahead: (String) -> Unit = { c -> if (random.nextInt(3) == 0) line("prewarm", id, c) }
            session({ c, r ->
                val n = if (random.nextInt(10) == 0) random.nextInt(2) else r.size
                val s = scores(n)
                line("pick", id, c, n, *r.take(n).toTypedArray(), *s.map(Texts::bits).toTypedArray())
            }, contexts = 6, ahead)
        }
    }

    fun inputs(): List<String> {
        line("model", "a", "model-a.safetensors", 0)
        line("model", "au", "model-a.safetensors", 1)
        line("model", "b", "model-b.safetensors", 0)
        for (t in listOf("", "我们", "𠀀我", "\uD800𐀀", "\uDC00a", "ab", "z😀", "说话人$", "\uD840")) line("encode", "a", t)
        scorers()
        pickers()
        return out
    }
}

/** Replays [ScriptMaker]'s lines over the golden files' models. */
internal class Script(private val dir: File) {
    private val models = HashMap<String, SentenceModel>()
    private val scorers = HashMap<String, SentenceModel.Scorer>()
    private val pickers = HashMap<String, SentencePicker>()

    private fun texts(f: List<String>, from: Int, n: Int) = (from until from + n).map { Texts.unesc(f[it]) }

    private fun handle(picker: SentencePicker?) = object : LargeHandle {
        override fun get() = picker
        override fun loaded() = picker
    }

    private fun gated(f: List<String>): SentencePicker {
        val small = Reranker(models.getValue(f[2]))
        val large = handle(models[f[3]]?.let { Reranker(it) })
        return when (f[4]) {
            "full" -> GatedPicker.of(small, large, nineKeys = false)
            "nine" -> GatedPicker.of(small, large, nineKeys = true)
            else -> f[4].split(',').let { GatedPicker(small, large, Texts.float(it[0]), it[1].toInt(), it[2] == "1") }
        }
    }

    private fun scorer(f: List<String>): SentenceModel.Scorer {
        val model = models.getValue(f[2])
        val next = f[5] == "1"
        return if (f[4] == "-") model.Scorer(room = f[3].toInt(), readsNext = next) else model.Scorer(f[3].toInt(), f[4].toInt(), next)
    }

    private fun pick(f: List<String>): String {
        val n = f[3].toInt()
        val picker = pickers.getValue(f[1])
        val i = picker.pick(Texts.unesc(f[2]), texts(f, 4, n), (4 + n until 4 + 2 * n).map { Texts.float(f[it]) })
        return if (picker is GatedPicker) "$i\t${picker.escalations}" else "$i"
    }

    fun run(f: List<String>): String = when (f[0]) {
        "model" -> SentenceModel.load(ByteBuffer.wrap(File(dir, f[2]).readBytes()), unpack = f[3] == "1").let {
            models[f[1]] = it
            "${it.window}\t${Texts.esc(it.license)}\t${Texts.esc(it.attribution)}"
        }
        "encode" -> models.getValue(f[1]).encode(Texts.unesc(f[2])).joinToString(",")
        "scorer" -> "ok".also { scorers[f[1]] = scorer(f) }
        "score" -> scorers.getValue(f[1]).score(Texts.unesc(f[3]), texts(f, 5, f[4].toInt()), relative = f[2] == "1")
            .joinToString(",", transform = Texts::bits)
        "prewarm" -> "ok".also {
            val context = Texts.unesc(f[2])
            scorers[f[1]]?.prewarm(context) ?: pickers.getValue(f[1]).prewarm(context)
        }
        "readNext" -> "ok".also { scorers.getValue(f[1]).readNext(Texts.unesc(f[2])) }
        "reranker" -> "ok".also { pickers[f[1]] = Reranker(models.getValue(f[2]), Texts.float(f[3]), f[4].toInt()) }
        "gated" -> "ok".also { pickers[f[1]] = gated(f) }
        "pick" -> pick(f)
        else -> error("no op ${f[0]}")
    }
}
