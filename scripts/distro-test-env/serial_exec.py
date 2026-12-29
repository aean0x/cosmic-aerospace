#!/usr/bin/env python3
"""Drive a QEMU unix serial console from a script file or -c string."""
import argparse
import os
import re
import select
import socket
import sys
import time
import traceback


def connect(path, timeout):
    deadline = time.time() + timeout
    last = None
    while time.time() < deadline:
        s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        try:
            s.connect(path)
            s.setblocking(False)
            return s
        except OSError as exc:
            last = exc
            s.close()
            time.sleep(0.2)
    raise RuntimeError(f"cannot connect to serial socket {path}: {last}")


class Console:
    def __init__(self, sock, transcript):
        self.sock = sock
        self.transcript = transcript
        self.buf = ""

    def pump(self, timeout):
        r, _, _ = select.select([self.sock], [], [], timeout)
        if not r:
            return ""
        try:
            chunk = self.sock.recv(65536)
        except BlockingIOError:
            return ""
        if not chunk:
            raise RuntimeError("serial connection closed")
        text = chunk.decode("utf-8", "replace")
        self.transcript.write(text)
        self.transcript.flush()
        sys.stdout.write(text)
        sys.stdout.flush()
        self.buf += text
        return text

    def send(self, text):
        self.sock.sendall(text.encode())

    def wait_for(self, pattern, timeout):
        rx = re.compile(pattern)
        deadline = time.time() + timeout
        while time.time() < deadline:
            m = rx.search(self.buf)
            if m:
                self.buf = self.buf[m.end():]
                return m
            self.pump(min(0.5, max(0.0, deadline - time.time())))
        raise RuntimeError(f"timeout waiting for {pattern!r}; tail: {self.buf[-500:]!r}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--sock", required=True)
    ap.add_argument("--transcript", required=True)
    ap.add_argument("--timeout", type=float, default=600.0)
    ap.add_argument("--ready-timeout", type=float, default=180.0)
    ap.add_argument("--command", default="")
    ap.add_argument("--command-file", default="")
    args = ap.parse_args()

    if args.command_file:
        with open(args.command_file, encoding="utf-8") as f:
            command = f.read()
    else:
        command = args.command
    if not command.strip():
        raise SystemExit("serial_exec: no command supplied")
    if not command.endswith("\n"):
        command += "\n"

    sock = connect(args.sock, min(args.ready_timeout, 30.0))
    with open(args.transcript, "a", encoding="utf-8") as transcript:
        con = Console(sock, transcript)
        # Send an arithmetic command; its literal text does not contain the expanded marker.
        probe = "\necho __DTE_R_$((40+2))__\n"
        deadline = time.time() + args.ready_timeout
        ready = False
        next_probe = 0.0
        while time.time() < deadline:
            now = time.time()
            if now >= next_probe:
                con.send(probe)
                next_probe = now + 2.0
            text = con.pump(0.3)
            if "__DTE_R_42__" in text or "__DTE_R_42__" in con.buf:
                idx = con.buf.find("__DTE_R_42__")
                if idx >= 0:
                    con.buf = con.buf[idx + len("__DTE_R_42__"):]
                ready = True
                break
        if not ready:
            raise RuntimeError("timeout waiting for interactive serial shell")
        # Pace execution by waiting for the prompt after each line. Sending a whole
        # batch while a long command runs overflows the emulated UART FIFO.
        con.buf = ""
        con.send("PS1='__DTE_RC_$?__ '\n")
        con.wait_for(r"__DTE_RC_(\d+)__", min(args.timeout, 30))
        rc = 0
        for line in command.splitlines():
            con.buf = ""
            con.send(line + "\n")
            m = con.wait_for(r"__DTE_RC_(\d+)__", args.timeout)
            rc = int(m.group(1))
            if rc != 0:
                print(f"serial_exec: command failed with status {rc}: {line}", file=sys.stderr)
                break
    return rc


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except Exception as exc:
        print(f"serial_exec: {exc}", file=sys.stderr)
        traceback.print_exc(file=sys.stderr)
        raise SystemExit(1)
