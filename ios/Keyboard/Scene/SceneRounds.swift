/// Why a scene asked for is not there: whatever it is, a user's theme is then not drawn.
enum SceneFailure: Error {
    case problems([String])
    case lacking
}

/// A scene built in rounds: each measures what the last left lacking, all at once.
enum SceneRounds {
    static let most = 32

    static func scene(_ build: () throws -> SceneAnswer, tell: ([Lacking]) -> Void) throws -> Scene {
        for _ in 0..<most {
            switch try build() {
            case let .scene(scene): return scene
            case let .problems(p): throw SceneFailure.problems(p.map { "\($0.line) \($0.message)" })
            case let .lacking(texts): tell(texts)
            }
        }
        throw SceneFailure.lacking
    }
}
