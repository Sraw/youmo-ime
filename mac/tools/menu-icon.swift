// The icon of the menu bar, App/Resources/menu.pdf: 幽 cut out of a badge, as the system's own input methods have theirs.
//   swift mac/tools/menu-icon.swift mac/App/Resources/menu.pdf
import AppKit
import CoreText

let size = CGSize(width: 22, height: 16)
var page = CGRect(origin: .zero, size: size)
let pdf = CGContext(URL(fileURLWithPath: CommandLine.arguments[1]) as CFURL, mediaBox: &page, nil)!
let font = CTFontCreateWithName("PingFangSC-Medium" as CFString, 13, nil)
var letter = Array("幽".utf16), glyph = [CGGlyph(0)]
guard CTFontGetGlyphsForCharacters(font, &letter, &glyph, 1), let drawn = CTFontCreatePathForGlyph(font, glyph[0], nil) else { fatalError("no 幽") }
let ink = drawn.boundingBoxOfPath
var there = CGAffineTransform(translationX: size.width / 2 - ink.midX, y: size.height / 2 - ink.midY)
let badge = CGPath(roundedRect: page, cornerWidth: 3.5, cornerHeight: 3.5, transform: nil)
pdf.beginPDFPage(nil)
pdf.addPath(badge.subtracting(drawn.copy(using: &there)!))
pdf.fillPath()
pdf.endPDFPage()
pdf.closePDF()
