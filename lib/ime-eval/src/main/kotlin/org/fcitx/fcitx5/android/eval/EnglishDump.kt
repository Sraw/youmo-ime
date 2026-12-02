/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.english.EnglishData
import org.fcitx.fcitx5.android.engine.english.EnglishDecoder
import org.fcitx.fcitx5.android.engine.english.EnglishSession
import org.fcitx.fcitx5.android.engine.english.EnglishText
import org.fcitx.fcitx5.android.engine.english.GlideDecoder
import org.fcitx.fcitx5.android.engine.english.Misspellings
import org.fcitx.fcitx5.android.engine.english.TypingCosts
import org.fcitx.fcitx5.android.engine.glide.GlideLayout
import org.fcitx.fcitx5.android.engine.glide.GlidePath
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.SlipCost
import org.fcitx.fcitx5.android.engine.pinyin.Touch
import java.util.BitSet

/**
 * English suggestions for each line of a script, in the lines lib/engine-rs's `youmo-engine english-dump` writes:
 * the Rust engine is held to this byte for byte (specs/rust-engine.md). Scores as their float bits.
 *
 * A line is keys to read: `keys`, then optionally a tab and the text before the cursor (read by
 * [EnglishText.context]), a tab and a touch per key ([Touch.text], `-` for none, space-separated), a tab and asks
 * (space-separated): `p<n>` that many predictions, `c` the autocorrection, `n` the autocorrection of a name. A line
 * `~x,y,...` is a glide's path, optionally a tab and the text before. A line starting with `@` sets how what follows
 * is read, and is echoed: `@exact` and `@start` (the text before is from a field's start) with `on` or `off`;
 * `@limit <n>`; `@legal <cost>` (the typed keys' legal slip); `@correction <cost>`; `@costs` and `@weights` with
 * `name=value,...` or `-`; `@keys` with `nine`, `nine:<8 groups>` or `-` (the nine keys); `@glide` with `qwerty`,
 * `nine` or `nine:<8 groups>`.
 */
internal object EnglishDump {
    fun run(data: EnglishData, script: Sequence<String>, out: Appendable) {
        var config = Config()
        val inputs = ArrayList<String>()
        for (line in script.filter(String::isNotEmpty)) {
            if (line.startsWith('@')) {
                read(data, config, inputs, out)
                inputs.clear()
                config = config.set(line.substring(1))
                out.append(line).append('\n')
            } else {
                inputs += line
            }
        }
        read(data, config, inputs, out)
    }

    private data class Config(
        val exact: Boolean = false,
        val start: Boolean = true,
        val limit: Int = 10,
        val legal: Float = 0f,
        val correction: Float = EnglishSession.MAX_CORRECTION,
        val costs: TypingCosts = TypingCosts(),
        val keys: String? = null,
        val glide: String = "qwerty",
        val weights: GlidePath.Weights = GlidePath.Weights(),
    ) {
        fun set(directive: String): Config {
            val name = directive.substringBefore(' ')
            val arg = directive.substringAfter(' ', "")
            return when (name) {
                "exact" -> copy(exact = arg == "on")
                "start" -> copy(start = arg == "on")
                "limit" -> copy(limit = arg.toInt())
                "legal" -> copy(legal = arg.toFloat())
                "correction" -> copy(correction = arg.toFloat())
                "keys" -> copy(keys = arg.takeIf { it != "-" })
                "glide" -> copy(glide = arg)
                "costs" -> copy(costs = costs(arg))
                "weights" -> copy(weights = weights(arg))
                else -> error("no setting @$name")
            }
        }
    }

    private fun pairs(arg: String): List<Pair<String, Float>> =
        if (arg == "-") emptyList() else arg.split(',').map { p -> p.substringBefore('=') to p.substringAfter('=').toFloat() }

    private fun costs(arg: String): TypingCosts = pairs(arg).fold(TypingCosts()) { c, (name, v) ->
        when (name) {
            "near" -> c.copy(near = v)
            "far" -> c.copy(far = v)
            "missed" -> c.copy(missed = v)
            "extra" -> c.copy(extra = v)
            "swapped" -> c.copy(swapped = v)
            "repeated" -> c.copy(repeated = v)
            "limit" -> c.copy(limit = v)
            "complete" -> c.copy(complete = v)
            "completeLimit" -> c.copy(completeLimit = v)
            "completeFrom" -> c.copy(completeFrom = v.toInt())
            else -> error("no cost $name")
        }
    }

    private fun weights(arg: String): GlidePath.Weights = pairs(arg).fold(GlidePath.Weights()) { w, (name, v) ->
        when (name) {
            "near" -> w.copy(near = v)
            "ends" -> w.copy(ends = v)
            "shape" -> w.copy(shape = v)
            "proximity" -> w.copy(proximity = v)
            "edges" -> w.copy(edges = v)
            "corner" -> w.copy(corner = v)
            "turn" -> w.copy(turn = v)
            else -> error("no weight $name")
        }
    }

    private fun letters(name: String): NineKeyLetters = when {
        name == "nine" -> NineKeyLetters.STANDARD
        name.startsWith("nine:") -> NineKeyLetters.of(name.substring(5).split(','))
        else -> error("no keyboard $name")
    }

    private fun bits(f: Float) = "%08x".format(java.lang.Float.floatToRawIntBits(f))

    private fun read(data: EnglishData, config: Config, inputs: List<String>, out: Appendable) {
        if (inputs.isEmpty()) return
        val nine = config.keys?.let { Internal.nineKeyWords(data, letters(it)) }
        val typed = EnglishDecoder(data, config.costs, legalSlip = config.legal)
        val layout = if (config.glide == "qwerty") GlideLayout.QWERTY else GlideLayout.nineKeys(letters(config.glide))
        val glider = GlideDecoder(data, weights = config.weights)
        for (line in inputs) {
            val fields = line.split('\t')
            val words = EnglishText.context(fields.getOrElse(1) { "" }, config.start)
            val decoder = nine?.let(Internal::decoder) ?: typed
            val context = decoder.context(words)
            out.append("#$line\nX\t${words.joinToString(" ")}\t$context\n")
            if (fields[0].startsWith('~')) {
                glide(data, glider, layout, fields[0].substring(1), context, config.limit, out)
                continue
            }
            val input = fields[0]
            val keys = if (nine != null) Internal.nineKeys(nine, input) else EnglishData.key(input)
            val touches = Internal.keyTouches(input, fields.getOrElse(2) { "" })
            val found = decoder.suggest(keys, context, config.limit, config.exact, touches)
            found.forEachIndexed { i, s ->
                out.append("S\t$i\t${data.word(s.word)}\t${s.word}\t${bits(s.lm)}\t${bits(s.cost)}\t${if (s.completes) 1 else 0}\n")
            }
            nine?.let { writeNine(data, it, found, input, out) }
            for (ask in fields.getOrElse(3) { "" }.split(' ').filter(String::isNotEmpty)) asked(data, config, decoder, ask, input to keys, found, context, out)
        }
    }

    private fun glide(data: EnglishData, glider: GlideDecoder, layout: GlideLayout, path: String, context: Long, limit: Int, out: Appendable) {
        val points = path.split(',').filter(String::isNotEmpty).map(String::toFloat).toFloatArray()
        glider.decode(points, layout, context, limit).forEachIndexed { i, s ->
            out.append("G\t$i\t${data.word(s.word)}\t${s.word}\t${bits(s.lm)}\t${bits(s.cost)}\n")
        }
        out.append("K\t${glider.lastSteps}\n")
    }

    // the nine keys' list as the session orders and cases it, and its first letters
    private fun writeNine(data: EnglishData, nine: Any, found: List<EnglishDecoder.Suggestion>, input: String, out: Appendable) {
        val none = BitSet()
        out.append('O')
        for (w in Internal.ordered(nine, found.map { Triple(data.word(it.word), it.score, it.completes) }, input)) {
            out.append('\t').append(Internal.inCase(nine, w, input, none))
        }
        out.append("\nF\t").append(Internal.firstLetters(nine, input, none)).append('\n')
    }

    private fun asked(
        data: EnglishData,
        config: Config,
        decoder: EnglishDecoder,
        ask: String,
        typed: Pair<String, String>,
        found: List<EnglishDecoder.Suggestion>,
        context: Long,
        out: Appendable,
    ) {
        when (ask[0]) {
            'p' -> decoder.predict(context, ask.substring(1).toInt()).forEachIndexed { i, s ->
                out.append("P\t$i\t${data.word(s.word)}\t${s.word}\t${bits(s.lm)}\n")
            }
            'c', 'n' -> {
                val made = Internal.autocorrect(config.correction, data, typed.first, typed.second, found, context, name = ask == "n")
                out.append("C\t${made ?: "-"}\n")
            }
            else -> error("no ask $ask")
        }
    }

    /** The session's helpers ime-core keeps internal, reached by reflection so the engine stays as it is. */
    private object Internal {
        private fun type(name: String): Class<*> = Class.forName("org.fcitx.fcitx5.android.engine.english.$name")

        private val autocorrectType = type("Autocorrect")
        private val nineType = type("NineKeyWords")
        private val foundType = type("NineKeyWords\$Found")
        private val keysType = type("TypedKeys")

        // NineKeyWords' own: its default is private
        private val nineSlip = SlipCost(floor = -3f)

        fun autocorrect(max: Float, data: EnglishData, typed: String, keys: String, found: List<EnglishDecoder.Suggestion>, context: Long, name: Boolean): String? {
            val a = autocorrectType.getConstructor(Float::class.javaPrimitiveType, Map::class.java).newInstance(max, Misspellings.MAP)
            val of = autocorrectType.getMethod(
                "of", EnglishData::class.java, String::class.java, String::class.java, List::class.java, Long::class.javaPrimitiveType, Boolean::class.javaPrimitiveType,
            )
            return of.invoke(a, data, typed, keys, found, context, name) as String?
        }

        fun nineKeyWords(data: EnglishData, letters: NineKeyLetters): Any {
            val score: (Long, Int) -> Float = { context, word -> data.model.scoreAfter(context, word) }
            return nineType.getConstructor(EnglishData::class.java, NineKeyLetters::class.java, SlipCost::class.java, Function2::class.java)
                .newInstance(data, letters, nineSlip, score)
        }

        fun decoder(nine: Any) = nineType.getMethod("getDecoder").invoke(nine) as EnglishDecoder

        fun nineKeys(nine: Any, input: String) = nineType.getMethod("keys", CharSequence::class.java).invoke(nine, input) as String

        @Suppress("UNCHECKED_CAST")
        fun ordered(nine: Any, found: List<Triple<String, Float, Boolean>>, input: String): List<String> {
            val make = foundType.getConstructor(String::class.java, Float::class.javaPrimitiveType, Boolean::class.javaPrimitiveType)
            val list = found.map { (text, score, completes) -> make.newInstance(text, score, completes) }
            return nineType.getMethod("ordered", List::class.java, CharSequence::class.java).invoke(nine, list, input) as List<String>
        }

        fun inCase(nine: Any, word: String, input: String, upper: BitSet) =
            nineType.getMethod("inCase", String::class.java, CharSequence::class.java, BitSet::class.java).invoke(nine, word, input, upper) as String

        fun firstLetters(nine: Any, input: String, upper: BitSet) =
            nineType.getMethod("firstLetters", CharSequence::class.java, BitSet::class.java).invoke(nine, input, upper) as String

        // as the session hands them: through TypedKeys, so an apostrophe's tap is dropped
        fun keyTouches(input: String, field: String): Array<Touch?>? {
            val taps = if (field.isEmpty()) arrayOfNulls<Touch>(input.length).toList() else field.split(' ').map { if (it == "-") null else requireNotNull(Touch.parse(it)) }
            require(taps.size == input.length) { "a touch per key: $input" }
            val keys = keysType.getConstructor().newInstance()
            val append = keysType.getMethod("append", Char::class.javaPrimitiveType, Boolean::class.javaPrimitiveType, Touch::class.java)
            input.forEachIndexed { i, c -> append.invoke(keys, c, false, taps[i]) }
            @Suppress("UNCHECKED_CAST")
            return keysType.getMethod("keyTouches").invoke(keys) as Array<Touch?>?
        }
    }
}
