/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.clipboard.db

import android.content.ClipData
import android.content.ClipDescription
import android.os.Build
import android.os.PersistableBundle
import androidx.room.ColumnInfo
import androidx.room.Entity
import androidx.room.PrimaryKey
import org.fcitx.fcitx5.android.utils.timestamp

@Entity(tableName = ClipboardEntry.TABLE_NAME)
data class ClipboardEntry(
    @PrimaryKey(autoGenerate = true)
    val id: Int = 0,
    val text: String,
    // 0.6.2 and before read this column as 置顶: renamed, their restore of a newer backup would drop the clipboard
    @ColumnInfo(name = "pinned")
    val favorite: Boolean = false,
    @ColumnInfo(defaultValue = "-1")
    val timestamp: Long = System.currentTimeMillis(),
    @ColumnInfo(defaultValue = ClipDescription.MIMETYPE_TEXT_PLAIN)
    val type: String = ClipDescription.MIMETYPE_TEXT_PLAIN,
    @ColumnInfo(defaultValue = "0")
    val deleted: Boolean = false,
    @ColumnInfo(defaultValue = "0")
    val sensitive: Boolean = false
) {
    companion object {
        const val TABLE_NAME = "clipboard"

        internal val IS_SENSITIVE = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            ClipDescription.EXTRA_IS_SENSITIVE
        } else {
            "android.content.extra.IS_SENSITIVE"
        }

        fun clipOf(text: String, sensitive: Boolean): ClipData = ClipData.newPlainText("", text).apply {
            if (sensitive) description.extras = PersistableBundle().apply { putBoolean(IS_SENSITIVE, true) }
        }

        fun fromClipData(
            clipData: ClipData,
            transformer: ((String) -> String)? = null
        ): ClipboardEntry? {
            val desc = clipData.description
            // the first item only, deliberately: a clip of several (files copied in a file manager, a few apps'
            // multi-part copies) is kept as what a paste of plain text gives first, its type the first's
            val item = clipData.getItemAt(0) ?: return null
            val str = item.text?.toString() ?: return null
            val sensitive = desc.extras?.getBoolean(IS_SENSITIVE) ?: false
            return ClipboardEntry(
                text = if (transformer != null) transformer(str) else str,
                timestamp = clipData.timestamp(),
                type = (if (desc.mimeTypeCount > 0) desc.getMimeType(0) else null) ?: ClipDescription.MIMETYPE_TEXT_PLAIN,
                sensitive = sensitive
            )
        }
    }
}