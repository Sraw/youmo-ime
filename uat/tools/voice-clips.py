"""The spoken phrases of uat/12-voice.md as WAVs, for 12-voice.py on the emulator (its microphone is
the debug build's clip microphone, VoiceClipProvider, that uat.py's Device.say writes them into). Made on this machine, offline: Kokoro
v1.1-zh through sherpa-onnx (the models of ~/voice-eval, VOICE_EVAL to move it), each checked by the
X-ASR model of the same place so a clip that the recognizer cannot follow is not taken for the app's
fault. A cough is filtered noise; `room` 3 s of pink noise at some -60 dBFS, `room-long` 10 s of it (VO-09:
digital silence shows no gain), `noise-throat` a throat cleared (FSD50K, VO-09, VO-73). `<name>-q44` is the clip 44 dB down, speech said softly (VO-24),
`<name>-q44-room` the same in a room noise of its own length (VO-32, VO-74, VO-75); `<name>-t15` its last 0.8 s of
speech 15 dB down, a soft last word (VO-76); `<name>-car` the clip in a car's rumble 25 dB over it, both levels over the whole padded clip
(about 22 dB over the speech alone; DEMAND's TCAR, VO-77), `car-only` 8 s of that rumble alone at the same level. The room and car clips fade in and out
over 50 ms. Out:
dev/uat-out/voice-clips/<name>.wav, 16 kHz mono, and beside each spoken one <name>.json, where its
speech starts and ends (`speech_start_s`, `speech_end_s`, as voice-eval's tailquiet/tq.py finds the
end): VO-23 lifts the finger relative to that end.

    python3 uat/tools/voice-clips.py
"""
import json
import os
import sys

os.environ["ORT_DISABLE_TELEMETRY"] = "1"  # before the import: onnxruntime sends usage records to Microsoft otherwise

import numpy as np
import sherpa_onnx as so
import soundfile as sf
from scipy.signal import butter, lfilter, resample_poly

EVAL = os.environ.get("VOICE_EVAL", os.path.expanduser("~/voice-eval"))
OUT = os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))),
                   "dev", "uat-out", "voice-clips")
RATE = 16000
VOICE = 50   # one of Kokoro v1.1-zh's Chinese voices (3 to 102)
QUIET = {"zouba": 44, "nihao": 44}   # name: dB down, as <name>-q<dB> (tailquiet's cu2: the old flow hears nothing)
TAIL = {"jintian": 15}   # name: dB down of the speech's last 0.8 s, as <name>-t<dB> (noise-eval's tailsoft set)
CAR = {"zouba": -25}   # name: the padded clip over the rumble (dB), as <name>-car (noise-eval's tcar-25)

PHRASES = {   # name: (what Kokoro is given, what X-ASR alone should hear, None: not checked)
    "jintian": ("今天天气很好", "今天天气很好"),
    "nihao": ("你好", "你好"),
    "zouba": ("我们走吧", "我们走吧"),
    "2002": ("二零零二年", "二零零二年"),
    "57": ("百分之五十七", "百分之五十七"),
    "shifen": ("这个电影十分有趣", "这个电影十分有趣"),
    # Kokoro's lexicon has no "iPhone"
    "iphone": ("我想买一个 I phone", "我想买一个iphone"),
    # a user word the recognizer alone mishears (蓝镜花园): heard only as the user's hotword
    "lanjing": ("我住在澜境花园", None),
    # VO-56: 九键 not heard as 酒店 where a user word begins with 酒店 (20bbb03e0)
    "jiujian": ("九键输入法", "九键输入法"),
    # VO-38: a name the recognizer hears as 徐静, its homophone put in; 许静 never; the added 攻势 where the
    # sentence takes it, not 推导这个公式
    "xujing": ("麻烦你去找一下徐婧", None),
    "xujing3": ("许静来了", None),
    "gongshi": ("推导这个公式", None),
    "gongshi2": ("敌人的攻势很猛", None),
    # VO-38: a reduplicated name, the user's homophone 方方 its hotword: written once, not 方方方方
    "fangfang": ("我想芳芳", None),
    # VO-19..21: a name the recognizer alone hears as 王小明 or the like
    "wangxiaoming": ("汪小明", None),
    "wangmingtian": ("汪小明明天来", None),
    # VO-71, VO-72: 语音写法's units after a number, 克拉 kept, and a rule of the user's
    "yao": ("这个药每次吃五十毫克", "这个药每次吃五十毫克"),
    # the enhanced voice intro's picture: the enhanced pack hears yao's 药 as 要
    "yao3": ("每天吃五十毫克就够了", "每天吃五十毫克就够了"),
    "kela": ("买了五克拉的钻石", "买了五克拉的钻石"),
    "weixin": ("发微信给我", "发微信给我"),
}
# said by an English voice of the same Kokoro (VO-33: a lone English word at a normal level)
ENGLISH = {"ok": ("OK", "ok")}
ENGLISH_VOICE = 0


def tts():
    d = f"{EVAL}/models/kokoro-multi-lang-v1_1"
    return so.OfflineTts(so.OfflineTtsConfig(model=so.OfflineTtsModelConfig(kokoro=so.OfflineTtsKokoroModelConfig(
        model=f"{d}/model.onnx", voices=f"{d}/voices.bin", tokens=f"{d}/tokens.txt",
        lexicon=f"{d}/lexicon-us-en.txt,{d}/lexicon-zh.txt", data_dir=f"{d}/espeak-ng-data",
        dict_dir=f"{d}/dict"), num_threads=2)))


def asr():
    d = f"{EVAL}/models/sherpa-onnx-x-asr-zipformer-transducer-zh-en-punct-int8-2026-06-03"
    return so.OfflineRecognizer.from_transducer(
        encoder=f"{d}/encoder-epoch-99-avg-1.int8.onnx", decoder=f"{d}/decoder-epoch-99-avg-1.onnx",
        joiner=f"{d}/joiner-epoch-99-avg-1.int8.onnx", tokens=f"{d}/tokens.txt", num_threads=2)


def pad(s, before=0.4, after=0.8):
    return np.concatenate([np.zeros(int(before * RATE), np.float32), s, np.zeros(int(after * RATE), np.float32)])


def speech_span(s):
    """where the speech is, in seconds: 10 ms frames over a threshold, as tailquiet/tq.py's speech_end"""
    f = s[:len(s) // 160 * 160].reshape(-1, 160)
    e = 10 * np.log10((f.astype(np.float64) ** 2).mean(1) + 1e-12)
    thr = min(max(np.percentile(e, 10) + 12, e.max() - 35), e.max() - 3)
    on = np.nonzero(e > thr)[0]
    return on[0] * 160 / RATE, (on[-1] + 1) * 160 / RATE


def write_span(name, s):
    start, end = speech_span(s)
    with open(f"{OUT}/{name}.json", "w") as f:
        json.dump({"speech_start_s": round(float(start), 3), "speech_end_s": round(float(end), 3)}, f)


def room(n=3 * RATE):
    """pink noise (1/f, by filtering white in the spectrum), 3 s (n samples) at -60 dBFS RMS"""
    rng = np.random.default_rng(11)
    spec = np.fft.rfft(rng.standard_normal(n))
    spec[1:] /= np.sqrt(np.arange(1, len(spec)))
    spec[0] = 0
    x = np.fft.irfft(spec, n)
    return (x / np.sqrt(np.mean(x ** 2)) * 10 ** (-60 / 20)).astype(np.float32)


def fade(s, ms=50):
    """the room faded in and out at the clip's ends: a cleaner stimulus. Suspected, not shown, in VO-32's
    occasional 「你好。欢迎您」: offline its hard edges in more room gave 「欢迎」 15/32, faded 9/32, the clip
    mic's floor around it 0/32 either way (specs/voice.md, Quiet)"""
    n = RATE * ms // 1000
    ramp = np.linspace(0, 1, n, dtype=np.float32)
    s = s.copy()
    s[:n] *= ramp
    s[-n:] *= ramp[::-1]
    return s


def throat():
    """A throat cleared, its 3rd loudest window at -30 dBFS, 0.5 s of silence each side (voice-eval's sets/noise
    cough-240276: freesound 240276 "throat clearing.wav" by kgatto, CC BY 3.0). The recognizer writes 「咳咳咳咳咳咳」
    of it at any level, the emulator's twice in 2 (a bus's noise from DEMAND, written 「牛奶」 on the host, came out
    as nothing there), and silero (v5, and v6.3 at any window phase) at min speech 0.16 s hears no speech in it: VoiceQuiet drops it.
    None without voice-eval's sets"""
    path = f"{EVAL}/sets/noise/cough-240276.wav"
    if not os.path.exists(path):
        return None
    a, rate = sf.read(path, dtype="float32")
    if a.ndim > 1:
        a = a.mean(1)
    if rate != RATE:
        a = resample_poly(a, RATE, rate).astype(np.float32)
    f = a[:len(a) // 512 * 512].reshape(-1, 512).astype(np.float64)
    third = np.sort(10 * np.log10((f ** 2).mean(1) + 1e-12))[-3]
    s = a * np.float32(10 ** ((-30 - third) / 20))
    pad = np.zeros(RATE // 2, np.float32)
    return np.clip(np.concatenate([pad, s, pad]), -1, 1)


def tcar():
    """DEMAND's TCAR, ch01 (CC BY-SA 3.0; noise-eval's car noise): a quiet car, its energy mostly under 50 Hz. None
    without voice-eval's dl"""
    path = f"{EVAL}/dl/demand/TCAR/ch01.wav"
    if not os.path.exists(path):
        return None
    a, rate = sf.read(path, dtype="float32")
    a = a if a.ndim == 1 else a.mean(1)
    return resample_poly(a, RATE, rate).astype(np.float32) if rate != RATE else a


def in_car(s, snr, cabin, off=RATE * 120):
    """[s] in the cabin's rumble at [snr] dB over the clip (noise-eval's sets_run.py mix), kept under full scale; the
    clip's level is its whole, silence padded around the speech included, so over the speech alone the rumble is some 3 dB less (about 22);
    and 8 s of the rumble alone at the same level"""
    nz = cabin[off:off + len(s)]
    scale = np.sqrt(np.mean(s.astype(np.float64) ** 2) / np.mean(nz.astype(np.float64) ** 2) / 10 ** (snr / 10))
    k = min(1.0, 0.99 / float(np.abs(s + nz * scale).max()))
    return ((s + nz * scale) * k).astype(np.float32), (cabin[off:off + 8 * RATE] * scale * k).astype(np.float32)


def cough():
    rng = np.random.default_rng(7)
    n = int(0.35 * RATE)
    t = np.arange(n) / RATE
    env = np.minimum(1, t / 0.02) * np.exp(-t / 0.08)
    b, a = butter(2, [300 / (RATE / 2), 2500 / (RATE / 2)], btype="band")
    return (lfilter(b, a, rng.standard_normal(n)) * env * 0.5).astype(np.float32)


def main():
    os.makedirs(OUT, exist_ok=True)
    t, r = tts(), asr()
    cabin = tcar()
    bad = 0
    for name, (text, want) in [*PHRASES.items(), *ENGLISH.items()]:
        a = t.generate(text, sid=ENGLISH_VOICE if name in ENGLISH else VOICE, speed=1.0)
        s = np.array(a.samples, dtype=np.float32)
        if a.sample_rate != RATE:
            s = resample_poly(s, RATE, a.sample_rate).astype(np.float32)
        s = pad(s * (0.6 / max(1e-6, float(np.abs(s).max()))))
        sf.write(f"{OUT}/{name}.wav", s, RATE)
        write_span(name, s)
        if name in QUIET:
            # the same speech softly: where it is stays where it was found at full level
            sf.write(f"{OUT}/{name}-q{QUIET[name]}.wav", (s * 10 ** (-QUIET[name] / 20)).astype(np.float32), RATE)
            write_span(f"{name}-q{QUIET[name]}", s)
            # and said in the room's noise, which goes on all through it (VO-24's second step)
            soft = (s * 10 ** (-QUIET[name] / 20)).astype(np.float32) + room(len(s))
            sf.write(f"{OUT}/{name}-q{QUIET[name]}-room.wav", fade(soft), RATE)
            write_span(f"{name}-q{QUIET[name]}-room", s)
        if name in TAIL:
            # from 0.8 s before the speech's end, what follows too: the enhanced voice's odds fall before such a word ends
            cut = int((speech_span(s)[1] - 0.8) * RATE)
            soft = np.concatenate([s[:cut], s[cut:] * np.float32(10 ** (-TAIL[name] / 20))])
            sf.write(f"{OUT}/{name}-t{TAIL[name]}.wav", soft, RATE)
            write_span(f"{name}-t{TAIL[name]}", s)
        if name in CAR and cabin is None:
            print(f"no {EVAL}/dl/demand/TCAR: {name}-car.wav, car-only.wav not made (VO-77)")
            bad += 1
        elif name in CAR:
            car, alone = in_car(s, CAR[name], cabin)
            sf.write(f"{OUT}/{name}-car.wav", fade(car), RATE)
            write_span(f"{name}-car", s)
            # VO-77's second hold, 6 s
            sf.write(f"{OUT}/car-only.wav", fade(alone), RATE)
            # the recognizer hears it through the rumble: what VO-77 finds lost is the app's
            st = r.create_stream()
            st.accept_waveform(RATE, car)
            r.decode_stream(st)
            ok = "".join(ch for ch in st.result.text if ch.isalnum()) == want
            bad += not ok
            print(f"{'ok ' if ok else 'BAD'} {name}-car: X-ASR heard {st.result.text}")
        st = r.create_stream()
        st.accept_waveform(RATE, s)
        r.decode_stream(st)
        heard = st.result.text
        ok = want is None or "".join(ch for ch in heard.lower() if ch.isalnum()) == want
        bad += not ok
        print(f"{'ok ' if ok else 'BAD'} {name}: said {text} / X-ASR heard {heard}")
    sf.write(f"{OUT}/cough.wav", pad(cough()), RATE)
    print("cough.wav: filtered noise")
    sf.write(f"{OUT}/room.wav", fade(room()), RATE)
    # VO-09: playing all through a hold, lifted while it plays (VoiceQuiet judges the room itself)
    sf.write(f"{OUT}/room-long.wav", fade(room(10 * RATE)), RATE)
    print("room.wav: pink noise, -60 dBFS")
    loud = throat()
    if loud is None:
        print(f"no {EVAL}/sets/noise: noise-throat.wav not made (VO-09, VO-73)")
        bad += 1
    else:
        # VO-09's second hold and VO-73: a loud noise the recognizer makes words of, typed only were silero to hear speech
        sf.write(f"{OUT}/noise-throat.wav", loud, RATE)
        print("noise-throat.wav: a throat cleared, -30 dBFS")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
