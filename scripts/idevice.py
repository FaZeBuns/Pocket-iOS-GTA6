"""Run a command on the jailbroken iPhone over SSH, or copy files to it.

The iPhone builds the notification app with Theos, because this PC has no iOS
toolchain. The password comes from the IDEVIce_PASS environment variable, or
from --password, so it never goes into a file.

    set IDEVIce_PASS=...            (Windows)
    python idevice.py --cmd "uname -a"
    python idevice.py --put local.txt /var/mobile/local.txt
    python idevice.py --get /var/mobile/out.ipa out.ipa
"""
import argparse
import base64
import os
import sys

import paramiko


def connect(host, user, password, port=22):
    client = paramiko.SSHClient()
    client.set_missing_host_key_policy(paramiko.AutoAddPolicy())
    client.connect(host, port=port, username=user, password=password, timeout=20,
                   allow_agent=False, look_for_keys=False)
    return client


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--host", default="192.168.1.240")
    ap.add_argument("--user", default="root")
    ap.add_argument("--password", default=os.environ.get("IDEVIce_PASS", ""))
    ap.add_argument("--port", type=int, default=22)
    ap.add_argument("--cmd", default="")
    ap.add_argument("--put", nargs=2, metavar=("LOCAL", "REMOTE"))
    ap.add_argument("--get", nargs=2, metavar=("REMOTE", "LOCAL"))
    ap.add_argument("--send", nargs=2, metavar=("LOCAL", "REMOTE"),
                    help="copy a file over the shell channel (when SFTP is not usable)")
    ap.add_argument("--fetch", nargs=2, metavar=("REMOTE", "LOCAL"),
                    help="copy a file back over the shell channel")
    args = ap.parse_args()

    if not args.password:
        ap.error("set IDEVIce_PASS or pass --password")

    client = connect(args.host, args.user, args.password, args.port)
    try:
        if args.send:
            local, remote = args.send
            with open(local, "rb") as f:
                blob = base64.b64encode(f.read()).decode("ascii")
            command = "printf %s '{blob}' | base64 -d > '{path}' && wc -c < '{path}'"
            _, out, err = client.exec_command(
                command.format(blob=blob, path=remote), timeout=300)
            size = out.read().decode("utf-8", "replace").strip()
            problems = err.read().decode("utf-8", "replace")
            print("send", local, "->", remote, size, "bytes")
            if problems.strip():
                sys.stderr.write(problems)
        elif args.fetch:
            remote, local = args.fetch
            _, out, err = client.exec_command("base64 < '%s'" % remote, timeout=300)
            text = out.read().decode("ascii", "replace")
            problems = err.read().decode("utf-8", "replace")
            if problems.strip():
                sys.stderr.write(problems)
            with open(local, "wb") as f:
                f.write(base64.b64decode(text))
            print("fetch", remote, "->", local)
        elif args.put:
            local, remote = args.put
            sftp = client.open_sftp()
            sftp.put(local, remote)
            sftp.close()
            print("put", local, "->", remote)
        elif args.get:
            remote, local = args.get
            sftp = client.open_sftp()
            sftp.get(remote, local)
            sftp.close()
            print("get", remote, "->", local)
        else:
            _, out, err = client.exec_command(args.cmd, timeout=600)
            text = out.read().decode("utf-8", "replace")
            problems = err.read().decode("utf-8", "replace")
            status = out.channel.recv_exit_status()
            sys.stdout.write(text)
            if problems.strip():
                sys.stderr.write(problems)
            return status
    finally:
        client.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
