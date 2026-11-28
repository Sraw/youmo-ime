/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.english

import org.fcitx.fcitx5.android.engine.english.GlideDecoderTest.Companion.glided
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Snapshot
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** An email or web address typed in a plain text field (an email or URL field types its keys as they are). */
class EnglishAddressTest {

    private val data = EnglishDecoderTest.data()

    private fun session(user: EnglishUser = EnglishUser()) = EnglishSession(data, user = user).apply { apply(Action.Context("")) }

    // every key as the keyboard sends it; what the session leaves to the app is the app's to type
    private fun EnglishSession.keys(text: String): Snapshot = text.map { apply(Action.Key(it)) }.last()

    @Test
    fun aDotInAnEmailEndsTheWordAsTypedWithNoSpace() {
        val s = session()
        s.keys("me")
        assertFalse(s.apply(Action.Key('@')).handled)
        s.keys("teh")
        val dot = s.apply(Action.Key('.'))
        assertEquals("teh", dot.commit)
        assertFalse(dot.handled)
    }

    @Test
    fun anAddresssWordIsNeitherCorrectedNorLearned() {
        val user = EnglishUser()
        val s = session(user)
        s.keys("me@qq.")
        // the word as typed is leftmost, as space commits it: me@qq.cn is not me@qq.can
        assertEquals("teh", s.keys("teh").candidates.first())
        assertEquals("teh ", s.apply(Action.Key(' ')).commit)
        assertEquals(0f, user.count("teh"), 0f)
        assertEquals(0f, user.count("qq"), 0f)
        // nor paired with the name before the @, in an e-mail field as anywhere
        assertEquals(emptySet<String>(), user.followers("me"))
        // outside one, as ever
        val t = session(user)
        assertEquals("the", t.keys("teh").candidates.first())
        t.apply(Action.Key(' '))
        assertTrue(user.count("the") > 0f)
    }

    @Test
    fun theOwnSpaceTakenBackInsideAnAddressLeavesItOne() {
        val s = session()
        val offered = s.keys("me@hel").candidates
        assertEquals("help ", s.apply(Action.Pick(offered.indexOf("help"))).commit)
        val dot = s.apply(Action.Key('.'))
        assertEquals(".", dot.commit)
        assertEquals(1, dot.deleteBefore)
        // still the address after it: me@help.co.uk
        s.keys("teh")
        val second = s.apply(Action.Key('.'))
        assertEquals("teh", second.commit)
        assertFalse(second.handled)
        s.keys("teh")
        assertEquals("teh ", s.apply(Action.Key(' ')).commit)
    }

    @Test
    fun aWebAddressTypedByKeysIsOne() {
        val https = session()
        assertEquals("https: ", https.keys("https:").commit)
        assertEquals(1, https.apply(Action.Key('/')).deleteBefore)
        https.keys("/teh")
        assertEquals("teh", https.apply(Action.Key('.')).commit)
        val www = session()
        www.keys("www")
        assertFalse(www.apply(Action.Key('.')).handled)
        www.keys("teh")
        assertEquals("teh", www.apply(Action.Key('.')).commit)
    }

    @Test
    fun aLongWebAddressIsOneToItsEnd() {
        val s = session()
        s.keys("https:")
        s.keys("//example.com/docs/getting-started/reference/install")
        val dot = s.apply(Action.Key('.'))
        assertEquals("install", dot.commit)
        assertFalse(dot.handled)
    }

    @Test
    fun theAddressEndsAtASpaceAnAtDeletedOrTheCursorMoved() {
        val spaced = session()
        spaced.keys("me@qq.com ")
        assertEquals("the. ", spaced.keys("teh.").commit)
        val deleted = session()
        deleted.keys("me@")
        assertFalse(deleted.apply(Action.Backspace).handled)
        assertEquals("the. ", deleted.keys("teh.").commit)
        val moved = session()
        moved.keys("me@")
        moved.apply(Action.Context("I see "))
        assertEquals("the. ", moved.keys("teh.").commit)
        // Chinese typed up to the address's end is no part of it
        val chinese = session()
        chinese.apply(Action.Context("邮箱me@qq.com好的"))
        assertEquals("the. ", chinese.keys("teh.").commit)
    }

    // the dot there is the address's: no space after a sentence ending in one, the user types it
    @Test
    fun aSentenceEndingInAnAddressGetsNoSpaceAfterItsDot() {
        val s = session()
        s.apply(Action.Context("write to me@qq."))
        s.keys("com")
        val dot = s.apply(Action.Key('.'))
        assertEquals("com", dot.commit)
        assertFalse(dot.handled)
    }

    @Test
    fun anotherGlidedWordPickedInsideAnAddressIsPartOfIt() {
        val user = EnglishUser()
        val s = EnglishSession(data, user = user).apply { apply(Action.Context("mail me@x.")) }
        val shown = s.glided("helo")
        assertEquals("hello ", shown.commit)
        val picked = s.apply(Action.Pick(shown.candidates.indexOf("help")))
        assertEquals("help ", picked.commit)
        assertEquals(0f, user.count("help"), 0f)
        val dot = s.apply(Action.Key('.'))
        assertEquals(".", dot.commit)
        assertEquals(1, dot.deleteBefore)
    }

    @Test
    fun aGlideAfterAnAddresssDotHasNoSpaceBefore() {
        val s = EnglishSession(data).apply { apply(Action.Context("mail me@x.")) }
        assertEquals("hello ", s.glided("helo").commit)
        val sentence = EnglishSession(data).apply { apply(Action.Context("I see.")) }
        assertEquals(" hello ", sentence.glided("helo").commit)
    }
}
