/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data

import android.os.Handler
import android.os.HandlerThread
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.scene.theme.SoundFile
import org.fcitx.fcitx5.android.scene.theme.SoundKey
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import java.io.File

@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class ThemeSoundsTest {

    @get:Rule
    val tmp = TemporaryFolder()

    private val thread = HandlerThread("theme-sounds-test").apply { start() }
    private val sounds = ThemeSounds(Handler(thread.looper))

    @After
    fun stop() {
        thread.quit()
    }

    private fun idle() = shadowOf(thread.looper).idle()

    // a 100 ms 8-bit mono 8 kHz WAV of [data] zero samples (8-bit silence is 0x80)
    private fun wav(name: String, data: Int = 800): File {
        fun le(v: Int, n: Int) = ByteArray(n) { (v ushr (8 * it)).toByte() }
        val fmt = "fmt ".toByteArray() + le(16, 4) + le(1, 2) + le(1, 2) + le(8000, 4) + le(8000, 4) + le(1, 2) + le(8, 2)
        val body = "WAVE".toByteArray() + fmt + "data".toByteArray() + le(data, 4) + ByteArray(data)
        return tmp.newFile(name).apply { writeBytes("RIFF".toByteArray() + le(body.size, 4) + body) }
    }

    private fun loaded(vararg files: File) {
        val pool = sounds.currentPool!!
        files.forEach { shadowOf(pool).notifyPathLoaded(it.path, true) }
        idle()
    }

    @Test
    fun eachClassPlaysItsOwnOnceLoaded() {
        val letter = wav("letter.wav")
        val space = wav("space.wav")
        sounds.use("a") { ThemeSounds.Files(mapOf(SoundKey.LETTER to letter.path, SoundKey.SPACE to space.path)) }
        idle()
        assertEquals(setOf(SoundKey.LETTER, SoundKey.SPACE), sounds.given)
        // not loaded yet: the caller plays the system's click
        assertFalse(sounds.play(SoundKey.SPACE, 0.5f))
        loaded(letter, space)
        assertEquals(setOf(SoundKey.LETTER, SoundKey.SPACE), sounds.loaded)
        assertTrue(sounds.play(SoundKey.SPACE, 0.5f))
        idle()
        val pool = shadowOf(sounds.currentPool!!)
        assertTrue(pool.wasPathPlayed(space.path))
        assertFalse(pool.wasPathPlayed(letter.path))
        assertEquals(0.5f, pool.getPathPlaybacks(space.path).single().leftVolume)
    }

    @Test
    fun aLoadOfAPoolReplacedIsDropped() {
        val letter = wav("letter.wav")
        sounds.use("a") { ThemeSounds.Files(mapOf(SoundKey.LETTER to letter.path)) }
        idle()
        val old = sounds.currentPool!!
        // reimported (another stamp): a new pool, files read again
        var read = 0
        sounds.use("a2") { read++; ThemeSounds.Files(mapOf(SoundKey.LETTER to letter.path)) }
        idle()
        assertEquals(1, read)
        assertNotSame(old, sounds.currentPool)
        shadowOf(old).notifyPathLoaded(letter.path, true)
        idle()
        assertTrue(sounds.loaded.isEmpty())
        // the same again: nothing new
        val now = sounds.currentPool
        sounds.use("a2") { read++; ThemeSounds.Files(emptyMap()) }
        idle()
        assertEquals(1, read)
        assertSame(now, sounds.currentPool)
    }

    @Test
    fun aFailedLoadIsTheSystems() {
        val letter = wav("letter.wav")
        sounds.use("a") { ThemeSounds.Files(mapOf(SoundKey.LETTER to letter.path)) }
        idle()
        shadowOf(sounds.currentPool!!).notifyPathLoaded(letter.path, false)
        idle()
        assertFalse(sounds.play(SoundKey.LETTER, 1f))
    }

    @Test
    fun releasedHoldsNoPool() {
        val letter = wav("letter.wav")
        sounds.use("a") { ThemeSounds.Files(mapOf(SoundKey.LETTER to letter.path)) }
        idle()
        loaded(letter)
        sounds.release()
        idle()
        assertNull(sounds.currentPool)
        assertTrue(sounds.loaded.isEmpty())
        assertFalse(sounds.play(SoundKey.LETTER, 1f))
        // none wanted: none made
        sounds.use(null) { ThemeSounds.Files(emptyMap()) }
        idle()
        assertNull(sounds.currentPool)
    }

    @Test
    fun aFileTooBigOrNoSoundIsNotLoaded() {
        val big = tmp.newFile("big.wav").apply { writeBytes(ByteArray(100 * 1024 + 1)) }
        val long = wav("long.wav", data = 8008)
        val missing = File(tmp.root, "gone.wav")
        val good = wav("good.wav")
        sounds.use("a") {
            ThemeSounds.Files(mapOf(SoundKey.LETTER to big.path, SoundKey.SPACE to long.path, SoundKey.ENTER to missing.path, SoundKey.BACKSPACE to good.path))
        }
        idle()
        loaded(good)
        // only the good one loaded: the others play the system's click
        assertEquals(setOf(SoundKey.BACKSPACE), sounds.loaded)
        for (key in listOf(SoundKey.LETTER, SoundKey.SPACE, SoundKey.ENTER)) assertFalse(sounds.play(key, 1f))
    }

    @Test
    fun aPlayPostedBeforeThePoolIsReplacedIsDropped() {
        val letter = wav("letter.wav")
        sounds.use("a") { ThemeSounds.Files(mapOf(SoundKey.LETTER to letter.path)) }
        idle()
        loaded(letter)
        val old = sounds.currentPool!!
        // the sound thread held, so the play stays posted until the new ask
        shadowOf(thread.looper).pause()
        assertTrue(sounds.play(SoundKey.LETTER, 1f))
        // another theme asked for before the play ran
        sounds.use("b") { ThemeSounds.Files(mapOf(SoundKey.LETTER to letter.path)) }
        // nothing loaded till the new pool is built
        assertTrue(sounds.loaded.isEmpty())
        assertFalse(sounds.play(SoundKey.LETTER, 1f))
        shadowOf(thread.looper).unPause()
        idle()
        assertFalse(shadowOf(old).wasPathPlayed(letter.path))
        assertFalse(shadowOf(sounds.currentPool!!).wasPathPlayed(letter.path))
    }

    @Test
    fun aLoadOfTheOldPoolAfterANewAskIsNotLoaded() {
        val letter = wav("letter.wav")
        sounds.use("a") { ThemeSounds.Files(mapOf(SoundKey.LETTER to letter.path)) }
        idle()
        val old = sounds.currentPool!!
        // the old pool's load lands before the rebuild runs
        sounds.use("b") { ThemeSounds.Files(mapOf(SoundKey.LETTER to letter.path)) }
        shadowOf(old).notifyPathLoaded(letter.path, true)
        assertTrue(sounds.loaded.isEmpty())
        assertFalse(sounds.play(SoundKey.LETTER, 1f))
        idle()
        assertTrue(sounds.loaded.isEmpty())
    }

    // @Uat("ST-530")
    @Test
    fun aSingleKeysOwnIsPlayedOnceLoadedAndAFileOfSeveralIsLoadedOnce() {
        val shared = wav("c4.wav")
        val d = wav("d4.wav")
        sounds.use("a") { ThemeSounds.Files(mapOf(SoundKey.LETTER to shared.path), setOf(shared.path, d.path)) }
        idle()
        assertEquals(false, sounds.hasOwn(d.path))
        assertFalse(sounds.play(d.path, 1f))
        loaded(shared, d)
        assertEquals(true, sounds.hasOwn(d.path))
        // the same id under both names: loaded once
        assertTrue(sounds.play(d.path, 1f))
        assertTrue(sounds.play(shared.path, 1f))
        assertTrue(sounds.play(SoundKey.LETTER, 1f))
        idle()
        val pool = shadowOf(sounds.currentPool!!)
        assertEquals(1, pool.getPathPlaybacks(d.path).size)
        assertEquals(2, pool.getPathPlaybacks(shared.path).size)
        // another theme's: none of this one's left
        sounds.use("b") { ThemeSounds.Files(mapOf(SoundKey.LETTER to shared.path)) }
        idle()
        assertNull(sounds.hasOwn(d.path))
        assertFalse(sounds.play(d.path, 1f))
    }

    // a restored pack was never imported
    @Test
    fun filesPastTheLimitsAreNotLoaded() {
        val files = (0..SoundFile.MAX_FILES).map { wav("k$it.wav") }
        sounds.use("a") { ThemeSounds.Files(emptyMap(), files.mapTo(LinkedHashSet()) { it.path }) }
        idle()
        loaded(*files.dropLast(1).toTypedArray())
        // what the shadow says of a file never asked for
        assertThrows(IllegalArgumentException::class.java) { loaded(files.last()) }
        assertEquals(true, sounds.hasOwn(files[SoundFile.MAX_FILES - 1].path))
        assertEquals(false, sounds.hasOwn(files.last().path))
    }
}
