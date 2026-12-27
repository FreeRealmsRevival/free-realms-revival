"""What one hears of oneself on Snooze Isle: python noises.py OUT. The bunnies bring their own."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/fr-models"))
import sounds
from sounds import *

sounds.RATE = 22050            # Half of what the packs use: it is all swish and chime.

if __name__ == "__main__":
    out = Path(sys.argv[1])
    bell = lambda p, d: tone(d, p, fade(d, .003), ((1, 1), (2.01, .35), (3.9, .12)))
    for k in (1, 2):
        wav(out / f"step_{k}.wav", hiss(.09, 160, 1100 + 300 * k, fade(.09), k), .30)
    wav(out / "sweep.wav", hiss(.34, lambda t: 500 + 2600 * t, lambda t: 2200 + 9000 * t, lambda t: math.sin(math.pi * min(1, t / .34)) ** 1.6, 5), .5)
    wav(out / "whirl.wav", hiss(.95, 400, 5200, lambda t: (.35 + .65 * abs(math.sin(TAU * 1.9 * t))) * math.sin(math.pi * min(1, t / .95)), 6), .6)
    wav(out / "breath.wav", mix(1.1, (0, .5, hiss(.8, 300, 1500, lambda t: math.sin(math.pi * t / .8) ** 2, 8)), *((.30 + .11 * k, .30, bell(p, .5)) for k, p in enumerate((523, 659, 784, 1047)))), .5)
    wav(out / "hit.wav", mix(.25, (0, 1, tone(.16, lambda t: 210 - 700 * min(t, .16), fade(.16))), (0, .7, hiss(.10, 300, 2600, fade(.10), 9))), .6)
    wav(out / "accept.wav", mix(1.0, *((.10 * k, .6, bell(p, .7)) for k, p in enumerate((587, 740, 880)))), .45)
    wav(out / "page.wav", mix(.16, (0, 1, bell(880, .14))), .22)
    wav(out / "reward.wav", mix(2.4, *((.13 * k, .5, bell(p, 1.3)) for k, p in enumerate((523, 659, 784, 1047, 784, 1047, 1319)))), .55)
    wav(out / "down.wav", mix(1.2, *((.17 * k, .5, tone(.4, lambda t, p=p: p - 60 * t, fade(.4, .01), ((1, 1), (2, .3)))) for k, p in enumerate((392, 349, 311, 262)))), .5)
