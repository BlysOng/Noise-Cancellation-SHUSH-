#!/usr/bin/env python3
"""
Shush accent-conversion sidecar (reference server, pure standard library).

Protocol with Shush (little-endian, both directions):
    u32 n_samples | n_samples x float32     mono, 16 kHz, normally 1280 per chunk

This file ships with a PASSTHROUGH "model" so you can test the whole pipeline
(socket, buffering, fallback, latency) before any neural network is involved.
To use a real accent-conversion model, implement Converter.load() and
Converter.convert() below; nothing else needs to change.

    python sidecar_server.py                     # passthrough, zero delay
    python sidecar_server.py --delay-ms 800      # pretend to be a slow model
"""
import argparse
import select
import socket
import struct
import time
from array import array
from collections import deque


class Converter:
    """Swap this out for the real model."""

    def load(self):
        # e.g. load PyTorch weights here (only from sources you have vetted)
        pass

    def convert(self, samples: array) -> array:
        # samples: float32 mono 16 kHz, one chunk (~80 ms).
        # A streaming model keeps its own cache between calls and returns the
        # converted audio for whatever it can output so far (may be empty).
        return samples  # passthrough


def serve(host: str, port: int, delay_s: float) -> None:
    conv = Converter()
    conv.load()
    srv = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    srv.bind((host, port))  # loopback only: never expose this to the network
    srv.listen(1)
    print(f"sidecar listening on {host}:{port} (simulated delay {delay_s*1000:.0f} ms)")
    while True:
        conn, _ = srv.accept()
        print("Shush connected")
        try:
            handle(conn, conv, delay_s)
        except (ConnectionError, OSError):
            pass
        finally:
            conn.close()
            print("Shush disconnected")


def handle(conn, conv, delay_s):
    conn.setblocking(False)
    buf = b""
    pending = deque()
    while True:
        ready, _, _ = select.select([conn], [], [], 0.005)
        if ready:
            try:
                data = conn.recv(65536)
            except BlockingIOError:
                data = None
            if data == b"":
                return
            if data:
                buf += data
        while len(buf) >= 4:
            (n,) = struct.unpack_from("<I", buf)
            need = 4 + 4 * n
            if len(buf) < need:
                break
            a = array("f")
            a.frombytes(buf[4:need])
            buf = buf[need:]
            out = conv.convert(a)
            pending.append((time.monotonic() + delay_s, out))
        now = time.monotonic()
        while pending and pending[0][0] <= now:
            out = pending.popleft()[1]
            conn.setblocking(True)
            conn.sendall(struct.pack("<I", len(out)) + out.tobytes())
            conn.setblocking(False)


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--host", default="127.0.0.1")
    ap.add_argument("--port", type=int, default=7077)
    ap.add_argument("--delay-ms", type=float, default=0.0)
    args = ap.parse_args()
    serve(args.host, args.port, args.delay_ms / 1000.0)
