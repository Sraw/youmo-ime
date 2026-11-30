/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine

import android.os.Bundle
import android.os.SystemClock
import android.util.Log
import androidx.test.platform.app.InstrumentationRegistry
import org.fcitx.fcitx5.android.data.pack.AppData
import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.phrase.Chaizi
import org.fcitx.fcitx5.android.engine.phrase.KeyedParts
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.junit.Assume.assumeTrue
import org.junit.Test

/**
 * The grouped keyboards' 拆字 tables as the warm-up builds them, from the imported text pack: each one's build time and
 * size. Runs only when asked: `adb shell am instrument -w -e class org.fcitx.fcitx5.android.engine.KeyedPartsDeviceBenchmark
 * -e keyedParts true <test package>/androidx.test.runner.AndroidJUnitRunner`.
 */
class KeyedPartsDeviceBenchmark {

    @Test
    fun eachTablesBuildAndSize() {
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        assumeTrue("no -e keyedParts true", InstrumentationRegistry.getArguments().getString("keyedParts") == "true")
        fun say(line: String) {
            Log.i(TAG, line)
            instrumentation.sendStatus(0, Bundle().apply { putString("stream", "$line\n") })
        }
        var t0 = SystemClock.elapsedRealtimeNanos()
        val chaizi = Chaizi.read(Charsets.UTF_8.decode(AppData.map(InputMethodCatalog.CHAIZI_DATA)))
        say("chaizi read %.1f ms".format(ms(t0)))
        t0 = SystemClock.elapsedRealtimeNanos()
        val data = PinyinData.load(AppData.map(InputMethodCatalog.PINYIN_DATA), verify = false)
        say("pinyin data %.1f ms".format(ms(t0)))
        t0 = SystemClock.elapsedRealtimeNanos()
        val weights = KeyedParts.weights(data)
        say("weights %.1f ms".format(ms(t0)))
        // the warm-up's tables per input method (FieldContext.keyedKeys), in its order
        val pinyin = listOf("九键" to NineKeyLetters.STANDARD, "14 键" to NineKeyLetters.G14, "18 键" to NineKeyLetters.G18)
        val sets = listOf("全拼" to pinyin.map { it to null }) + listOf(
            "自然码" to ShuangpinScheme.ZIRANMA, "微软" to ShuangpinScheme.MICROSOFT,
            "小鹤" to ShuangpinScheme.XIAOHE, "首道" to ShuangpinScheme.SHOUDAO,
        ).map { (name, scheme) ->
            "双拼 $name" to listOfNotNull(
                "18 键" to NineKeyLetters.G18,
                ("14 键" to NineKeyLetters.G14).takeIf { ImKeyboards.has14(scheme) },
                "九键" to NineKeyLetters.NINE_SP,
            ).map { it to scheme }
        }
        for (round in 1..ROUNDS) {
            for ((set, tables) in sets) {
                var sum = 0L
                var time = 0.0
                for ((keyboard, scheme) in tables) {
                    t0 = SystemClock.elapsedRealtimeNanos()
                    val parts = KeyedParts.of(chaizi, keyboard.second, scheme, weights)
                    val took = ms(t0)
                    time += took
                    sum += parts.bytes
                    say("round $round $set ${keyboard.first}: %.1f ms, %.2f MB, %d keys, %d cut".format(took, parts.bytes / MB, parts.size, parts.truncated))
                }
                say("round $round $set total: %.1f ms, %.2f MB".format(time, sum / MB))
            }
        }
    }

    private fun ms(t0: Long) = (SystemClock.elapsedRealtimeNanos() - t0) / 1e6

    private companion object {
        const val TAG = "KeyedPartsBench"
        const val ROUNDS = 2
        const val MB = 1024.0 * 1024.0
    }
}
