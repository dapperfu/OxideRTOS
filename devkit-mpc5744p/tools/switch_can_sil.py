#!/usr/bin/env python3
# Purpose: Closed-loop test of the DEVKIT demo's 0x111 switch frame in QEMU: press SW1/SW2
#   through the e200 SIL harness and check the bits the firmware sends on CAN0.
# Rationale: Lockstep SIL runs the machine to known virtual times, so each check follows a
#   fixed settle time; QEMU's candump backend writes each frame as it goes on the bus.
# Assumptions: The QEMU fork's qemu-system-e200 (devkit-mpc5744p machine, SIL protocol 2,
#   can-bus and can-host-candump objects). Frame layout: 1 byte, bit 0 SW1, bit 1 SW2, 1 = pressed.
# Reference: plans/20261223_015447_can-switches-0x111.md
"""Press SW1/SW2 in QEMU and check the 0x111 CAN frame.

Exit status: 0 all states match, 1 a mismatch, 2 the run itself failed.
"""
import argparse
import json
import os
import re
import socket
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_ELF = os.path.join(HERE, "..", "target", "target", "release", "image", "devkit-mpc5744p.elf")
DEFAULT_QEMU = os.environ.get(
    "E200_QEMU", "/projects/qemu/qemu-powerpc-e200-eabi/build/qemu-system-e200")
FRAME = re.compile(r"\s(?P<id>[0-9A-F]{3})#(?P<data>[0-9A-F]*)$")
# (SW1, SW2) in the order they are applied; ends released so a stuck bit shows.
STATES = [(0, 0), (1, 0), (0, 1), (1, 1), (0, 0)]


class Sil:
    def __init__(self, path):
        self.s = socket.socket(socket.AF_UNIX)
        self.s.connect(path)
        self.f = self.s.makefile("rw")
        self.seq = 0

    def send(self, **msg):
        self.seq += 1
        self.f.write(json.dumps({"v": 2, "seq": self.seq, **msg}) + "\n")
        self.f.flush()
        return self.seq

    def wait(self, *types):
        while True:
            line = self.f.readline()
            if not line:
                raise RuntimeError("QEMU closed the SIL connection")
            m = json.loads(line)
            if m.get("type") == "ERROR":
                raise RuntimeError(f"SIL error: {m}")
            if m.get("type") in types:
                return m


def frames(log, ident):
    out = []
    with open(log) as f:
        for line in f:
            m = FRAME.search(line.strip())
            if m and m["id"] == ident:
                out.append(bytes.fromhex(m["data"]))
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--qemu", default=DEFAULT_QEMU)
    ap.add_argument("--elf", default=DEFAULT_ELF)
    ap.add_argument("--settle-ms", type=int, default=300, help="virtual time per switch state")
    a = ap.parse_args()

    tmp = tempfile.mkdtemp(prefix="switch-can-")
    sock, log = os.path.join(tmp, "sil.sock"), os.path.join(tmp, "can.log")
    proc = subprocess.Popen(
        [a.qemu, "-object", "can-bus,id=canbus0",
         "-object", f"can-host-candump,id=canlog0,file={log},if=can0,canbus=canbus0",
         "-M", "devkit-mpc5744p,canbus0=canbus0,sil=sil",
         "-chardev", f"socket,id=sil,path={sock},server=on,wait=off",
         "-icount", "shift=2,sleep=off", "-display", "none", "-kernel", a.elf],
        stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    failed = 0
    try:
        for _ in range(100):
            if os.path.exists(sock):
                break
            if proc.poll() is not None:
                raise RuntimeError(proc.stderr.read().decode(errors="replace").strip())
            time.sleep(0.05)
        sil = Sil(sock)
        sil.send(type="HELLO", version=2, mode="lockstep")
        sil.wait("READY")
        sync = sil.wait("SYNC")
        t = sync["t"]
        print(f"{'SW1':>3} {'SW2':>3}  {'expect':>6}  {'got':>6}  frames  t(ms)")
        for sw1, sw2 in STATES:
            for part, v in (("SW1", sw1), ("SW2", sw2)):
                sil.send(type="DRIVE", id=f"part:{part}", value=v)
                sil.wait("ACK")
            t += a.settle_ms * 1_000_000
            sil.send(type="CONTINUE", ref=sync["seq"], until=t)
            sync = sil.wait("SYNC")
            got = frames(log, "111")
            expect = sw1 | sw2 << 1
            last = got[-1] if got else None
            ok = last is not None and len(last) == 1 and last[0] == expect
            failed += not ok
            print(f"{sw1:3d} {sw2:3d}  {expect:#6x}  {last.hex() if last is not None else '-':>6}  "
                  f"{len(got):6d}  {sync['t'] / 1e6:6.0f}  {'ok' if ok else 'FAIL'}")
        n111, n4b3 = len(frames(log, "111")), len(frames(log, "4B3"))
        span_ms = len(STATES) * a.settle_ms
        print(f"0x111 frames: {n111}, 0x4B3 heartbeats: {n4b3} in {span_ms} ms "
              f"(100 ms period gives about {span_ms // 100})")
    except (OSError, RuntimeError) as e:
        print(f"switch_can_sil: {e}", file=sys.stderr)
        return 2
    finally:
        proc.kill()
        proc.wait()
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
