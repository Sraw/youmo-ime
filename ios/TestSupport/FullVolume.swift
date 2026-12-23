import XCTest

/// The volume sim-test.sh left full but for a file `filler` in its root: room made by shortening it, filled again by
/// writing it till the disk refuses.
struct FullVolume {
    let root: URL
    private var filler: String { root.appendingPathComponent("filler").path }

    /// [bytes] nil: all the filler has.
    func room(_ bytes: Int64? = 4 << 20) throws {
        let size = try XCTUnwrap(FileManager.default.attributesOfItem(atPath: filler)[.size] as? Int64)
        guard truncate(filler, bytes.map { max(0, size - $0) } ?? 0) == 0 else { throw POSIXError(.init(rawValue: errno) ?? .EIO) }
    }

    func fill() {
        let fd = open(filler, O_WRONLY | O_APPEND | O_CREAT, 0o644)
        guard fd >= 0 else { return XCTFail("filler: \(String(cString: strerror(errno)))") }
        defer { close(fd) }
        // never the Mac's own disk: the volume may not have been mounted, or be gone by now
        var disk = statfs()
        guard fstatfs(fd, &disk) == 0, UInt64(disk.f_bsize) * disk.f_blocks < 64 << 20 else {
            return XCTFail("not the tiny volume: \(root.path)")
        }
        // ever smaller, to the last byte of the last block
        for size in [1 << 16, 4096, 512, 1] {
            let chunk = [UInt8](repeating: 0, count: size)
            while chunk.withUnsafeBytes({ write(fd, $0.baseAddress, size) }) > 0 {}
        }
    }
}
