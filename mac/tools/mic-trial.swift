import AVFoundation

// In youmo-voice's place in an app built with VOICE=mic: whether macOS asks for the microphone, on whose behalf, and
// whether it knows the next build again. It says how loud it is where the words would be. No sound is kept, and it closes
// the microphone as youmo-voice does: with nobody asking for a second, and with the engine gone.

let engine = AVAudioEngine()
var talk = 0, asked = Date(), open = false, loudest: Float = -120, heard: Float = -120

func say(_ key: String, _ value: Any) {
    guard let line = try? JSONSerialization.data(withJSONObject: ["talk": talk, key: value]) else { return }
    FileHandle.standardOutput.write(line + Data("\n".utf8))
}

func close() {
    guard open else { return }
    open = false
    engine.inputNode.removeTap(onBus: 0)
    engine.stop()
    say("mic", false)
}

func over(_ piece: String) {
    close()
    say("piece", piece)
    say("over", "")
    talk = 0
}

func listen() {
    let input = engine.inputNode, format = input.outputFormat(forBus: 0)
    guard format.sampleRate > 0, format.channelCount > 0 else { return over("（没有麦克风）") }
    input.installTap(onBus: 0, bufferSize: 4800, format: format) { buffer, _ in
        guard let samples = buffer.floatChannelData?[0], buffer.frameLength > 0 else { return }
        let peak = (0..<Int(buffer.frameLength)).reduce(Float(0)) { max($0, abs(samples[$1])) }
        DispatchQueue.main.async { heard = max(-120, 20 * log10(max(peak, 1e-6))) }
    }
    do { try engine.start() } catch { return over("（麦克风打不开：\(error.localizedDescription)）") }
    open = true
    say("mic", true)
    say("status", "正在听…")
}

func begin(_ number: Int) {
    close()
    (talk, asked, loudest, heard) = (number, Date(), -120, -120)
    let may = AVCaptureDevice.authorizationStatus(for: .audio)
    say("status", may == .notDetermined ? "等你允许用麦克风…" : "准备中…")
    AVCaptureDevice.requestAccess(for: .audio) { yes in
        DispatchQueue.main.async {
            guard talk == number else { return }
            yes ? listen() : over("（没有允许用麦克风）")
        }
    }
}

func order(_ line: String) {
    if line.hasPrefix("begin "), let number = Int(line.dropFirst(6)) { return begin(number) }
    guard talk != 0 else { return }
    switch line {
    case "asked":
        asked = Date()
        say("here", true)
    case "lift":
        over(open ? "（麦克风通了，最响 \(Int(loudest)) dB）" : "（还没打开麦克风就松开了）")
    case "stop":
        close()
        talk = 0
    default: break
    }
}

Thread.detachNewThread {
    while let line = readLine() { DispatchQueue.main.async { order(line) } }
    exit(0)
}
let clock = Timer.scheduledTimer(withTimeInterval: 0.1, repeats: true) { _ in
    guard open else { return }
    loudest = max(loudest, heard)
    say("tail", "（听到 \(Int(heard)) dB）")
    if Date().timeIntervalSince(asked) > 1 { over("（没人来问，关了麦克风）") }
}
RunLoop.main.run()
