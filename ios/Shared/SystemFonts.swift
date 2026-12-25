import CoreText

/// What the system's fonts draw.
enum SystemFonts {
    /// The places of those of [chars] no font has.
    static func lacking(_ chars: [String]) -> [Int] {
        let font = CTFontCreateUIFontForLanguage(.system, 17, "zh-Hans" as CFString) ?? CTFontCreateWithName("PingFangSC-Regular" as CFString, 17, nil)
        return chars.indices.compactMap { i in
            var units = Array(chars[i].utf16)
            var glyphs = [CGGlyph](repeating: 0, count: units.count)
            if CTFontGetGlyphsForCharacters(font, &units, &glyphs, units.count) { return nil }
            let other = CTFontCreateForString(font, chars[i] as CFString, CFRange(location: 0, length: units.count))
            return CTFontCopyPostScriptName(other) as String == "LastResort" ? i : nil
        }
    }
}
