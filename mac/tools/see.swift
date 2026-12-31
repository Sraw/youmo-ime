// see <picture>: each line of text in it: x, y, width and height in px from the upper left, and the text. For try-package.py
import AppKit
import Vision

let image = NSImage(contentsOfFile: CommandLine.arguments[1])!.cgImage(forProposedRect: nil, context: nil, hints: nil)!
let w = Double(image.width), h = Double(image.height)
var seen: [CGRect] = []
// Vision now and then leaves a whole line out of a full screen that it reads in a part of it
for band in [(0.0, 1.0), (0.5, 0.5), (0.25, 0.5), (0.0, 0.5)] {
    let read = VNRecognizeTextRequest()
    read.recognitionLanguages = ["zh-Hans", "en-US"]
    read.usesLanguageCorrection = false
    read.regionOfInterest = CGRect(x: 0, y: band.0, width: 1, height: band.1)
    try! VNImageRequestHandler(cgImage: image).perform([read])
    for one in read.results ?? [] {
        guard let text = one.topCandidates(1).first?.string else { continue }
        let b = one.boundingBox
        let at = CGRect(x: b.minX * w, y: (1 - band.0 - b.maxY * band.1) * h, width: b.width * w, height: b.height * band.1 * h)
        // one the band cuts through is no line
        let cut = band.1 < 1 && (b.minY < 0.02 || b.maxY > 0.98)
        if cut || band.1 < 1 && seen.contains(where: { $0.intersects(at) }) { continue }
        seen.append(at)
        print(Int(at.minX), Int(at.minY), Int(at.width), Int(at.height), text, separator: "\t")
    }
}
