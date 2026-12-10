import Foundation

extension SceneView {
    /// The setting read again only once changed: a build is not made slower.
    func readNineLetters() -> [String: String] {
        let text = Shared.nineLetters
        if text != nineKeyText || nineKeyLetters.isEmpty {
            nineKeyText = text
            nineKeyLetters = Dictionary(uniqueKeysWithValues: zip((2...9).map(String.init), nineLetters(text: text)))
        }
        return nineKeyLetters
    }
}
