/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import java.io.FileNotFoundException
import java.nio.ByteBuffer
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.english.EnglishText
import org.fcitx.fcitx5.android.engine.english.EnglishDataBuilder
import org.fcitx.fcitx5.android.engine.data.PinyinDataBuilder
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.punctuation.PunctuationMapEntry
import org.fcitx.fcitx5.android.data.punctuation.PunctuationMaps
import org.fcitx.fcitx5.android.debug.TestRustDoors
import org.fcitx.fcitx5.android.engine.platform.Blobs
import org.fcitx.fcitx5.android.engine.runtime.EngineDoors
import org.fcitx.fcitx5.android.host.PunctuationTable
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.until
import org.fcitx.fcitx5.android.utils.appContext
import java.io.File

/**
 * The Rust engine on small data, with no user's files: [TYPING]'s few words, or a case's own [blobs]. Made on the host's
 * thread, which alone its doors answer.
 */
class TinyEngine(private val home: File, private val blobs: Blobs = TYPING) : KotlinHost.EngineSide {
    private val made by lazy { TestRustDoors.engines(blobs) }

    /** What the host last sent it. */
    val settings: EngineSettings get() = made.settings

    override fun doors(): EngineDoors = made
    override fun data() = HostConfig(File(home, "data"), writable = true)

    // an older build's tree of files reads in place
    override fun config() = HostConfig(File(home, "config"), writable = true)
    override fun start() = Unit
    override fun close(waits: Boolean) = Unit

    companion object {
        private val pinyin by lazy {
            fun ids(vararg syllables: String) = IntArray(syllables.size) { Syllables.id(syllables[it]) }
            PinyinDataBuilder()
                .unigram("<unk>", -7f, 0f)
                .unigram("你好", -1f, 0f).entry("你好", ids("ni", "hao"))
                .unigram("你", -2f, 0f).entry("你", ids("ni"))
                .unigram("好", -2f, 0f).entry("好", ids("hao"))
                .unigram("号", -3f, 0f).entry("号", ids("hao"))
                .unigram("尼", -3f, 0f).entry("尼", ids("ni"))
                .build().toByteArray()
        }

        private val english by lazy {
            EnglishDataBuilder().unigram("<unk>", -7f, 0f).unigram(EnglishText.START, -9f, -0.5f).unigram("hello", -1.3f, 0f).build().toByteArray()
        }

        val TYPING = Blobs { path ->
            when (path) {
                InputMethodCatalog.PINYIN_DATA -> ByteBuffer.wrap(pinyin)
                InputMethodCatalog.ENGLISH_DATA -> ByteBuffer.wrap(english)
                else -> throw FileNotFoundException(path)
            }
        }
    }
}

/** Started and ready; [firstRun] since AppPrefs outlives the sandbox. [beforeStart] for what must see the first event (eventFlow keeps no replay). */
fun startedHost(side: KotlinHost.EngineSide, firstRun: Boolean = true, beforeStart: (KotlinHost) -> Unit = {}): KotlinHost {
    if (firstRun) AppPrefs.getInstance().internal.firstRun.setValue(true)
    return KotlinHost(appContext, side).apply {
        beforeStart(this)
        start()
        until("the host ready") { isReady }
    }
}

/** The built-in table is an app asset, not on the JVM classpath, and no app path saves one: put where a user's is read, then reloaded. */
suspend fun KotlinHost.putPunctuationTable(home: File, entries: List<PunctuationMapEntry>) {
    File(home, "data/${PunctuationMaps.DIR}/punc.mb.zh_CN").apply { parentFile!!.mkdirs() }
        .writeBytes(PunctuationTable.write(entries.map { PunctuationTable.Entry(it.key, it.mapping, it.altMapping) }))
    reloadConfig()
}

/** Activates onBindInput's context first: the harness starts input without a binding, and focus needs one. Not started. */
fun keyboardOn(host: KotlinHost, api: HostApi = host) = KeyboardHarness(host = api, ready = host).also { h ->
    h.service.postFcitxJob { activate(1, "org.example.app") }
}

// events arrive on the host's thread, timers included, outside a case's own calls: read as a copy taken under the lock
// (iterating a synchronized list while the host added to it threw ConcurrentModificationException)
class HostLog<T> {
    private val items = ArrayList<T>()

    fun add(item: T) {
        synchronized(items) { items += item }
    }

    fun clear() = synchronized(items) { items.clear() }

    fun list(): List<T> = synchronized(items) { items.toList() }
}
