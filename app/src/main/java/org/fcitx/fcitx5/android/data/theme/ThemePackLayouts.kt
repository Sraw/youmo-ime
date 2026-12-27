/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.theme

import android.content.Context
import org.fcitx.fcitx5.android.data.layout.CustomKeyboards
import org.fcitx.fcitx5.android.engine.rs.Answer
import org.fcitx.fcitx5.android.engine.rs.LayoutDrawn
import org.fcitx.fcitx5.android.engine.rs.SceneFiles
import org.fcitx.fcitx5.android.input.keyboard.canvas.BuiltInLayouts
import org.fcitx.fcitx5.android.input.keyboard.canvas.LayoutSource
import org.fcitx.fcitx5.android.input.theme.ThemeAssetLimits
import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.layout.Fragment
import org.fcitx.fcitx5.android.scene.layout.Include
import org.fcitx.fcitx5.android.scene.layout.Key
import org.fcitx.fcitx5.android.scene.layout.KeyAttrs
import org.fcitx.fcitx5.android.scene.layout.KeyData
import org.fcitx.fcitx5.android.scene.layout.Layout
import org.fcitx.fcitx5.android.scene.layout.LayoutCheck
import org.fcitx.fcitx5.android.scene.layout.PackLayouts
import org.fcitx.fcitx5.android.scene.layout.Row
import java.io.File

/** Only replaces keyboards the user does not pick among their own; one less typable than the app's is not taken. */
class ThemePackLayouts(private val context: Context, private val pack: Theme.Pack) : LayoutSource {

    override val key: String get() = "$PREFIX${pack.file}@${pack.stamp}"

    override fun text(id: String): String? = read(File(pack.dir, ThemePackFiles.LAYOUTS), id)

    /** Held to what the app's [id] must have to be typed on; its held and swiped actions are the app keys' (主题只管外观). */
    override fun drawn(id: String): Answer<LayoutDrawn>? = drawn(File(pack.dir, ThemePackFiles.LAYOUTS), id)

    /** [ignored]: held/swiped actions not taken; [listed]: the layouts 「一起导入」 would make, [lacking] what those lack. */
    class Report(
        val used: List<String>,
        val unused: List<Pair<String, String>>,
        val commits: Int,
        val ignored: Int = 0,
        val listed: List<String> = emptyList(),
        val listedCommits: Int = 0,
        val replaced: List<String> = emptyList(),
        val notFitting: Int = 0,
        val lacking: List<Pair<String, List<LayoutCheck.Finding>>> = emptyList(),
    ) {
        fun listing(replaced: List<String>, notFitting: Int) = Report(used, unused, commits, ignored, listed, listedCommits, replaced, notFitting, lacking)
    }

    companion object {
        const val PREFIX = "theme:"
        private const val BOM = "\uFEFF"

        fun current(context: Context): LayoutSource =
            (ThemeManager.activeOrNull as? Theme.Pack)?.let { ThemePackLayouts(context, it) } ?: BuiltInLayouts(context)

        /** Only ids a pack replaces, within the limit, BOM stripped. */
        fun read(dir: File, id: String): String? {
            if (!PackLayouts.replaces(id)) return null
            val file = File(dir, "$id.xml")
            if (!file.isFile || file.length() > ThemeAssetLimits.MAX_LAYOUT_BYTES) return null
            return PackLayouts.aliased(id, file.readText().removePrefix(BOM))
        }

        /** The texts of those a pack's layouts include. */
        fun fragments(dir: File): Map<String, String> = PackLayouts.FRAGMENTS.mapNotNull { src -> read(dir, src)?.let { src to it } }.toMap()

        /** Null where the pack in [dir] stands for no board of the app's by [id]. */
        fun drawn(dir: File, id: String): Answer<LayoutDrawn>? =
            read(dir, id)?.let { SceneFiles.layoutDrawn(id, it, SceneFiles.From.PACK, CustomKeyboards.appVersion, fragments(dir)) }

        fun commits(layout: Layout, fragments: Map<String, Fragment>): Int = commits(
            listOf(layout.defaults) + fragments.values.map { it.defaults },
            layout.parts.filterIsInstance<Row>() + fragments.values.flatMap { it.rows },
        )

        private fun commits(defaults: List<KeyAttrs>, rows: List<Row>): Int {
            fun of(a: KeyAttrs) = a.actions.values.count { it.startsWith("commit:") }
            val keys = rows.flatMap { it.cells }.filterIsInstance<Key>()
            return defaults.sumOf(::of) + rows.sumOf { of(it.defaults) } +
                keys.sumOf { k ->
                    of(k.attrs) + k.variants.sumOf { of(it.attrs) } + k.menu.count { it.action.startsWith("commit:") } +
                        k.popup?.items.orEmpty().count { it.second?.startsWith("commit:") == true }
                }
        }

        private sealed interface Taken {
            class Yes(val drawn: LayoutDrawn.Done) : Taken

            /** [why] null for a fragment (told unless a used keyboard includes it). */
            class Not(val why: String?) : Taken
        }

        private fun taken(dir: File, id: String): Taken = when (val a = drawn(dir, id)) {
            null -> Taken.Not(if (PackLayouts.replaces(id)) "does not read" else "not a keyboard of the app")
            Answer.NoLibrary -> Taken.Not("the engine library is not loaded")
            is Answer.Broken -> Taken.Not(a.why)
            is Answer.Of -> when (val d = a.value) {
                is LayoutDrawn.Done -> Taken.Yes(d)
                is LayoutDrawn.Not -> Taken.Not(d.why.takeIf { it != LayoutDrawn.A_FRAGMENT })
            }
        }

        fun report(
            dir: File,
            files: List<String>,
            listed: List<Pair<String, PackLayouts.Converted>> = emptyList(),
        ): Report {
            val used = ArrayList<String>()
            val unused = ArrayList<Pair<String, String>>()
            // each counted once (k14 and k18 share the bottom row)
            val included = HashMap<String, Fragment>()
            val ignored = HashSet<KeyData.Ignored>()
            var commits = 0
            var listedCommits = 0
            val ids = files.map { it.removeSuffix(".xml") }
            val made = listed.toMap()
            val inList = HashSet<String>()
            for (id in ids) {
                val c = made[id]
                // a listed one took the bottom row in: no fragment unused
                if (c is PackLayouts.Converted.Done) {
                    inList += includes(File(dir, "$id.xml"))
                    listedCommits += c.commits.size
                }
                if (c is PackLayouts.Converted.Not) unused += id to c.why
                if (c != null) continue
                when (val r = taken(dir, id)) {
                    is Taken.Not -> r.why?.let { unused += id to it }
                    is Taken.Yes -> {
                        used += id
                        commits += commits(r.drawn.layout, emptyMap())
                        ignored += r.drawn.ignored
                        r.drawn.fragments.filterKeys { read(dir, it) != null }.forEach { (src, f) -> included[src] = f }
                    }
                }
            }
            commits += included.values.sumOf { f -> commits(listOf(f.defaults), f.rows) }
            ids.filter { it !in used && it !in included && it !in inList && it !in made && unused.none { u -> u.first == it } }
                .forEach { unused += it to "a fragment no keyboard of the pack includes" }
            // in the order made, not the files'
            val done = listed.filter { it.first in ids }.mapNotNull { it.second as? PackLayouts.Converted.Done }
            val lacking = done.mapNotNull { d -> d.problems.filter { it.key == "lacks" }.takeIf { it.isNotEmpty() }?.let { d.name to it } }
            return Report(used, unused, commits, ignored.size, done.map { it.name }, listedCommits, lacking = lacking)
        }

        private fun includes(file: File): List<String> {
            val text = file.takeIf { it.isFile && it.length() <= ThemeAssetLimits.MAX_LAYOUT_BYTES }?.readText()?.removePrefix(BOM) ?: return emptyList()
            return (SceneFiles.layoutRead(text).orNull() as? Parsed.Ok)?.value?.parts?.filterIsInstance<Include>()?.map { it.src }.orEmpty()
        }
    }
}
