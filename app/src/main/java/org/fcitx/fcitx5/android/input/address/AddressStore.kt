/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.address

import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.learn.backup.AddressData
import org.fcitx.fcitx5.android.engine.rs.RustAddressBook
import org.fcitx.fcitx5.android.engine.rs.RustAddressLists

/** The learning backups use it on the fcitx thread, the bar and the settings on the main one. */
object AddressStore {

    private val keyboard get() = AppPrefs.getInstance().keyboard
    private val internal get() = AppPrefs.getInstance().internal

    private var listsRead: Pair<String, String>? = null
    private var lists = RustAddressLists()
    private var bookRead: Pair<String, String>? = null
    private var book = RustAddressBook.parse("", "")

    @Synchronized
    fun lists(): RustAddressLists {
        val raw = keyboard.emailSuffixes.getValue() to keyboard.urlSuffixes.getValue()
        if (raw != listsRead) {
            lists = RustAddressLists(raw.first, raw.second)
            listsRead = raw
        }
        return lists
    }

    @Synchronized
    fun book(): RustAddressBook {
        val raw = internal.addressCounts.getValue() to internal.rememberedAddresses.getValue()
        if (raw != bookRead) {
            book = RustAddressBook.parse(raw.first, raw.second)
            bookRead = raw
        }
        return book
    }

    @Synchronized
    fun save(book: RustAddressBook) {
        internal.addressCounts.setValue(book.countsText)
        internal.rememberedAddresses.setValue(book.addressesText)
    }

    /** What a field held before is not learned again. */
    @Volatile
    var forgotten = 0
        private set

    /** One step, so a restore's merge on the fcitx thread is not written over. */
    @Synchronized
    fun update(transform: (RustAddressBook) -> RustAddressBook) = save(transform(book()))

    fun learn(left: AddressLearning.Left) {
        if (!AppPrefs.getInstance().internal.useHabits.getValue()) return
        val remember = keyboard.rememberAddresses.getValue()
        update { it.left(left, lists(), remember) }
    }

    @Synchronized
    fun forget(transform: (RustAddressBook) -> RustAddressBook) {
        forgotten++
        update(transform)
    }

    /** As parsed, so bounded, whatever the prefs hold. */
    @Synchronized
    fun data() = book().let { AddressData(it.countsText, it.addressesText) }

    @Synchronized
    fun put(data: AddressData, merge: Boolean) {
        val theirs = RustAddressBook.parse(data.counts, data.addresses)
        update { if (merge) it.merged(theirs) else theirs }
    }

    fun setEmail(list: List<String>) = keyboard.emailSuffixes.setValue(AddressLists.serialize(list))

    fun setUrl(list: List<String>) = keyboard.urlSuffixes.setValue(AddressLists.serialize(list))
}
