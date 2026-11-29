"""Tests for the accent-conversion sidecar wire protocol.

    python -m unittest discover -s tests

Frame format (both directions, little-endian):  u32 n_samples | n_samples x float32
"""
import math
import os
import socket
import struct
import subprocess
import sys
import time
import unittest
from array import array

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SERVER = os.path.join(ROOT, "sidecar", "sidecar_server.py")
CHUNK = 1280  # 80 ms at 16 kHz


def free_port():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
    s.close()
    return port


def make_chunk(k):
    return array("f", [0.5 * math.sin(2 * math.pi * 440 * (k * CHUNK + i) / 16000) for i in range(CHUNK)])


def frame(samples):
    return struct.pack("<I", len(samples)) + samples.tobytes()


def read_exact(sock, n):
    buf = b""
    while len(buf) < n:
        part = sock.recv(n - len(buf))
        if not part:
            raise ConnectionError("sidecar closed the connection")
        buf += part
    return buf


def read_frame(sock):
    (n,) = struct.unpack("<I", read_exact(sock, 4))
    out = array("f")
    out.frombytes(read_exact(sock, 4 * n))
    return out


class SidecarProtocolTest(unittest.TestCase):
    def setUp(self):
        self.proc = None
        self.sock = None

    def tearDown(self):
        if self.sock:
            self.sock.close()
        if self.proc:
            self.proc.terminate()
            self.proc.wait(timeout=5)
            self.proc.stdout.close()

    def connect(self, delay_ms=0):
        port = free_port()
        self.proc = subprocess.Popen(
            [sys.executable, SERVER, "--port", str(port), "--delay-ms", str(delay_ms)],
            stdout=subprocess.PIPE,
            text=True,
        )
        self.proc.stdout.readline()  # "sidecar listening on ..."
        for _ in range(50):
            try:
                self.sock = socket.create_connection(("127.0.0.1", port), timeout=5)
                return self.sock
            except OSError:
                time.sleep(0.1)
        self.fail("sidecar never accepted a connection")

    def test_passthrough_returns_identical_audio(self):
        s = self.connect()
        for k in range(5):
            chunk = make_chunk(k)
            s.sendall(frame(chunk))
            self.assertEqual(list(read_frame(s)), list(chunk))

    def test_several_chunks_in_one_write_all_come_back(self):
        s = self.connect()
        chunks = [make_chunk(k) for k in range(4)]
        s.sendall(b"".join(frame(c) for c in chunks))
        for c in chunks:
            self.assertEqual(list(read_frame(s)), list(c))

    def test_simulated_model_delay_is_honoured(self):
        s = self.connect(delay_ms=200)
        t0 = time.monotonic()
        s.sendall(frame(make_chunk(0)))
        read_frame(s)
        self.assertGreaterEqual(time.monotonic() - t0, 0.18)


if __name__ == "__main__":
    unittest.main()
