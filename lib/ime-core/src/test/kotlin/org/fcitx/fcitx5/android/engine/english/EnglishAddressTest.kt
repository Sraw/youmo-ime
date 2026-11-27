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
import org.junit.Test

class EnglishAddressTest {

    private val data = EnglishDecoderTest.data()

    private fun session() = EnglishSession(data)

    private fun EnglishSession.type(text: String): Snapshot = text.map { apply(Action.Key(it)) }.last()

    // a plain text field (no email type): the dot of me@teh.com is the address's, as its @ is
    @Test
    fun aDotInsideAnAddressIsTypedAsItIs() {
        val email = session()
        email.type("me")
        assertFalse(email.apply(Action.Key('@')).handled)
        email.type("teh")
        val dot = email.apply(Action.Key('.'))
        assertEquals("teh", dot.commit)
        assertFalse(dot.handled)
        // the address's last word as typed too, space ending it: me@qq.cn is not me@qq.can
        email.type("com")
        assertEquals("com ", email.apply(Action.Key(' ')).commit)
        val ended = session()
        ended.apply(Action.Context("me@x."))
        ended.type("teh")
        assertEquals("teh ", ended.apply(Action.Key(' ')).commit)
        // the session's own space after a word picked or spaced inside one is taken back, none put after
        val spaced = session()
        spaced.apply(Action.Context("mail me@"))
        spaced.type("hello")
        spaced.apply(Action.Key(' '))
        val stop = spaced.apply(Action.Key('.'))
        assertEquals(".", stop.commit)
        assertEquals(1, stop.deleteBefore)
        for (before in listOf("see https://", "see www.")) {
            val url = session()
            url.apply(Action.Context(before))
            url.type("teh")
            assertEquals(before, "teh", url.apply(Action.Key('.')).commit)
        }
        val www = session()
        www.type("www")
        assertFalse(www.apply(Action.Key('.')).handled)
        // outside one: a sentence's full stop and space as before
        val sentence = session()
        sentence.apply(Action.Context("me@x.com said "))
        sentence.type("teh")
        assertEquals("the. ", sentence.apply(Action.Key('.')).commit)
    }

    @Test
    fun aGlideAfterAnAddresssDotHasNoSpaceBefore() {
        val s = EnglishSession(data).apply { apply(Action.Context("mail me@x.")) }
        assertEquals("hello ", s.glided("helo").commit)
        val sentence = EnglishSession(data).apply { apply(Action.Context("I see.")) }
        assertEquals(" hello ", sentence.glided("helo").commit)
    }
}
