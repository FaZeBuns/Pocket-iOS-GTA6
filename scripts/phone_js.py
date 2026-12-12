"""Run JavaScript on the phone through vphoned `script.eval`.

The guest has a JavaScriptCore bridge with `ObjC`, `fs`, `proc` and `sleep`, so a
script can use real iOS APIs. Used to test iOS notifications from the phone.

    python phone_js.py --vphone-app "<...>\\vphone-runtime\\app" --file post.js
    python phone_js.py --vphone-app ... --source "1+1"
"""
import argparse
import json
import sys


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--vphone-app", required=True)
    ap.add_argument("--file", default="")
    ap.add_argument("--source", default="")
    args = ap.parse_args()

    if args.file:
        with open(args.file, encoding="utf-8") as f:
            source = f.read()
    elif args.source:
        source = args.source
    else:
        ap.error("pass --file or --source")

    sys.path.insert(0, args.vphone_app)
    import vphoned

    out = vphoned.rpc("script.eval", {"source": source}, 60)
    print(json.dumps(out, indent=1) if isinstance(out, (dict, list)) else out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
