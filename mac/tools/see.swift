// see <picture>: each line of text in it: x, y, width and height in px from the upper left, and the text. For try-package.py
import AppKit
import Vision

let image = NSImage(contentsOfFile: CommandLine.arguments[1])!.cgImage(forProposedRect: nil, context: nil, hints: nil)!
let read = VNRecognizeTextRequest()
read.recognitionLanguages = ["zh-Hans", "en-US"]
read.usesLanguageCorrection = false
try! VNImageRequestHandler(cgImage: image).perform([read])
for one in read.results ?? [] {
    guard let text = one.topCandidates(1).first?.string else { continue }
    let b = one.boundingBox, w = Double(image.width), h = Double(image.height)
    print(Int(b.minX * w), Int((1 - b.maxY) * h), Int(b.width * w), Int(b.height * h), text, separator: "\t")
}
