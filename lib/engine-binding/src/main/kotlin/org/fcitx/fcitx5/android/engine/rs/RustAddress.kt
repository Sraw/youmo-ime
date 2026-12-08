/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.input.address.AddressBook
import org.fcitx.fcitx5.android.input.address.AddressField
import org.fcitx.fcitx5.android.input.address.AddressLearning
import org.fcitx.fcitx5.android.input.address.AddressLearning.Left
import org.fcitx.fcitx5.android.input.address.AddressLists
import org.fcitx.fcitx5.android.input.address.AddressSuggestion
import org.fcitx.fcitx5.android.input.address.AddressSuggestions
import org.fcitx.fcitx5.android.input.address.RememberedAddress

// The address suggestions by the board crate's `address_book`, `address_learning` and `address_suggestions` through
// panel_door.rs, as ime-core's of each name.

/** The user's suffixes of the settings' two texts, as [AddressLists.parse] reads them; on any thread. As written where the library did not load: the settings page saves them back. */
class RustAddressLists(val emailText: String = AddressLists.serialize(AddressLists.DEFAULT_EMAIL), val urlText: String = AddressLists.serialize(AddressLists.DEFAULT_URL)) {
    val email: List<String>
    val url: List<String>

    init {
        val read = KeyPolicyDoor.ask(150) { text(emailText).text(urlText) }
        email = if (read != null) List(read.number()) { read.text()!! } else emailText.lines().filter { it.isNotEmpty() }
        url = read?.all { text()!! } ?: urlText.lines().filter { it.isNotEmpty() }
    }

    companion object {
        /** [AddressLists.emailEntry]. */
        fun emailEntry(typed: String): String? = KeyPolicyDoor.ask(151) { text(typed) }?.text()

        /** [AddressLists.urlEntry]. */
        fun urlEntry(typed: String): String? = KeyPolicyDoor.ask(152) { text(typed) }?.text()
    }
}

/** [AddressBook] as its two settings keep it, read and bounded; on any thread. Where the library did not load it stays as it is. */
class RustAddressBook private constructor(val countsText: String, val addressesText: String, val addresses: List<RememberedAddress>) {
    private fun changed(op: Int, values: Packed.() -> Unit): RustAddressBook = read(op) { text(countsText).text(addressesText).values() } ?: this

    /** [AddressBook.left]. */
    fun left(left: Left, lists: RustAddressLists, remember: Boolean): RustAddressBook =
        changed(154) { number(left.field.ordinal).text(left.text).text(lists.emailText).text(lists.urlText).flag(remember).text(left.started) }

    /** [AddressBook.forget]. */
    fun forget(address: String): RustAddressBook = changed(155) { text(address) }

    /** [AddressBook.forgetAddresses]. */
    fun forgetAddresses(): RustAddressBook = changed(156) {}

    /** [AddressBook.merged]. */
    fun merged(other: RustAddressBook): RustAddressBook = changed(157) { text(other.countsText).text(other.addressesText) }

    companion object {
        private fun read(op: Int, values: Packed.() -> Unit): RustAddressBook? =
            KeyPolicyDoor.ask(op, values)?.run { RustAddressBook(text()!!, text()!!, all { number().let { n -> RememberedAddress(text()!!, n) } }) }

        /** [AddressBook.parse]. */
        fun parse(counts: String, addresses: String): RustAddressBook = read(153) { text(counts).text(addresses) } ?: RustAddressBook(counts, addresses, emptyList())
    }
}

/** [AddressSuggestions] of the lists and the book, which stay on Rust's side: a key typed in an address sends what is round the cursor; main thread only. None where the library did not load. */
class RustAddressSuggestions(val lists: RustAddressLists, val book: RustAddressBook) {
    private val kept = KeyPolicyDoor.Kept(60) { text(lists.emailText).text(lists.urlText).text(book.countsText).text(book.addressesText) }

    /** [AddressSuggestions.suggest]; [remembers] false: the book's counts alone; [habits] false: no book. */
    @Suppress("LongParameterList")
    fun suggest(field: AddressField, before: String, after: String, habits: Boolean, remembers: Boolean, read: Int): List<AddressSuggestion> =
        kept.call(0) { number(field.ordinal).text(before).text(after).flag(habits).flag(remembers).number(read) }
            ?.all { AddressSuggestion(text()!!, text()!!, number(), number(), number()) }.orEmpty()
}

/** [AddressLearning]; main thread only. What a field held is kept here until another starts: the rule asks only its first text read and its last. Nothing is learned where the library did not load. */
class RustAddressLearning {
    private val kept = KeyPolicyDoor.Kept(61)

    private class Read(val text: String?)

    private var first: Read? = null
    private var last: Read? = null
    private var learns = false

    private fun Packed.read(text: String?, read: Boolean) = flag(read).text(text)

    // its field's, then none
    private fun Packed.seen() = apply {
        val all = listOfNotNull(first, last.takeIf { it !== first })
        number(all.size)
        all.forEach { read(it.text, true) }
        first = null
        last = null
    }

    private fun Packed.Reader.left(): Left? = number().let { f -> if (f < 0) null else Left(AddressField.entries[f], text()!!, text()!!) }

    /** [AddressLearning.start]. */
    @Suppress("LongParameterList")
    fun start(name: String, field: AddressField?, learns: Boolean, text: String?, read: Boolean = true, cleared: Int = 0): Left? {
        this.learns = learns && field != null
        return kept.call(0) { seen().text(name).number(if (learns && field != null) field.ordinal else -1).read(text, read).number(cleared) }?.left()
    }

    /** [AddressLearning.seen]; nothing is kept of a field not learned from. */
    fun seen(text: String?, read: Boolean = true) {
        if (!learns || !read) return
        val now = Read(text)
        if (first == null) first = now
        last = now
    }

    /** [AddressLearning.end]. */
    fun end(cleared: Int = 0): Left? {
        learns = false
        return kept.call(1) { seen().number(cleared) }?.left()
    }
}
