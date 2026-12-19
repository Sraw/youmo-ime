"""FunCutterTest's car golden: silero v6.3's odds a window, as VoiceOdds gives them to the enhanced voice's cutter (each
512-sample window with the 64 before it, zeros before the first; on the gained samples, Gain2), for quiet_golden.py's
car-speech and car-only, unfiltered and through VoiceHighPass. A line: case, filter (raw or highpass), the odds (%.4f).

    python3 cut_golden.py cut-golden.tsv   (needs onnxruntime and quiet_golden.py's)
"""
import os, sys
os.environ['ORT_DISABLE_TELEMETRY'] = '1'  # before the import: onnxruntime sends usage records to Microsoft otherwise
import numpy as np
import onnxruntime as ort
sys.path.insert(0, os.path.dirname(__file__))
from gain_golden import Gain2
from quiet_golden import CAR_ONLY, CAR_SPEECH, VAD, HighPass, SR, W


def odds(x):
    s = ort.InferenceSession(VAD, providers=['CPUExecutionProvider'])
    state = np.zeros((2, 1, 128), np.float32); before = np.zeros(64, np.float32); out = []
    for i in range(0, len(x) - W + 1, W):
        w = x[i:i + W]
        p, state = s.run(None, {'input': np.concatenate([before, w])[None, :], 'state': state, 'sr': np.array(SR, np.int64)})
        before = w[-64:].copy(); out.append(float(p.reshape(-1)[0]))
    return out


if __name__ == '__main__':
    with open(sys.argv[1], 'w') as f:
        for name, x in (('car-speech', CAR_SPEECH), ('car-only', CAR_ONLY)):
            g, hp = Gain2(-30.0, 20.0), HighPass()
            gx = [g(x[i:i + W].astype(np.float32).copy()) for i in range(0, len(x) - W + 1, W)]
            for kind, y in (('raw', np.concatenate(gx)), ('highpass', np.concatenate([hp(w) for w in gx]))):
                p = odds(y.astype(np.float32))
                f.write('\t'.join([name, kind] + [f'{v:.4f}' for v in p]) + '\n')
                print(name, kind, 'max %.2f' % max(p), 'at 0.35+', sum(v >= 0.35 for v in p), 'of', len(p))
