#!/usr/bin/env python3
# Purpose: Measure the led_stress example's LED timing in QEMU through the e200 SIL harness.
# Rationale: SIL OBSERVE events carry the virtual time of each LED edge at 1 ns resolution,
#   so jitter is read from the emulated board without instrumenting the firmware.
# Assumptions: The QEMU fork's qemu-system-e200 with the devkit-mpc5744p machine and its SIL
#   interface (docs/system/ppc/e200-sil.rst, protocol version 2). Times are QEMU's, with
#   -icount, not those of the chip.
# Reference: plans/20261223_013413_led-stress-determinism.md
"""Run led_stress in QEMU and report LED edge timing.

Exit status: 0 when every --max-jitter-ns limit holds, 1 when one does not,
2 when the run itself fails.
"""
import argparse
import json
import os
import socket
import statistics
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_ELF = os.path.join(HERE, "..", "target", "target", "release", "image", "led_stress.elf")
DEFAULT_QEMU = os.environ.get(
    "E200_QEMU", "/projects/qemu/qemu-powerpc-e200-eabi/build/qemu-system-e200")

# Nominal timing of the example (src/bin/led_stress.rs).
RED_HALF_NS = 1_000_000          # one kernel tick at 1 kHz
GREEN_HALF_NS = 10_000           # GREEN_PERIOD_US
BLUE_BURST_PERIOD_NS = 10_000_000  # BLUE_EVERY_TICKS
BLUE_BURST_EDGES = 200           # BLUE_BURST
BLUE_GAP_NS = 100_000            # a longer gap between two blue edges ends a burst


def stats(xs):
    if not xs:
        return None
    return {
        "n": len(xs),
        "min": min(xs),
        "mean": statistics.fmean(xs),
        "max": max(xs),
        "sd": statistics.pstdev(xs),
    }


def collect(qemu, elf, shift, skip_ns, span_ns):
    """Return {led: [edge times in ns]} for edges in [start + skip, start + skip + span)."""
    tmp = tempfile.mkdtemp(prefix="led-stress-")
    sock_path = os.path.join(tmp, "sil.sock")
    proc = subprocess.Popen(
        [qemu, "-M", "devkit-mpc5744p,sil=sil",
         "-chardev", f"socket,id=sil,path={sock_path},server=on,wait=off",
         "-icount", f"shift={shift},sleep=off", "-display", "none", "-kernel", elf],
        stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    try:
        for _ in range(100):
            if os.path.exists(sock_path):
                break
            if proc.poll() is not None:
                raise RuntimeError(proc.stderr.read().decode(errors="replace").strip())
            time.sleep(0.05)
        s = socket.socket(socket.AF_UNIX)
        s.connect(sock_path)
        f = s.makefile("rw")
        f.write(json.dumps({"v": 2, "type": "HELLO", "seq": 0, "version": 2, "mode": "free"}) + "\n")
        f.flush()
        edges = {"red": [], "green": [], "blue": []}
        start = None
        while True:
            line = f.readline()
            if not line:
                raise RuntimeError("QEMU closed the SIL connection")
            m = json.loads(line)
            if m.get("type") == "ERROR":
                raise RuntimeError(f"SIL error: {m}")
            if m.get("type") != "OBSERVE" or not m["id"].startswith("led:D7-"):
                continue
            t = m["t"]
            if start is None:
                start = t
            if t < start + skip_ns:
                continue
            if t >= start + skip_ns + span_ns:
                return edges, start
            edges[m["id"][len("led:D7-"):]].append(t)
    finally:
        proc.kill()
        proc.wait()


def report(edges):
    """Print the tables; return {led: peak jitter in ns}."""
    jitter = {}

    def line(name, s, nominal):
        if s is None:
            print(f"  {name:28s} no edges")
            return
        dev = max(abs(s["min"] - nominal), abs(s["max"] - nominal)) if nominal else None
        print(f"  {name:28s} n={s['n']:7d}  min={s['min']:11.0f}  mean={s['mean']:13.1f}  "
              f"max={s['max']:11.0f}  sd={s['sd']:9.1f}  p-p={s['max'] - s['min']:9.0f}"
              + (f"  |dev|max={dev:9.0f}" if dev is not None else ""))

    print("Half-periods in ns of virtual time (edge to edge):")
    for led, nominal in (("red", RED_HALF_NS), ("green", GREEN_HALF_NS)):
        d = [b - a for a, b in zip(edges[led], edges[led][1:])]
        s = stats(d)
        line(f"{led} (nominal {nominal})", s, nominal)
        if s:
            jitter[led] = max(abs(s["min"] - nominal), abs(s["max"] - nominal))

    bursts, cur = [], []
    for t in edges["blue"]:
        if cur and t - cur[-1] > BLUE_GAP_NS:
            bursts.append(cur)
            cur = []
        cur.append(t)
    if cur:
        bursts.append(cur)
    full = [b for b in bursts if len(b) == BLUE_BURST_EDGES]
    inside = [b - a for burst in full for a, b in zip(burst, burst[1:])]
    starts = [b[0] for b in full]
    s_in = stats(inside)
    line("blue in-burst", s_in, None)
    s_start = stats([b - a for a, b in zip(starts, starts[1:])])
    line(f"blue burst start (nom {BLUE_BURST_PERIOD_NS})", s_start, BLUE_BURST_PERIOD_NS)
    if s_start:
        jitter["blue"] = max(abs(s_start["min"] - BLUE_BURST_PERIOD_NS),
                             abs(s_start["max"] - BLUE_BURST_PERIOD_NS))
    print(f"  blue bursts: {len(bursts)} seen, {len(full)} complete with {BLUE_BURST_EDGES} edges")
    if s_in:
        print(f"  blue fastest toggle: {1e3 / s_in['min']:.2f} MHz edge rate "
              f"(mean {1e3 / s_in['mean']:.2f} MHz, square wave {0.5e3 / s_in['mean']:.2f} MHz)")
    return jitter


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--qemu", default=DEFAULT_QEMU, help="qemu-system-e200 (default: $E200_QEMU or the fork build)")
    ap.add_argument("--elf", default=DEFAULT_ELF)
    ap.add_argument("--shift", type=int, default=2, help="-icount shift: 2 is 4 ns per instruction")
    ap.add_argument("--skip-ms", type=float, default=10.0, help="virtual time ignored after the first LED edge")
    ap.add_argument("--span-ms", type=float, default=1000.0, help="virtual time measured")
    ap.add_argument("--max-jitter-ns", action="append", default=[], metavar="LED=NS",
                    help="fail if the LED's peak deviation from nominal exceeds NS (red, green, blue)")
    a = ap.parse_args()
    limits = {}
    for spec in a.max_jitter_ns:
        led, _, ns = spec.partition("=")
        limits[led] = int(ns)
    try:
        edges, start = collect(a.qemu, a.elf, a.shift, int(a.skip_ms * 1e6), int(a.span_ms * 1e6))
    except (OSError, RuntimeError) as e:
        print(f"led_stress_sil: {e}", file=sys.stderr)
        return 2
    print(f"{os.path.basename(a.elf)}: {a.span_ms:g} ms of virtual time from t={start / 1e6:.3f} ms "
          f"+ {a.skip_ms:g} ms, -icount shift={a.shift} ({1 << a.shift} ns/insn)")
    jitter = report(edges)
    failed = [led for led, ns in limits.items() if jitter.get(led, float("inf")) > ns]
    for led in failed:
        print(f"FAIL {led}: peak deviation {jitter.get(led)} ns > {limits[led]} ns")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
