/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.pinyin

import org.fcitx.fcitx5.android.engine.pinyin.SyllableGraph.Companion.SEPARATOR

/**
 * A 双拼 scheme: a key for each initial and final, so every syllable is two keys; [keys] as `zh=v ai=d ...`,
 * unlisted one-letter parts typed as themselves. [zero] (libime's notation) says how initial-less
 * syllables are typed: its letters stand for "no initial" (`o` in 微软: `oj` an), `*` puts the final's
 * first letter there (小鹤: `aa`, `ah`). [syllables] writes initial-less ones out instead (`an=an an=aj`, the
 * first the taught one); a final there reads no [zero] way. Three built-ins are libime's tables, so choices carry over.
 */
class ShuangpinScheme(keys: String, val zero: String, syllables: String = "") {

    private val initials = HashMap<String, String>()
    private val finals = HashMap<String, String>()
    private val alone = LinkedHashMap<String, MutableList<String>>()

    internal val zeroKeys: String = zero.replace("*", "")

    /** Initial-less syllables led by the final's first letter (`*`). */
    internal val leadVowel: Boolean = '*' in zero

    init {
        for (entry in keys.split(' ').filter { it.isNotEmpty() }) {
            val part = entry.substringBefore('=')
            val key = entry.substringAfter('=', "")
            require(key.length == 1 && isKey(key[0])) { "bad key in $entry" }
            require(part in SpellingIndex.INITIALS || part in FINALS) { "no initial or final in $entry" }
            val into = if (part in SpellingIndex.INITIALS) initials else finals
            into[part] = into[part].orEmpty() + key
        }
        require(zeroKeys.all(::isKey)) { "bad zero keys $zero" }
        for (entry in syllables.split(' ').filter { it.isNotEmpty() }) {
            val fin = entry.substringBefore('=')
            val code = entry.substringAfter('=', "")
            require(code.length == 2 && code.all(::isKey)) { "bad code in $entry" }
            require(Syllables.id(fin) >= 0 && SpellingIndex.split(fin)?.first == "") { "no initial-less syllable in $entry" }
            alone.getOrPut(fin) { ArrayList() } += code
        }
    }

    /** A letter, or another key the scheme uses (`;` in 微软). */
    fun types(c: Char): Boolean = c in 'a'..'z' || c in zeroKeys || initials.values.any { c in it } || finals.values.any { c in it } ||
        alone.values.any { codes -> codes.any { c in it } }

    /** In the order a user would reach for them. */
    internal fun codes(init: String, fin: String): List<String> {
        val finalKeys = finalKeys(fin)
        val codes = ArrayList<String>()
        if (init.isNotEmpty()) {
            for (i in initialKeys(init)) for (f in finalKeys) codes += "$i$f"
            return codes
        }
        alone[fin]?.let { return it }
        if (leadVowel) {
            val leads = if (fin.length == 1) finalKeys else finalKeys(fin.take(1))
            for (l in leads) for (f in finalKeys) codes += "$l$f"
        }
        for (z in zeroKeys) for (f in finalKeys) codes += "$z$f"
        return codes
    }

    /** Null if not initial plus final (Latin letters, 嗯); the scheme's taught way where several work. */
    fun encode(syllable: Int): String? {
        val (init, fin) = SpellingIndex.split(Syllables.spelling(syllable)) ?: return null
        val spelt = fin.takeIf { init.isEmpty() && it.length == 2 }
        // 小鹤 teaches an, not aj
        if (leadVowel && spelt != null) return spelt
        return codes(init, fin).firstOrNull() ?: spelt
    }

    /** Alone it starts a syllable, never is one whole. */
    internal fun typesInitial(key: Char): Boolean =
        initials.values.any { key in it } || key.toString() in SpellingIndex.INITIALS

    /** In [SpellingIndex.INITIALS]' order: 自然码's v types zh, and v itself none. */
    internal fun initialsOn(key: Char): List<String> = SpellingIndex.INITIALS.filter { key in initialKeys(it) }

    internal fun initialKeys(init: String): String {
        val mapped = initials[init].orEmpty()
        // libime reads a letter as its own initial even when it also types another; not where another initial
        // took it and this one moved (乱序17's c is ch, c itself on f)
        val own = init.length == 1 && init !in mapped && (mapped.isEmpty() || initials.values.none { init[0] in it })
        return if (own) mapped + init else mapped
    }

    internal fun finalKeys(fin: String): String = finals[fin] ?: if (fin.length == 1) fin else ""

    companion object {
        private val FINALS: Set<String> =
            (0 until Syllables.count).mapNotNullTo(HashSet()) { SpellingIndex.split(Syllables.spelling(it))?.second }

        /** Lower-case ASCII and punctuation (微软 types ing with `;`). */
        internal fun isKey(c: Char) = c.code in '!'.code..'~'.code && !c.isUpperCase() && c != SEPARATOR

        // tables from libime's shuangpindata.h
        val ZIRANMA = ShuangpinScheme(
            "zh=v ch=i sh=u ai=l an=j ang=h ao=k ei=z en=f eng=g er=r ia=w ian=m iang=d iao=c ie=x in=n ing=y " +
                "iong=s iu=q ong=s ou=b ua=w uai=y uan=r uang=d ue=t ui=v un=p uo=o ve=t v=v",
            "o*",
        )
        val MICROSOFT = ShuangpinScheme(
            "zh=v ch=i sh=u ai=l an=j ang=h ao=k ei=z en=f eng=g er=r ia=w ian=m iang=d iao=c ie=x in=n ing=; " +
                "iong=s iu=q ong=s ou=b ua=w uai=y uan=r uang=d ue=t ui=v un=p uo=o ve=v v=y",
            "o",
        )

        val XIAOHE = ShuangpinScheme(
            "zh=v ch=i sh=u ai=d an=j ang=h ao=c ei=w en=f eng=g ia=x ian=m iang=l iao=n ie=p in=b ing=k " +
                "iong=s iu=q ong=s ou=z ua=x uai=k uan=r uang=l ue=t ui=v un=y uo=o ve=t v=v",
            "*",
        )

        // 首道双拼's public key table (shoudaoshuangpin.github.io, its layout picture); an=aj and ao=ad as 手心 and 万象 take them too
        val SHOUDAO = ShuangpinScheme(
            "zh=v ch=i sh=e iu=q ua=w ie=r uan=t ang=y ao=d eng=f ing=g uai=g ong=h iong=h an=j en=k ia=k ai=l ue=l " +
                "un=z iang=x uang=x in=c v=v ui=v ve=b ian=n ei=m ou=s iao=p uo=o",
            "",
            "a=aa ai=ai an=an an=aj ang=ay ao=ao ao=ad e=ue ei=ui en=en eng=uf er=er o=oo ou=ou",
        )

        // 新17键乱序双拼 as Baidu's custom 双拼 table has it, typed on its own 17 keys; q leads initial-less syllables
        val LUAN17 = ShuangpinScheme(
            "ch=c c=f k=j p=h r=n sh=s s=m zh=z z=w uang=q ian=q iang=c ui=c ang=z iao=z iong=b ao=b eng=y ing=y " +
                "ong=t er=t ie=m uo=m uai=x uan=x o=x v=x ai=l ue=l ve=l an=n ei=g un=g en=s in=s ua=h ia=h a=h " +
                "iu=f ou=f e=w i=j u=d",
            "q",
        )
    }
}
