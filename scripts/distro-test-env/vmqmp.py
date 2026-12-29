#!/usr/bin/env python3
"""Minimal QMP client and PPM-to-PNG converter for distro-test-env (stdlib only)."""
import json
import os
import socket
import struct
import sys
import time
import zlib


class QMP:
    def __init__(self, path, timeout=10):
        deadline = time.time() + timeout
        last = None
        while time.time() < deadline:
            try:
                self.sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
                self.sock.settimeout(timeout)
                self.sock.connect(path)
                break
            except OSError as exc:
                last = exc
                self.sock.close()
                time.sleep(0.2)
        else:
            raise RuntimeError(f"cannot connect to QMP socket {path}: {last}")
        self.buf = b""
        self.greeting = self._read()
        self._send({"execute": "qmp_capabilities"})
        self._read_until_return()

    def _read(self):
        while b"\n" not in self.buf:
            chunk = self.sock.recv(65536)
            if not chunk:
                raise RuntimeError("QMP connection closed")
            self.buf += chunk
        line, self.buf = self.buf.split(b"\n", 1)
        return json.loads(line)

    def _read_until_return(self):
        while True:
            msg = self._read()
            if "return" in msg or "error" in msg:
                return msg
            # Ignore asynchronous events.

    def _send(self, obj):
        self.sock.sendall((json.dumps(obj) + "\n").encode())

    def execute(self, name, arguments=None):
        cmd = {"execute": name}
        if arguments is not None:
            cmd["arguments"] = arguments
        self._send(cmd)
        msg = self._read_until_return()
        if "error" in msg:
            raise RuntimeError(f"QMP {name} failed: {msg['error']}")
        return msg.get("return")


def ppm_to_png(ppm_path, png_path):
    with open(ppm_path, "rb") as f:
        data = f.read()
    if not data.startswith(b"P6"):
        raise RuntimeError(f"{ppm_path}: not a binary PPM (P6)")
    pos = 2
    tokens = []
    while len(tokens) < 3:
        while pos < len(data) and data[pos] in b" \t\r\n":
            pos += 1
        if pos < len(data) and data[pos] == ord("#"):
            while pos < len(data) and data[pos] != ord("\n"):
                pos += 1
            continue
        start = pos
        while pos < len(data) and data[pos] not in b" \t\r\n":
            pos += 1
        tokens.append(int(data[start:pos]))
    # Exactly one whitespace byte separates maxval from the raster.
    if pos >= len(data) or data[pos] not in b" \t\r\n":
        raise RuntimeError(f"{ppm_path}: malformed header")
    pos += 1
    width, height, maxval = tokens
    if width <= 0 or height <= 0 or maxval != 255:
        raise RuntimeError(f"{ppm_path}: unsupported PPM {width}x{height} maxval={maxval}")
    raster = data[pos:]
    if len(raster) < width * height * 3:
        raise RuntimeError(f"{ppm_path}: truncated raster ({len(raster)} bytes)")

    def chunk(tag, payload):
        return struct.pack(">I", len(payload)) + tag + payload + struct.pack(">I", zlib.crc32(tag + payload) & 0xFFFFFFFF)

    raw = bytearray()
    stride = width * 3
    for y in range(height):
        raw.append(0)
        raw.extend(raster[y * stride:(y + 1) * stride])
    png = b"\x89PNG\r\n\x1a\n"
    png += chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(bytes(raw), 6))
    png += chunk(b"IEND", b"")
    with open(png_path, "wb") as f:
        f.write(png)


def shot(sock, out_png, tmp_ppm):
    qmp = QMP(sock)
    last = None
    for _ in range(10):
        try:
            qmp.execute("screendump", {"filename": tmp_ppm})
            if os.path.exists(tmp_ppm) and os.path.getsize(tmp_ppm) > 16:
                break
            last = "empty framebuffer"
        except Exception as exc:  # QMP errors are transient while the console initializes.
            last = str(exc)
        time.sleep(0.2)
    else:
        raise RuntimeError(f"screendump failed: {last}")
    ppm_to_png(tmp_ppm, out_png)
    try:
        os.unlink(tmp_ppm)
    except FileNotFoundError:
        pass


def main():
    if len(sys.argv) < 3:
        raise SystemExit("usage: vmqmp.py shot <qmp.sock> <out.png> <tmp.ppm> | quit <qmp.sock>")
    cmd = sys.argv[1]
    if cmd == "shot":
        if len(sys.argv) != 5:
            raise SystemExit("usage: vmqmp.py shot <qmp.sock> <out.png> <tmp.ppm>")
        shot(sys.argv[2], sys.argv[3], sys.argv[4])
    elif cmd == "quit":
        QMP(sys.argv[2]).execute("quit")
    else:
        raise SystemExit(f"unknown command: {cmd}")


if __name__ == "__main__":
    try:
        main()
    except Exception as exc:
        print(f"vmqmp: {exc}", file=sys.stderr)
        raise SystemExit(1)
