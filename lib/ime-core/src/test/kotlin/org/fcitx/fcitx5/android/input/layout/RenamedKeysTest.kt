/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.layout

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.input.keys.KeyLists
import org.fcitx.fcitx5.android.input.keys.UserList
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.scene.keys.KeyId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

// a theme pack's keys renamed as its layout is made the user's: the settings copied, the old kept
class RenamedKeysTest {
    private val renames = mapOf("fn/mine" to "t1234abcd-k18/r1c1", "g18/nope" to "t1234abcd-k18/r1c3")

    @Test
    @Uat("ST-193")
    fun swipesAreCopiedEachWayApart() {
        val up = SwipeSlot.Text("hi")
        val text = SwipeSlots.Default.with("fn/mine", true, up).with("g18/nope", false, SwipeSlot.Empty).serialize()
        val out = SwipeSlots.parse(RenamedKeys.keySwipes(text, renames)!!)
        assertEquals(up, out.resolve("t1234abcd-k18/r1c1", true))
        assertEquals(false, out.isSet("t1234abcd-k18/r1c1", false))
        assertEquals(SwipeSlot.Empty, out.resolve("t1234abcd-k18/r1c3", false))
        assertEquals(up, out.resolve("fn/mine", true))
        // one the new name has: the user's
        val own = SwipeSlots.Default.with("fn/mine", true, up).with("t1234abcd-k18/r1c1", true, SwipeSlot.Text("mine"))
        assertNull(RenamedKeys.keySwipes(own.serialize(), renames))
        // none set, or none: nothing
        assertNull(RenamedKeys.keySwipes("", renames))
        assertNull(RenamedKeys.keySwipes(null, renames))
    }

    // as the board crate's
    @Test
    @Uat("KB-393")
    fun aLaterVersionsCommandGoesAlongToTheNewName() {
        val q = mapOf("full/q" to "own/q")
        assertEquals(
            "@1\tfirst-up\nfull/q.up\tnext_thing\nfull/q.up.look\ttext\nown/q.up\tnext_thing\nown/q.up.look\ttext",
            RenamedKeys.keySwipes("@1\tfirst-up\nfull/q.up\tnext_thing\nfull/q.up.look\ttext", q),
        )
        assertNull("the user's own", RenamedKeys.keySwipes("@1\tfirst-up\nfull/q.up\tnext_thing\nown/q.up\tnone", q))
        assertNull("a later version's too", RenamedKeys.keySwipes("@1\tfirst-up\nfull/q.up\tnone\nown/q.up\tnext_thing", q))
    }

    @Test
    fun aNewInstallIsMarkedSoTheFullKeyboardsLaterSettingsAreNotCopied() {
        val (l, s) = RenamedKeys.luan17(KeyLists.HEADER, null)
        assertEquals(setOf(RenamedKeys.LUAN17_COPIED), KeyLists.parse(l)!!.copied)
        assertEquals(setOf(RenamedKeys.LUAN17_COPIED), SwipeSlots.parse(s!!).copied)
        // a later version's left as it is
        assertEquals(null to null, RenamedKeys.luan17("@4\nfull/h\tset\t*\th", "@2\tx"))
    }

    @Test
    fun theMarkOutlivesEveryChangeAndARenamedPack() {
        val marked = KeyLists.parse(KeyLists.Empty.copied("luan17").serialize())!!
        assertEquals(setOf("luan17"), marked.copied)
        assertEquals(setOf("luan17"), marked.with(KeyId("full/a"), UserList(false, listOf("x")), null).without(listOf(KeyId("full/a"))).cleared().copied)
        val renamed = RenamedKeys.keyLists(marked.with(KeyId("fn/mine"), UserList(false, listOf("x")), null).serialize(), renames)
        assertEquals(setOf("luan17"), KeyLists.parse(renamed)!!.copied)
        val slots = SwipeSlots.parse(SwipeSlots.Default.copied("luan17").serialize())
        assertEquals(setOf("luan17"), slots.with("fn/mine", true, SwipeSlot.Empty).without(listOf("fn/mine")).flippedAll(emptyList()).applied(slots.orientation).copied)
        val renamedSlots = RenamedKeys.keySwipes(slots.with("full/q", true, SwipeSlot.Text("x")).serialize(), mapOf("full/q" to "t1234abcd-k18/r1c1"))
        assertEquals(setOf("luan17"), SwipeSlots.parse(renamedSlots!!).copied)
    }
}
