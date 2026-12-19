"""VoiceQuietTest's golden cases: real clips (voice-eval's sets, dev/uat-out/voice-clips) in a room's
noise, through Gain2 and silero VAD (v6.3, threshold 0.35, min speech 0.16 s and max 5 s as VoiceEngine sets them, on
the gained samples high-passed (VoiceHighPass: scipy's 2nd-order Butterworth at 150 Hz), as VoiceListener feeds it)
window by window, and the 060 streaming recognizer (the app's endpoints) on the gained samples: a
line for each segment it wrote, with whether the rule as written here (independent of VoiceQuiet.kt)
types it (specs/app.md, Quiet). A line: case#segment, the recognizer's text, from, to (samples),
keeps (1/0), then the talk's windows as power:voiced (mean square of the raw window, %.6g; 1
voiced). The English clips are quiet_eval.py's (en_clips). Made with sherpa-onnx 2.x:

    python3 quiet_golden.py quiet-golden.tsv   (needs numpy, scipy, soundfile, sherpa_onnx; paths below)
"""
import math, os, random, re, sys
os.environ['ORT_DISABLE_TELEMETRY'] = '1'  # before the import: onnxruntime sends usage records to Microsoft otherwise
import numpy as np, soundfile as sf
import sherpa_onnx as so
from scipy.signal import butter, resample_poly, sosfilt
sys.path.insert(0, os.path.dirname(__file__))
from gain_golden import Gain2

SR, W = 16000, 512
HOME = os.path.expanduser('~')
# the APK's, as the build downloads it into this checkout
VAD = os.path.join(os.path.dirname(os.path.abspath(__file__)), *['..'] * 6, '.gradle/engine-downloads/silero_vad_v6.3.onnx')
SETS = f'{HOME}/workspace/voice-eval/sets'
CLIPS = f'{HOME}/workspace/youmo-ime/dev/uat-out/voice-clips'
EN = os.environ.get('VOICE_QUIET_EN', f'{CLIPS}/en-short')
MODELS = f'{HOME}/workspace/models/youmo-voice-060'
# DEMAND's TCAR (CC BY-SA 3.0; only its window powers are kept here): a quiet car, its energy mostly under 50 Hz
TCAR = f'{HOME}/workspace/voice-eval/dl/demand/TCAR/ch01.wav'
NOISE_EVAL = f'{HOME}/workspace/youmo-ime/dev/design/070-doubao-voice/noise-eval'
TAIL = SR * 242 // 100
LOUD, RISE, RANK, SKIP, FLOOR, SHORT = -50.0, 8.0, 3, 3, 10, 12


def room(kind, db, n, seed):
    rng = np.random.default_rng(seed)
    w = rng.standard_normal(n)
    if kind == 'pink':
        f = np.fft.rfftfreq(n, 1 / SR); x = np.fft.rfft(w); x[1:] /= np.sqrt(f[1:]); x[0] = 0; w = np.fft.irfft(x, n)
    return (w * 10 ** (db / 20) / w.std()).astype(np.float32)


def level(a):
    f = a[:len(a) // W * W].reshape(-1, W)
    return np.sort(10 * np.log10((f.astype(np.float64) ** 2).mean(1) + 1e-12))[-3]


def clip(path, L=None):
    a, rate = sf.read(path, dtype='float32')
    if a.ndim > 1: a = a.mean(1)
    if rate != SR: a = np.interp(np.arange(0, len(a), rate / SR), np.arange(len(a)), a).astype(np.float32)
    return a if L is None else a * np.float32(10 ** ((L - level(a)) / 20))


def say(voice, text, L):
    import subprocess, tempfile
    with tempfile.TemporaryDirectory() as d:
        subprocess.run(['say', '-v', voice, '-r', '320', '-o', f'{d}/s.wav', '--data-format=LEI16@16000', text], check=True)
        return clip(f'{d}/s.wav', L)


class HighPass:
    """VoiceHighPass: its state runs on across windows"""
    def __init__(self):
        self.sos = butter(2, 150, 'high', fs=SR, output='sos'); self.zi = np.zeros((1, 2))
    def __call__(self, w):
        y, self.zi = sosfilt(self.sos, w, zi=self.zi)
        return y.astype(np.float32)


def car(speech, snr, seed):
    """speech in TCAR's cabin at snr dB over the whole clip, mixed as noise-eval's sets_run.py does (seed: its talk id)"""
    t, rate = sf.read(TCAR, dtype='float32')
    t = resample_poly(t if t.ndim == 1 else t.mean(1), SR, rate).astype(np.float32)
    off = random.Random(seed).randrange(0, len(t) - len(speech) - 1)
    nz = t[off:off + len(speech)]
    nz = nz * np.float32(np.sqrt(np.mean(speech.astype(float) ** 2) / np.mean(nz.astype(float) ** 2) / 10 ** (snr / 10)))
    x = speech + nz
    # under full scale, as the eval's mix
    k = np.float32(min(1.0, 0.99 / float(np.abs(x).max())))
    return x * k, nz * k


def windows(x):
    c = so.VadModelConfig(); s = c.silero_vad
    s.model = VAD; s.threshold = 0.35; s.min_silence_duration = 0.25; s.min_speech_duration = 0.16; s.window_size = W
    s.max_speech_duration = 5.0
    c.sample_rate = SR; c.num_threads = 1
    v = so.VoiceActivityDetector(c, buffer_size_in_seconds=60)
    g = Gain2(-30.0, 20.0)
    hp = HighPass()
    out = []
    for i in range(0, len(x) - W + 1, W):
        w = x[i:i + W]
        v.accept_waveform(hp(g(w.copy())))
        while not v.empty(): v.pop()
        out.append((float(np.mean(w.astype(np.float64) ** 2)), v.is_speech_detected()))
    return out


def latin_short(t):
    if re.search(r'[㐀-鿿]', t): return False
    return 1 <= sum(c.isalnum() for c in t) <= SHORT


def keeps(text, ws, a, b):
    i0, i1 = a // W, min(len(ws), -(-b // W))
    voiced, latin = any(v for _, v in ws[i0:i1]), latin_short(text)
    if voiced and not latin: return True
    if not voiced and latin: return False
    lv = []
    seen = 0
    for p, _ in ws:
        if p > 0 and math.isfinite(p) and 10 * math.log10(p) >= -100:
            seen += 1
            lv.append(10 * math.log10(p) if seen > SKIP else None)
        else:
            lv.append(None)
    nz = sorted(math.floor(d + 0.5) for d in lv if d is not None)
    fl = nz[len(nz) * FLOOR // 100] if nz else -120
    seg = sorted(d for d in lv[i0:i1] if d is not None)
    if len(seg) < RANK: return False
    return seg[-RANK] >= LOUD or seg[-RANK] - fl >= RISE if voiced else seg[-RANK] < LOUD


def segments(x):
    """(from, to, text) of each segment the recognizer wrote, the app's way"""
    rec = so.OnlineRecognizer.from_transducer(
        tokens=f'{MODELS}/tokens.txt', encoder=f'{MODELS}/encoder.ort', decoder=f'{MODELS}/decoder.ort',
        joiner=f'{MODELS}/joiner.ort', num_threads=1, sample_rate=SR, feature_dim=80, enable_endpoint_detection=True,
        decoding_method='modified_beam_search', max_active_paths=16)
    g = Gain2(-30.0, 20.0)
    st = rec.create_stream(); out = []; start = fed = 0
    def take():
        t = rec.get_result(st); t = t if isinstance(t, str) else t.text
        if t.strip(): out.append((start, fed, t))
    for i in range(0, len(x) - W + 1, W):
        st.accept_waveform(SR, g(x[i:i + W].copy())); fed += W
        while rec.is_ready(st): rec.decode_stream(st)
        if rec.is_endpoint(st):
            take(); rec.reset(st); start = fed
    st.accept_waveform(SR, np.zeros(TAIL, np.float32)); st.input_finished()
    while rec.is_ready(st): rec.decode_stream(st)
    take()
    return out


def pad(a, pre, post, kind, db, seed):
    x = np.concatenate([np.zeros(int(SR * pre), np.float32), a, np.zeros(int(SR * post), np.float32)])
    return x + room(kind, db, len(x), seed) if db is not None else x


# (name, audio): noise (the room's) and speech of each kind, the text the recognizer's own
CASES = [
    ('white-66', pad(np.zeros(0, np.float32), 1.5, 1.5, 'white', -66, 1)),
    ('pink-60', pad(np.zeros(0, np.float32), 1.5, 1.5, 'pink', -60, 2)),
    # a fan 30 dB down: loud enough, and v4 took it for speech
    ('fan', pad(clip(f'{SETS}/noise/' + sorted(f for f in os.listdir(f'{SETS}/noise') if f.startswith('fan-'))[0]) * np.float32(10 ** (-30 / 20)), 0.3, 0.5, 'white', -66, 3)),
    ('zeroes', np.zeros(SR * 3, np.float32)),
    # a noise at -38 dBFS the recognizer reads as Chinese, silero as no speech
    ('noise-26', clip(f'{HOME}/workspace/youmo-ime/dev/design/070-doubao-voice/noise-eval/sets/noiseonly/0026.wav')),
    ('loud-english', pad(clip(f'{EN}/0-08.wav', -30), 0.5, 0.8, 'white', -66, 4)),
    ('ok', pad(clip(f'{EN}/0-00.wav', -30), 0.5, 0.8, 'white', -66, 8)),
    ('no', pad(clip(f'{EN}/1-01.wav', -30), 0.5, 0.8, 'white', -66, 9)),
    ('yes', pad(clip(f'{EN}/0-02.wav', -32), 0.5, 0.8, 'pink', -60, 10)),
    ('hi', pad(clip(f'{EN}/2-03.wav', -35), 0.5, 0.8, 'white', -66, 11)),
    ('soft-english-over-room', pad(clip(f'{SETS}/ascend/0000.wav', -50), 0.5, 0.8, 'white', -66, 5)),
    ('q44-in-room', pad(clip(f'{CLIPS}/nihao-q44.wav'), 0.5, 0.8, 'white', -60, 6)),
    # VO-32's clip, its room its own: soft, so typed though v5 hears no speech in it after a silence
    ('zouba-q44-room', clip(f'{CLIPS}/zouba-q44-room.wav')),
    ('soft-chinese', pad(clip(f'{SETS}/aishell/0000.wav', -60), 0.5, 0.8, 'white', -66, 7)),
    # a crisp one-character answer (macOS say, 320 words a minute: some 0.2 s voiced), unvoiced at sherpa's 0.25 s
    ('hao-crisp', pad(say('Tingting', '好。', -30), 0.5, 0.8, 'white', -66, 12)),
    ('shi-crisp', pad(say('Flo (Chinese (China mainland))', '是。', -40), 0.5, 0.8, 'pink', -60, 13)),
    # FSD50K's short noises (voice-eval's sets/noise): a throat cleared, 「咳咳咳咳咳咳」 at any min speech; a sneeze,
    # 「来。」 voiced at 0.1 s, not at 0.16
    ('cough-fsd', pad(clip(f'{SETS}/noise/cough-240276.wav', -30), 0.5, 0.8, 'white', -66, 7)),
    ('sneeze-fsd', pad(clip(f'{SETS}/noise/sneeze-201274.wav', -30), 0.5, 0.8, 'white', -66, 7)),
]
# a sentence in a car's rumble 25 dB over it: unfiltered, silero's odds on it stay under 0.05 and nothing was typed;
# the rumble alone, as loud
CAR_SPEECH, CAR_ONLY = car(clip(f'{NOISE_EVAL}/sets/clean/0024.wav'), -25, 'tcar-25-0024')
CASES += [('car-speech', CAR_SPEECH), ('car-only', CAR_ONLY)]

if __name__ == '__main__':
    with open(sys.argv[1], 'w') as f:
        for name, x in CASES:
            x = x.astype(np.float32)
            ws = windows(x)
            for k, (a, b, text) in enumerate(segments(x)):
                keep = keeps(text, ws, a, b)
                f.write('\t'.join([f'{name}#{k}', text, str(a), str(b), '1' if keep else '0'] + [f'{p:.6g}:{int(v)}' for p, v in ws]) + '\n')
                print(f'{name}#{k}', text, a, b, 'keeps' if keep else 'drops', sum(v for _, v in ws), 'voiced of', len(ws))
