"""Tap and swipe on the phone, through vphoned `input.tap` / `input.touch`.

Points, not pixels: the screen is 430 x 932 points (scale 2).

    python phone_touch.py --vphone-app "<...>\\vphone-runtime\\app" --tap 257 446
    python phone_touch.py --vphone-app ... --swipe 218 405 218 330
"""
import argparse
import sys
import time


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--vphone-app", required=True)
    ap.add_argument("--tap", nargs=2, type=float)
    ap.add_argument("--swipe", nargs=4, type=float, metavar=("X1", "Y1", "X2", "Y2"))
    ap.add_argument("--steps", type=int, default=12)
    args = ap.parse_args()

    sys.path.insert(0, args.vphone_app)
    import vphoned

    if args.tap:
        x, y = args.tap
        vphoned.rpc("input.tap", {"x": x, "y": y})
        print("tap", x, y)
        return 0

    if args.swipe:
        # input.touch takes normalized coordinates: 0..1 across the screen.
        w, h = 430.0, 932.0
        x1, y1, x2, y2 = args.swipe
        vphoned.rpc("input.touch", {"phase": "down", "x": x1 / w, "y": y1 / h})
        for i in range(1, args.steps + 1):
            x = x1 + (x2 - x1) * i / args.steps
            y = y1 + (y2 - y1) * i / args.steps
            vphoned.rpc("input.touch", {"phase": "move", "x": x / w, "y": y / h})
            time.sleep(0.012)
        vphoned.rpc("input.touch", {"phase": "up", "x": x2 / w, "y": y2 / h})
        print("swipe", x1, y1, "->", x2, y2)
        return 0

    ap.error("pass --tap or --swipe")


if __name__ == "__main__":
    sys.exit(main())
