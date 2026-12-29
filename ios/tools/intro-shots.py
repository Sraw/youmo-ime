#!/usr/bin/env python3
"""The iPhone guide's and version intros' pictures (ios/App/Guide/pictures/intro_<id>[_night].webp) out of what
testIntroPictures leaves: the keyboard, the swipes drawn, as uat/tools/intro_shots.py makes Android's.

    TEST_RUNNER_INTRO_PICTURES=1 ios/tools/sim-test.sh <text.youmopack> testIntroPictures
    ~/.local/share/youmo-uat-venv/bin/python ios/tools/intro-shots.py [ios/build/shots] [ios/build/steps]"""
import json
import os
import sys

from PIL import Image

REPO = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../..")
sys.path.insert(0, os.path.join(REPO, "uat/tools"))
from intro_shots import arrow, save  # noqa: E402

shots, steps = (sys.argv[1:] + ["ios/build/shots", "ios/build/steps"][len(sys.argv) - 1:])[:2]
out = os.path.join(REPO, "ios/App/Guide/pictures")
os.makedirs(out, exist_ok=True)
for pid in ("stroke_filter", "chaizi", "sp_chaizi", "swipe_keys", "long_phrase", "expanded_zones"):
    for look in ("light", "dark"):
        with open(os.path.join(steps, f"intro-{pid}-{look}.json")) as f:
            at = json.load(f)
        shot = Image.open(os.path.join(shots, f"intro-{pid}-{look}.png")).convert("RGB")
        scale = shot.width / at["width"]
        for a, z in at["swipes"]:
            shot = arrow(shot, [v * scale for v in a], [v * scale for v in z], look == "dark")
        # the board's first 6 pt are the system's rounded edge, the app behind it
        im = shot.crop((0, round((at["board"][0] + 6) * scale), shot.width, round(at["board"][1] * scale)))
        save(im, pid, look == "dark", out=os.path.join(out, f"intro_{pid}{'_night' if look == 'dark' else ''}.webp"))
