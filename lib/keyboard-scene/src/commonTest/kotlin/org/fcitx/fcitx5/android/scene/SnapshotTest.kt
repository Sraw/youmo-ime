/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene

import org.fcitx.fcitx5.android.scene.Fixtures.ok
import org.fcitx.fcitx5.android.scene.engine.BarLook
import org.fcitx.fcitx5.android.scene.engine.BarSample
import org.fcitx.fcitx5.android.scene.engine.Env
import org.fcitx.fcitx5.android.scene.engine.MarkContent
import org.fcitx.fcitx5.android.scene.engine.SceneBuilder
import org.fcitx.fcitx5.android.scene.engine.Shift
import org.fcitx.fcitx5.android.scene.keys.ScrollDefaults
import org.fcitx.fcitx5.android.scene.theme.Cascades
import org.fcitx.fcitx5.android.scene.theme.Theme
import org.fcitx.fcitx5.android.scene.theme.ThemeReader
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** Written so (FacadeShotsTest) that the theme maker's library's tests make the same one. */
data class ThemeSource(val file: String, val styles: List<String> = emptyList(), val fonts: String = "") {
    val text: String
        get() = if (styles.isEmpty() && fonts.isEmpty()) {
            testData(file)
        } else {
            testData(file).replace("</colors>", "</colors>$fonts").replace("</theme>", styles.joinToString("\n", postfix = "\n</theme>"))
        }

    val theme: Theme get() = read.getOrPut(this) { ThemeReader.theme(text).ok() }

    companion object {
        val LIGHT = ThemeSource("material-light.xml")
        val DARK = ThemeSource("material-dark.xml")
        private val read = HashMap<ThemeSource, Theme>()
    }
}

class Shot(val name: String, val board: String, val env: Env, val theme: ThemeSource = ThemeSource.LIGHT) {
    val scene: Scene by lazy { Forms.scene(board, env, theme.theme) }
}

class PopupShot(val name: String, val env: Env, val ask: PopupAsk, val theme: ThemeSource = ThemeSource.LIGHT) {
    val scene: Scene by lazy { ask.scene(SceneBuilder(theme.theme, env, FakeMeasurer), env) }
}

class BarShot(val name: String, make: () -> Scene) {
    val scene: Scene by lazy(make)
}

object Shots {
    val everyForm: List<Shot> = Forms.boards.flatMap { board ->
        Forms.all.map { (form, env) -> Shot("$board-$form", board, Forms.env(board, env)) }
    }

    private val othersForms = setOf("block", "split", "landscape")

    val forms: List<Shot> = everyForm.filter { it.board == "qwerty" || it.name.removePrefix("${it.board}-") in othersForms }

    private val scrollDefaults = ScrollDefaults.IDS.associateWith { ScrollDefaults.of(it).orEmpty() }

    val states: List<Shot> by lazy {
        val block = Forms.block
        fun on(board: String, change: (Env) -> Env) = change(Forms.env(board, block))
        listOf(
            Shot("qwerty-dark", "qwerty", on("qwerty") { it.copy(dark = true) }, ThemeSource.DARK),
            Shot("qwerty-dark-flat", "qwerty", Forms.env("qwerty", Forms.flat).copy(dark = true), ThemeSource.DARK),
            Shot(
                "qwerty-table-looking-up", "qwerty",
                on("qwerty") { it.copy(input = it.input.copy(ime = "table", table = "erbi", composing = true, lookingUp = true, tableLookUp = true)) },
            ),
            Shot(
                "qwerty-table-roots", "qwerty",
                on("qwerty") {
                    it.copy(
                        input = it.input.copy(ime = "table", table = "wbx", roots = true),
                        texts = it.texts.copy(
                            alts = Fixtures.qwertyAlts.keys.associate { k -> "full/$k" to k },
                            other = Fixtures.qwertyAlts.keys.associate { k -> "root:$k" to k } +
                                mapOf("root:g" to "王一\n五戋", "root:f" to "土士二干\n十寸雨", "root:q" to "金", "root:y" to "言文方"),
                        ),
                        marks = it.marks.copy(shortcuts = it.marks.shortcuts + Fixtures.qwertyAlts.keys.map { k -> "full/$k:up" to MarkContent.Symbol(k) }),
                    )
                },
            ),
            // 五笔 typing a code: ⇧ in place of 拼, which it has not; shifted, the letters themselves
            Shot(
                "qwerty-table-wubi-shifted", "qwerty",
                on("qwerty") { it.copy(input = it.input.copy(ime = "table", table = "wbx", composing = true, roots = true), shift = Shift.Once) },
            ),
            Shot(
                "qwerty-shuangpin-semicolon", "qwerty",
                on("qwerty") { it.copy(input = it.input.copy(ime = "shuangpin", schemeTypes = setOf("semicolon"))) },
            ),
            Shot("qwerty-caps-lock", "qwerty", on("qwerty") { it.copy(shift = Shift.Lock) }),
            Shot("nine-english-shifted", "nine", on("nine") {
                it.copy(input = it.input.copy(ime = "english"), shift = Shift.Once, texts = it.texts.copy(punctuation = emptyMap()))
            }),
            Shot("nine-composing", "nine", on("nine") { it.copy(input = it.input.copy(composing = true)) }),
            Shot(
                "k18-shuangpin-semicolon", "k18",
                on("k18") { it.copy(input = it.input.copy(ime = "shuangpin", schemeTypes = setOf("semicolon"))) },
            ),
            Shot("k14-url", "k14", on("k14") { it.copy(input = it.input.copy(field = "url")) }),
            Shot("zhuyin-nine-composing", "zhuyin-nine", on("zhuyin-nine") { it.copy(input = it.input.copy(composing = true)) }),
            Shot("symbols-locked", "symbols", on("symbols") { it.copy(states = mapOf("lock" to setOf(KeyState.Locked))) }),
            Shot("number-locked", "number", on("number") { it.copy(states = mapOf("lock" to setOf(KeyState.Locked))) }),
            Shot("expanded-side-backspace-top", "expanded-side", on("expanded-side") { it.copy(input = it.input.copy(underBackspaceOnTop = true)) }),
            Shot(
                "expanded-bottom-tones", "expanded-bottom",
                on("expanded-bottom") { it.copy(input = it.input.copy(composing = true, filterKinds = true, filterStrokes = true, filterTones = true)) },
            ),
            Shot(
                "expanded-bottom-strokes-singles", "expanded-bottom",
                on("expanded-bottom") { it.copy(input = it.input.copy(composing = true, filterKinds = true, filterStrokes = true, filterSingles = true)) },
            ),
            Shot("expanded-bottom-table", "expanded-bottom", on("expanded-bottom") { it.copy(input = it.input.copy(composing = true, filterStrokes = true)) }),
            Shot("expanded-bottom-stroke", "expanded-bottom", on("expanded-bottom") { it.copy(input = it.input.copy(composing = true, filterSingles = true)) }),
            Shot("expanded-bottom-predicting", "expanded-bottom", on("expanded-bottom") { it }),
        ) +
            // the columns' items as the app passes them: drawn
            Shot("number-items-full", "number", on("number") { it.copy(input = it.input.copy(pad = "full"), scrollItems = scrollDefaults) }) +
            Shot("nine-items", "nine", on("nine") { it.copy(scrollItems = scrollDefaults) })
    }

    val looks: List<Shot> by lazy {
        val block = Forms.env("qwerty", Forms.block)
        listOf(
            Shot("qwerty-align-top-left", "qwerty", block, styled("<style select=\"key\" align=\"top-left\"/>")),
            Shot("qwerty-align-top-center", "qwerty", block, styled("<style select=\"key\" align=\"top-center\"/>")),
            Shot("nine-align-top-left-round", "nine", Forms.env("nine", Forms.block), styled("<style select=\"key\" align=\"top-left\" radius=\"50%\"/>")),
            Shot("qwerty-letter-spacing", "qwerty", block, styled("<style select=\"key\" letter-spacing=\"0.2em\"/>")),
            Shot(
                "qwerty-stroke-shadow", "qwerty", block,
                styled("<style select=\"key\" stroke=\"1dp #000000\" text-shadow=\"0 1dp 2dp #80000000\"/>", "<style select=\"key mark\" stroke=\"0 #000000\"/>"),
            ),
            Shot(
                "qwerty-fonts", "qwerty", block.copy(texts = block.texts.copy(imeName = "拼音 Pinyin")),
                styled("<style select=\"key\" font-han=\"kai\" font-latin=\"mono\"/>", fonts = "\n<font name=\"kai\" src=\"kai.ttf\"/>\n<font name=\"mono\" src=\"mono.ttf\"/>"),
            ),
            Shot("qwerty-space-content", "qwerty", block, styled("<style select=\"*/space\" space-content=\"text(空格)\"/>")),
            Shot(
                "qwerty-return-icon", "qwerty", block.copy(texts = block.texts.copy(returnIcon = "send")),
                styled("<style select=\"*/enter\" return-icon-send=\"text(发送)\"/>"),
            ),
            Shot("qwerty-hint-mark-hidden", "qwerty", block, styled("<style select=\"key hint\" hidden=\"true\"/>", "<style select=\"key mark\" hidden=\"true\"/>")),
            Shot(
                "qwerty-return-long", "qwerty", block.copy(texts = block.texts.copy(returnIcon = "send")),
                styled("<style select=\"*/enter\" return-icon-send=\"text(发送这条消息)\"/>"),
            ),
            Shot(
                "qwerty-sticker", "qwerty", block,
                styled(
                    "<style select=\"qwerty/q\" sticker=\"st-q.png\"/>", "<style select=\"qwerty/q:pressed\" sticker=\"st-q-p.webp\"/>",
                    "<style select=\"qwerty/q label\" hidden=\"true\"/>", "<style select=\"*/space\" sticker=\"st-space.png\"/>",
                ),
            ),
        )
    }

    val shapes: List<Shot> by lazy {
        val block = Forms.env("qwerty", Forms.block)
        val path = "path(M0 .15 Q0 0 .15 0 C.4 .05 .6 .05 .85 0 Q1 0 1 .15 V.85 Q1 1 .85 1 H.15 Q0 1 0 .85 Z)"
        listOf(
            Shot("qwerty-path", "qwerty", block, styled("<style select=\"key\" shape=\"$path\" border=\"1dp #40000000\"/>")),
            Shot("qwerty-inner-shadow", "qwerty", block, styled("<style select=\"key\" inner-shadow=\"0 1dp 3dp #60000000\"/>")),
            Shot("qwerty-depth", "qwerty", block, styled("<style select=\"key\" depth=\"3dp\"/>")),
            Shot(
                "qwerty-cap", "qwerty", block,
                styled("<style select=\"key\" shape=\"$path\" depth=\"2dp\" depth-color=\"#ff9e9e9e\" inner-shadow=\"0 -1dp 2dp #50ffffff\"/>"),
            ),
        )
    }

    val all: List<Shot> get() = forms + states + looks + shapes

    val drawn: List<Shot> get() = everyForm + states + looks + shapes

    val popups: List<PopupShot> = listOf("block" to Forms.block, "flat" to Forms.flat, "floating" to Forms.floating).flatMap { (form, env) ->
        Forms.popupAsks.map { (name, ask) -> PopupShot("popup-$name-$form", env, ask) }
    } + listOf(
        "preview-bubble" to "<style select=\"preview\" shape=\"bubble\"/>",
        "preview-bubble-large-up" to "<style select=\"preview\" shape=\"bubble\" size=\"130%\" offset=\"-6dp\"/>",
        "preview-path" to "<style select=\"preview\" shape=\"path(M0 0 H1 V.6 L.6 .6 L.5 .75 L.4 .6 L0 .6 Z)\" inner-shadow=\"0 2dp 2dp #30000000\"/>",
        "keys-selected-border" to "<style select=\"popup:selected\" radius=\"8dp\" border=\"1dp #ff1565c0\"/>",
    ).map { (name, style) ->
        val asks = Forms.popupAsks.toMap()
        PopupShot("popup-$name-block", Forms.block, asks.getValue(if (name.startsWith("keys")) "keys" else "preview-symbol"), styled(style))
    }

    val bars: List<BarShot> = listOf(
        "default" to emptyList(),
        "capsule" to listOf(
            "<style select=\"bar\" fill=\"#ffeceff1\"/>",
            "<style select=\"candidate\" fill=\"#ffffffff\" radius=\"50%\" inset=\"6dp 2dp\" gap=\"4dp\" label-style=\"number\"/>",
            "<style select=\"candidate:first\" fill=\"@accentKey\" color=\"#ffffffff\"/>",
            "<style select=\"candidate comment\" color=\"#ff1565c0\"/>",
            "<style select=\"candidates-divider\" fill=\"transparent\"/>",
        ),
        "dot-padded" to listOf(
            "<style select=\"candidate\" padding=\"0 16dp\" label-style=\"dot\" weight=\"700\"/>",
            "<style select=\"candidate label\" color=\"#ffe53935\"/>",
            "<style select=\"candidates-divider\" fill=\"#ff90a4ae\"/>",
        ),
        "dark" to listOf("<style select=\"@dark candidate\" fill=\"#ff263238\" color=\"#ffeceff1\"/>", "<style select=\"@dark bar\" fill=\"#ff000000\"/>"),
    ).map { (name, styles) ->
        BarShot("bar-$name") {
            val scenes = if (name == "dark") setOf("dark") else emptySet()
            BarSample.scene(BarLook.of(Cascades(styled(*styles.toTypedArray()).theme), scenes), BAR, FakeMeasurer)
        }
    }

    private val BAR = BarSample.Metrics(width = 1080.0, height = 110.0, density = 2.75, textSize = 55.0, paddingDp = 9.0, minWidthDp = 32.0)

    private fun styled(vararg styles: String, fonts: String = "") = ThemeSource("material-light.xml", styles.toList(), fonts)
}

/** The JVM writes them (-Psnapshots.record=true) and both targets compare with what is committed, so the JVM and JS agree. */
class SnapshotTest {

    @Test
    fun everyBoardInItsForms() = checkAll(Shots.forms)

    @Test
    fun theStatesThatChangeABoard() = checkAll(Shots.states)

    @Test
    fun theTextOnAKey() = checkAll(Shots.looks)

    @Test
    fun theShapeOfAKey() = checkAll(Shots.shapes)

    @Test
    fun everyPopup() = check(Shots.popups.map { it.name to it.scene })

    @Test
    fun theSampleCandidateBar() = check(Shots.bars.map { it.name to it.scene })

    @Test
    fun noBoardWarnsInAnyForm() {
        val warned = Shots.everyForm.mapNotNull { s -> s.scene.warnings.takeIf { it.isNotEmpty() }?.let { "${s.name}: $it" } }
        assertTrue(warned.isEmpty(), warned.joinToString("\n"))
    }

    @Test
    fun everySnapshotIsAShot() {
        // recording, the shots may not all be written yet (the tests run in any order)
        if (recording()) return
        val names = Shots.all.map { it.name } + Shots.popups.map { it.name } + Shots.bars.map { it.name }
        assertEquals(names.toSet().size, names.size, "two shots of one name")
        val files = listNames("$TEST_DATA/snapshots")
        assertEquals(names.map { "$it.txt" }.sorted(), files)
    }

    private fun checkAll(shots: List<Shot>) = check(shots.map { it.name to it.scene })

    private fun check(shots: List<Pair<String, Scene>>) {
        val failed = shots.mapNotNull { (name, scene) ->
            val text = SceneText.of(scene)
            val path = "$TEST_DATA/snapshots/$name.txt"
            val committed = readText(path)
            when {
                recording() -> null.also { writeText(path, text) }
                committed == null -> "no $path: run the JVM tests with -Psnapshots.record=true"
                committed != text -> "$path differs: review, then record anew"
                else -> null
            }
        }
        assertTrue(failed.isEmpty(), failed.joinToString("\n"))
    }
}
