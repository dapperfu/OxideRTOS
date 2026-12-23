#!/usr/bin/env python3
# Purpose: Test the xcp_blink example end to end in QEMU: write the XCP parameters red, blue
#   and green over CAN and check the LEDs' blinking on the SIL harness in virtual time.
# Rationale: The script runs itself in an unprivileged network namespace with a private vcan,
#   so its XCP traffic on 0x7E0/0x7E1 never meets another run bridged to the host's vcan0.
#   LED edges come from SIL OBSERVE events, which carry QEMU's virtual time.
# Assumptions: The QEMU fork's qemu-system-e200 (devkit-mpc5744p, SIL protocol 2,
#   can-host-socketcan), the vcan kernel module, unshare(1) and ip(8). XCP on CAN as the
#   example serves it: one packet per frame, commands 0x7E0, responses 0x7E1.
# Reference: plans/20261223_021057_xcp-led-blink-example.md
"""Write the xcp_blink parameters over XCP in QEMU and check the LEDs.

Exit status: 0 every check passes, 1 a check fails, 2 the run itself failed.
"""
import argparse
import json
import os
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_ELF = os.path.join(HERE, "..", "target", "target", "release", "image", "xcp_blink.elf")
DEFAULT_QEMU = os.environ.get(
    "E200_QEMU", "/projects/qemu/qemu-powerpc-e200-eabi/build/qemu-system-e200")
NM = "/opt/e200-toolchain/bin/powerpc-unknown-eabi-llvm-nm"
NS_FLAG = "XCP_BLINK_SIL_NS"
VCAN = "vcan9"
CMD_ID, RES_ID = 0x7E0, 0x7E1
# Nominal blink periods in ns of virtual time (src/bin/xcp_blink.rs).
PERIOD_NS = {"red": 2_000_000_000, "blue": 1_000_000_000, "green": 500_000_000}
TOLERANCE_NS = 2_000_000  # a 1 ms kernel tick either way
SETTLE_NS = 300_000_000   # after a write: up to one 100 ms step, plus margin
WINDOW_NS = 4_200_000_000  # long enough for two red periods


class Sil(threading.Thread):
    """Collects LED edges (virtual ns) from the SIL harness in free mode."""

    def __init__(self, path):
        super().__init__(daemon=True)
        self.s = socket.socket(socket.AF_UNIX)
        self.s.connect(path)
        self.f = self.s.makefile("rw")
        self.f.write(json.dumps({"v": 2, "type": "HELLO", "seq": 1, "version": 2, "mode": "free"}) + "\n")
        self.f.flush()
        self.lock = threading.Lock()
        self.edges = {led: [] for led in PERIOD_NS}  # (t, lit)
        self.now = 0
        self.error = None
        self.seq = 1
        self.sampled = threading.Event()

    def run(self):
        try:
            for line in self.f:
                m = json.loads(line)
                if "t" in m:
                    with self.lock:
                        self.now = max(self.now, m["t"])
                if m.get("type") == "SAMPLE_RESULT":
                    self.sampled.set()
                if m.get("type") == "OBSERVE" and m["id"].startswith("led:D7-"):
                    with self.lock:
                        self.edges[m["id"][7:]].append((m["t"], m["value"] == "on"))
        except (OSError, ValueError) as e:
            self.error = e

    def time(self):
        """Virtual time now: a SAMPLE answers at once with QEMU's time, edges or not."""
        with self.lock:
            self.seq += 1
            self.sampled.clear()
            self.f.write(json.dumps({"v": 2, "type": "SAMPLE", "seq": self.seq, "id": "led:D7-red"}) + "\n")
            self.f.flush()
        if not self.sampled.wait(10):
            raise RuntimeError("no SAMPLE_RESULT from the SIL harness")
        with self.lock:
            return self.now

    def wait_until(self, t, limit_s=120):
        end = time.time() + limit_s
        while self.time() < t:
            if time.time() > end:
                raise RuntimeError(f"virtual time stuck at {self.time()} ns, waiting for {t}")
            time.sleep(0.05)

    def window(self, led, t0, t1):
        with self.lock:
            return [(t, lit) for t, lit in self.edges[led] if t0 <= t < t1]

    def lit_at(self, led, t):
        with self.lock:
            before = [lit for tt, lit in self.edges[led] if tt <= t]
        return before[-1] if before else False


class Xcp:
    """Raw XCP master on SocketCAN: one packet per classic CAN frame."""

    def __init__(self, ifname):
        self.s = socket.socket(socket.AF_CAN, socket.SOCK_RAW, socket.CAN_RAW)
        self.s.setsockopt(socket.SOL_CAN_RAW, socket.CAN_RAW_FILTER,
                          struct.pack("=II", RES_ID, 0x7FF))
        self.s.bind((ifname,))
        self.order = ">"

    def cmd(self, *payload, timeout_s=5.0):
        data = bytes(payload)
        self.s.send(struct.pack("=IB3x8s", CMD_ID, len(data), data.ljust(8, b"\0")))
        self.s.settimeout(timeout_s)
        while True:
            frame = self.s.recv(16)
            _, n, body = struct.unpack("=IB3x8s", frame)
            res = body[:n]
            if res[0] == 0xFF:
                return res
            if res[0] == 0xFE:
                raise RuntimeError(f"XCP error {res.hex()} to {data.hex()}")
            # Anything else is DAQ (PID < 0xFC): not a response.

    def connect(self):
        res = self.cmd(0xFF, 0x00)
        self.order = ">" if res[2] & 1 else "<"
        return res

    def write_u8(self, addr, value):
        self.cmd(0xF6, 0, 0, 0, *struct.pack(self.order + "I", addr))
        self.cmd(0xF0, 1, value)

    def read_u8(self, addr):
        self.cmd(0xF6, 0, 0, 0, *struct.pack(self.order + "I", addr))
        return self.cmd(0xF5, 1)[1]


def addresses(elf):
    out = subprocess.run([NM, elf], capture_output=True, text=True, check=True).stdout
    syms = {line.split()[2]: int(line.split()[0], 16) for line in out.splitlines() if len(line.split()) == 3}
    return {name: syms[name] for name in ("red", "blue", "green")}


def check_phase(sil, enabled, t0, t1):
    """Check every LED over [t0, t1): enabled ones blink at their period, others stay off."""
    failures = []
    for led, period in PERIOD_NS.items():
        edges = sil.window(led, t0, t1)
        ons = [t for t, lit in edges if lit]
        if enabled[led]:
            gaps = [b - a for a, b in zip(ons, ons[1:])]
            ok = len(gaps) >= 1 and all(abs(g - period) <= TOLERANCE_NS for g in gaps)
            desc = (f"{len(ons)} on-edges, period {min(gaps) / 1e6:.1f}..{max(gaps) / 1e6:.1f} ms"
                    if gaps else f"{len(ons)} on-edges")
        else:
            ok = not edges and not sil.lit_at(led, t0)
            desc = f"{len(edges)} edges, {'lit' if sil.lit_at(led, t0) else 'off'}"
        print(f"    {led:5s} {'blink' if enabled[led] else 'off':5s}  {desc:44s} {'ok' if ok else 'FAIL'}")
        if not ok:
            failures.append(led)
    return failures


def run(a):
    addr = addresses(a.elf)
    subprocess.run(["ip", "link", "add", VCAN, "type", "vcan"], check=True)
    subprocess.run(["ip", "link", "set", VCAN, "up"], check=True)
    tmp = tempfile.mkdtemp(prefix="xcp-blink-")
    sock = os.path.join(tmp, "sil.sock")
    proc = subprocess.Popen(
        [a.qemu, "-object", "can-bus,id=canbus0",
         "-object", f"can-host-socketcan,id=canhost0,if={VCAN},canbus=canbus0",
         "-M", "devkit-mpc5744p,canbus0=canbus0,sil=sil",
         "-chardev", f"socket,id=sil,path={sock},server=on,wait=off",
         "-icount", "shift=4,sleep=off", "-display", "none", "-kernel", a.elf],
        stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    try:
        for _ in range(100):
            if os.path.exists(sock):
                break
            if proc.poll() is not None:
                raise RuntimeError(proc.stderr.read().decode(errors="replace").strip())
            time.sleep(0.05)
        sil = Sil(sock)
        sil.start()
        xcp = Xcp(VCAN)
        sil.wait_until(200_000_000)  # boot and first LED steps
        res = xcp.connect()
        print(f"CONNECT: {res.hex(' ')}  (byte order {'big' if xcp.order == '>' else 'little'} endian)")
        print("Parameters: " + ", ".join(f"{k} @ {v:#010x}" for k, v in addr.items()))

        phases = [
            {"red": 1, "blue": 1, "green": 1},
            {"red": 0, "blue": 1, "green": 1},
            {"red": 1, "blue": 0, "green": 1},
            {"red": 1, "blue": 1, "green": 0},
            {"red": 0, "blue": 0, "green": 0},
            {"red": 1, "blue": 1, "green": 1},
        ]
        failures = 0
        for p in phases:
            for name, v in p.items():
                xcp.write_u8(addr[name], v)
            back = {name: xcp.read_u8(addr[name]) for name in p}
            t_write = sil.time()
            t0, t1 = t_write + SETTLE_NS, t_write + SETTLE_NS + WINDOW_NS
            print(f"  red={p['red']} blue={p['blue']} green={p['green']}  read back {back}  "
                  f"window {t0 / 1e9:.2f}..{t1 / 1e9:.2f} s")
            if back != p:
                print("    read-back FAIL")
                failures += 1
            sil.wait_until(t1)
            failures += len(check_phase(sil, {k: bool(v) for k, v in p.items()}, t0, t1))
        xcp.cmd(0xFE)
        if sil.error:
            raise RuntimeError(f"SIL: {sil.error}")
        print("PASS" if not failures else f"FAIL: {failures} check(s)")
        return 1 if failures else 0
    finally:
        proc.kill()
        proc.wait()


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--qemu", default=DEFAULT_QEMU)
    ap.add_argument("--elf", default=DEFAULT_ELF)
    a = ap.parse_args()
    if os.environ.get(NS_FLAG) != "1":
        # A private network namespace with its own vcan; nothing else is on its bus.
        os.environ[NS_FLAG] = "1"
        os.execvp("unshare", ["unshare", "-rn", sys.executable, os.path.abspath(__file__), *sys.argv[1:]])
    try:
        return run(a)
    except (OSError, RuntimeError, subprocess.CalledProcessError) as e:
        print(f"xcp_blink_sil: {e}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
