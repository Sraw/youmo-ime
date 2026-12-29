import CryptoKit
import Foundation
import XCTest
import zlib

/// Text packs of nothing, signed with the committed test key: their heads read as any pack's, no engine opens on them.
enum TestPack {
    /// [compressed]: zipped again by another tool; [cut]: a download that stopped within its last file.
    static func make(version: Int, format: Int = 1, signed: Bool = true, compressed: Bool = false, cut: Bool = false) throws -> Data {
        let file = Data("nothing".utf8)
        let sha = SHA256.hash(data: file).map { String(format: "%02x", $0) }.joined()
        let manifest = Data("""
            {"pack": "text", "version": \(version), "format": \(format), "key": "",
             "files": [{"path": "engine/pinyin.data", "size": \(file.count), "sha256": "\(sha)"}]}
            """.utf8)
        let signature = signed ? try key().signature(for: manifest) : Data(count: 64)
        let pack = try zip([("manifest.json", manifest), ("manifest.sig", signature), ("engine/pinyin.data", file)], compressed: compressed)
        guard cut else { return pack }
        let name = Data("engine/pinyin.data".utf8)
        // the manifest names it too, stored
        let headers = pack.range(of: signature).map { $0.upperBound } ?? pack.startIndex
        guard let last = pack.range(of: name, in: headers..<pack.endIndex) else { throw CocoaError(.fileReadCorruptFile) }
        return pack.prefix(upTo: last.upperBound + 2)
    }

    /// The pack the tests type on (sim-test.sh's YOUMO_TEST_PACK) at [url].
    static func real(at url: URL) throws {
        let env = ProcessInfo.processInfo.environment
        guard let given = env["YOUMO_TEST_PACK"], !given.isEmpty else {
            if env["YOUMO_HARNESS_STRICT"] == "1" { throw CocoaError(.fileNoSuchFile) }
            throw XCTSkip("no YOUMO_TEST_PACK")
        }
        try? FileManager.default.removeItem(at: url)
        try FileManager.default.copyItem(atPath: given, toPath: url.path)
    }

    // PKCS#8: the seed is its last 32 bytes
    private static func key() throws -> Curve25519.Signing.PrivateKey {
        let repo = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        let pem = try String(contentsOf: repo.appendingPathComponent("app/pack-keys/test-ed25519.pem"), encoding: .utf8)
        let body = pem.split(separator: "\n").filter { !$0.hasPrefix("-----") }.joined()
        return try Curve25519.Signing.PrivateKey(rawRepresentation: (Data(base64Encoded: body) ?? Data()).suffix(32))
    }

    /// Every entry STORED, as the build writes packs, but where [compressed].
    private static func zip(_ files: [(String, Data)], compressed: Bool) throws -> Data {
        func le(_ v: Int, _ bytes: Int) -> Data { Data((0..<bytes).map { UInt8(v >> (8 * $0) & 0xFF) }) }
        var out = Data(), dir = Data()
        for (name, data) in files {
            let crc = data.withUnsafeBytes { Int(crc32(0, $0.bindMemory(to: UInt8.self).baseAddress, uInt(data.count))) }
            // raw deflate, whatever its name
            let body = compressed ? try (data as NSData).compressed(using: .zlib) as Data : data
            let head = le(20, 2) + le(0, 2) + le(compressed ? 8 : 0, 2) + le(0x21_0000, 4) + le(crc, 4) + le(body.count, 4) + le(data.count, 4) + le(name.utf8.count, 2) + le(0, 2)
            dir += le(0x0201_4b50, 4) + le(20, 2) + head + le(0, 10) + le(out.count, 4) + Data(name.utf8)
            out += le(0x0403_4b50, 4) + head + Data(name.utf8) + body
        }
        return out + dir + le(0x0605_4b50, 4) + le(0, 4) + le(files.count, 2) + le(files.count, 2) + le(dir.count, 4) + le(out.count, 4) + le(0, 2)
    }
}
