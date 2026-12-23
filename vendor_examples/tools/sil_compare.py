#!/usr/bin/env python3
# Purpose: Check a vendor example port against its NXP C original with the same SIL tests:
#   the C example's qemu_test.py and tests/sil_survey.py with the port's sil_stimulus.json.
# Rationale: The C example is the gold standard, so the port must give the same verdicts and
#   the same pin and CAN behaviour, including where the C image itself fails a check.
#   Each QEMU run gets a private vcan0 in an unprivileged network namespace.
# Assumptions: The NXP examples tree, the QEMU fork's qemu-system-e200 and its source tree
#   (scripts/e200_sil.py), unshare(1), ip(8) and the vcan module.
# Reference: plans/20261223_024108_vendor-examples-rust-ports.md
"""Compare a vendor_examples port with its NXP C original under the same SIL tests.

Exit status: 0 equivalent, 1 a difference, 2 the run itself failed.
"""
import argparse
import atexit
import glob
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
VE = os.path.dirname(HERE)
NXP = os.environ.get("NXP_EXAMPLES", "/projects/DEVKIT-MPC5744P-Examples")
QEMU = os.environ.get("E200_QEMU", "/projects/qemu/qemu-powerpc-e200-eabi/build/qemu-system-e200")
QEMU_SRC = os.environ.get("E200_QEMU_SRC", "/projects/qemu/qemu-powerpc-e200-eabi")
NM = "/opt/e200-toolchain/bin/powerpc-unknown-eabi-llvm-nm"
C_SOURCE = {"how": "given with --c-elf"}  # filled in by committed_elf / built_elf for the record
NS_SH = "ip link add vcan0 type vcan && ip link set vcan0 up && exec \"$@\""


def in_ns(cmd, timeout):
    """Run cmd in a new user and network namespace with its own vcan0."""
    return subprocess.run(["unshare", "-rn", "sh", "-c", NS_SH, "sh", *cmd],
                          capture_output=True, text=True, timeout=timeout)


def qemu_test(c_dir, elf):
    """Verdict lines of the C example's qemu_test.py on elf (None when it has none)."""
    script = os.path.join(c_dir, "qemu_test.py")
    if not os.path.exists(script):
        return None
    # qemu_test.py makes its own namespace; QEMU_TEST_IN_NS=1 would skip that, so run it plainly.
    r = subprocess.run([sys.executable, script, "--qemu", QEMU, "--nm", NM, elf],
                       capture_output=True, text=True, timeout=1800)
    return [l for l in r.stdout.splitlines() if l.startswith(("PASS:", "FAIL:"))]


# Wall-clock limit of one survey. HeartBeatCAN's C image idles in a tickless wait that QEMU's virtual
# clock crosses slowly, so it needs far longer than the others (--survey-timeout).
SURVEY_TIMEOUT_S = 1800


def survey(elf, stimulus, ms, out, full=False):
    cmd = [sys.executable, os.path.join(NXP, "tests", "sil_survey.py"), "--qemu", QEMU,
           "--qemu-src", QEMU_SRC, "--nm", NM, "--elf", elf, "--ms", str(ms), "--can-if", "vcan0",
           "--out", out] + (["--full"] if full else [])
    if stimulus:
        cmd += ["--stimulus", stimulus]
    r = in_ns(cmd, timeout=SURVEY_TIMEOUT_S)
    if not os.path.exists(out):
        raise RuntimeError(f"sil_survey failed on {elf}:\n{r.stdout[-2000:]}\n{r.stderr[-2000:]}")
    with open(out) as f:
        return json.load(f)


def compare_events(name, a, b, tol_ms, diffs):
    """Compare two lists of [t_ms, value, ...]: same values in order, times within tol_ms."""
    if len(a) != len(b):
        diffs.append(f"{name}: {len(a)} vs {len(b)} entries")
        return
    for (ta, va, *_), (tb, vb, *_) in zip(a, b):
        if va != vb:
            diffs.append(f"{name}: {va} at {ta:.3f} ms vs {vb} at {tb:.3f} ms")
            return
        if abs(ta - tb) > tol_ms:
            diffs.append(f"{name}: {va} at {ta:.3f} ms vs {tb:.3f} ms (more than {tol_ms} ms apart)")
            return


def compare_surveys(c, r, tol_ms):
    diffs = []
    for sig in sorted(set(c["edges"]) | set(r["edges"])):
        ec, er = c["edges"].get(sig), r["edges"].get(sig)
        if not ec or not er:
            diffs.append(f"{sig}: only in {'C' if ec else 'Rust'}")
            continue
        if ec["count"] != er["count"]:
            diffs.append(f"{sig}: {ec['count']} vs {er['count']} changes")
        compare_events(f"{sig} first", ec["first"], er["first"], tol_ms, diffs)
        compare_events(f"{sig} last", ec["last"], er["last"], tol_ms, diffs)
    if c["can"]["ids"] != r["can"]["ids"]:
        diffs.append(f"CAN frame counts: {c['can']['ids']} vs {r['can']['ids']}")
    for part in ("first", "last"):
        fc = [[f["t_ms"], (f["dir"], f["id"], f["data"])] for f in c["can"].get(part, [])]
        fr = [[f["t_ms"], (f["dir"], f["id"], f["data"])] for f in r["can"].get(part, [])]
        compare_events(f"CAN {part}", fc, fr, tol_ms, diffs)
    # Purpose: With full traces (--record), every CAN frame and every pin change, in order.
    # Rationale: The summary keeps only the first and last few frames and per-identifier counts, which
    #   missed two frames sent in swapped order in the middle of a run.
    # Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
    if "trace" in c and "trace" in r:
        fc = [[f["t_ms"], (f["dir"], f["id"], f["data"])] for f in c["trace"].get("can", [])]
        fr = [[f["t_ms"], (f["dir"], f["id"], f["data"])] for f in r["trace"].get("can", [])]
        compare_events("CAN frame sequence", fc, fr, tol_ms, diffs)
        for sig in sorted(set(c["trace"].get("edges", {})) & set(r["trace"].get("edges", {}))):
            compare_events(f"{sig} changes", c["trace"]["edges"][sig], r["trace"]["edges"][sig], tol_ms, diffs)
    for key in ("serial0_linflexd0", "serial1_linflexd1"):
        if c[key] != r[key]:
            diffs.append(f"{key}: {c[key]} vs {r[key]}")
    if c["diag"] != r["diag"]:
        diffs.append(f"SIL diagnostics: {c['diag']} vs {r['diag']}")
    if len(c["resets"]) != len(r["resets"]):
        diffs.append(f"resets: {c['resets']} vs {r['resets']}")
    return diffs


# Purpose: Give the path of the C ELF as committed at HEAD of the NXP repository.
# Rationale: The committed build is the gold standard; a working-tree ELF can be rebuilt under the comparison.
# Assumptions: The NXP examples checkout is a git repository with the ELF tracked.
# Constraints: No fallback to the working tree, so a missing commit is reported, not hidden.
# Reference: plans/20261223_070849_sil-compare-committed-c-build.md
def committed_elf(c_dir, name, tmp):
    rel = os.path.relpath(os.path.join(c_dir, name + ".elf"), NXP)
    blob = subprocess.run(["git", "-C", NXP, "show", "HEAD:" + rel], capture_output=True)
    if blob.returncode != 0:
        return built_elf(c_dir, name)
    rev = subprocess.run(["git", "-C", NXP, "log", "-1", "--format=%h %cs", "--", rel],
                         capture_output=True, text=True).stdout.strip()
    out = os.path.join(tmp, name + ".elf")
    with open(out, "wb") as f:
        f.write(blob.stdout)
    work = os.path.join(c_dir, name + ".elf")
    if os.path.exists(work) and open(work, "rb").read() != blob.stdout:
        print(f"sil_compare: note: working-tree {rel} differs from the committed one, which is used")
    print(f"C commit: {rev}")
    C_SOURCE.update(how="committed", commit=rev)
    return out


# Purpose: Build the C example from its committed sources when its ELF is not committed.
# Rationale: Most NXP examples commit sources only; a clean make of an unmodified tree is that commit's build.
# Assumptions: make in the example directory writes <name>.elf there (make/include.mk).
# Constraints: Refuses when tracked files of the repository differ from HEAD, so the build is the commit.
# Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
def built_elf(c_dir, name):
    dirty = subprocess.run(["git", "-C", NXP, "status", "--porcelain", "--untracked-files=no"],
                           capture_output=True, text=True).stdout.strip()
    if dirty:
        print(f"sil_compare: {name}.elf is not committed and {NXP} has local changes:\n{dirty}",
              file=sys.stderr)
        return None
    for target in ("clean", "all"):
        r = subprocess.run(["make", "-C", c_dir, target], capture_output=True, text=True)
        if r.returncode != 0 and target == "all":
            print(f"sil_compare: make of {c_dir} failed:\n{r.stdout[-2000:]}{r.stderr[-2000:]}",
                  file=sys.stderr)
            return None
    rev = subprocess.run(["git", "-C", NXP, "rev-parse", "--short", "HEAD"],
                         capture_output=True, text=True).stdout.strip()
    print(f"C commit: built by make from {rev} (the ELF is not committed)")
    C_SOURCE.update(how="built by make from the committed sources", commit=rev)
    return os.path.join(c_dir, name + ".elf")


def recheck(record, tol_ms):
    """Compare the two saved surveys of a --record directory again and rewrite its verdict."""
    def load(path):
        with open(path) as f:
            return json.load(f)
    c, r = (load(os.path.join(record, n)) for n in ("c.json", "r.json"))
    path = os.path.join(record, "meta.json")
    meta = load(path)
    diffs = compare_surveys(c, r, tol_ms)
    qt = meta.get("qemu_test") or {}
    failed = bool(diffs) or qt.get("c") != qt.get("rust")
    meta.update(diffs=diffs, verdict="DIFFERENT" if failed else "EQUIVALENT")
    with open(path, "w") as f:
        json.dump(meta, f, indent=1)
    for d in diffs:
        print(f"  DIFF {d}")
    print(meta["verdict"])
    return 1 if failed else 0


def main():
    if len(sys.argv) == 3 and sys.argv[1] == "--recheck":
        return recheck(sys.argv[2], 1.0)
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("example", help="vendor_examples/<group>/<name>")
    ap.add_argument("--ms", type=int, default=3000, help="virtual time of each survey")
    ap.add_argument("--tol-ms", type=float, default=1.0, help="allowed time difference of an event")
    ap.add_argument("--c-elf", help="C ELF to run instead of the one committed in the NXP repository")
    ap.add_argument("--record", help="directory to keep both full survey records, verdicts and the result in")
    ap.add_argument("--survey-timeout", type=int, default=1800, help="wall-clock seconds allowed per survey")
    a = ap.parse_args()
    global SURVEY_TIMEOUT_S
    SURVEY_TIMEOUT_S = a.survey_timeout

    port = os.path.abspath(a.example)
    group, name = port.split(os.sep)[-2:]
    c_dir = os.path.join(NXP, "examples", group, name)
    tmp_c = tempfile.mkdtemp(prefix="sil_compare_c_")
    atexit.register(shutil.rmtree, tmp_c, True)
    c_elf = os.path.abspath(a.c_elf) if a.c_elf else committed_elf(c_dir, name, tmp_c)
    if c_elf is None:
        return 2
    rust = [e for e in glob.glob(os.path.join(port, "target", "target", "release", "image", "*.elf"))]
    stimulus = os.path.join(port, "sil_stimulus.json")
    stimulus = stimulus if os.path.exists(stimulus) else None
    if not os.path.exists(c_elf) or len(rust) != 1:
        print(f"sil_compare: need {c_elf} and one built Rust ELF in {port} (run make)", file=sys.stderr)
        return 2
    r_elf = rust[0]
    print(f"C:    {c_elf}\nRust: {r_elf}\nStimulus: {stimulus or 'none'}, {a.ms} ms, tolerance {a.tol_ms} ms")

    failed = False
    try:
        tc, tr = qemu_test(c_dir, c_elf), qemu_test(c_dir, r_elf)
        if tc is not None:
            print("\nqemu_test.py (C | Rust):")
            for i in range(max(len(tc), len(tr))):
                lc = tc[i] if i < len(tc) else "-"
                lr = tr[i] if i < len(tr) else "-"
                print(f"  {'same' if lc == lr else 'DIFF'}  {lc}  |  {lr.split(':')[0]}")
            if tc != tr:
                failed = True
        with tempfile.TemporaryDirectory() as tmp:
            out = a.record or tmp
            os.makedirs(out, exist_ok=True)
            sc = survey(c_elf, stimulus, a.ms, os.path.join(out, "c.json"), full=bool(a.record))
            sr = survey(r_elf, stimulus, a.ms, os.path.join(out, "r.json"), full=bool(a.record))
    except (OSError, RuntimeError, subprocess.TimeoutExpired) as e:
        print(f"sil_compare: {e}", file=sys.stderr)
        return 2

    print("\nsil_survey.py signals (changes C | Rust):")
    for sig in sorted(set(sc["edges"]) | set(sr["edges"])):
        nc = sc["edges"].get(sig, {}).get("count", 0)
        nr = sr["edges"].get(sig, {}).get("count", 0)
        print(f"  {sig:22s} {nc:6d} | {nr:6d}")
    print(f"  CAN {sc['can']['ids']} | {sr['can']['ids']}")
    print(f"  unmodelled modules touched: C {sorted(sc['unimp'])} | Rust {sorted(sr['unimp'])}")
    print(f"  PC at the end: C {sc['nip_sym']} | Rust {sr['nip_sym']}")
    diffs = compare_surveys(sc, sr, a.tol_ms)
    for d in diffs:
        print(f"  DIFF {d}")
    failed = failed or bool(diffs)
    print("\nEQUIVALENT" if not failed else "\nDIFFERENT")
    if a.record:
        write_record(a, port, c_elf, r_elf, stimulus, tc, tr, diffs, failed)
    return 1 if failed else 0


# Purpose: Keep what a comparison page needs next to the two survey records.
# Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
def write_record(a, port, c_elf, r_elf, stimulus, tc, tr, diffs, failed):
    def git(repo, *args):
        return subprocess.run(["git", "-C", repo, *args], capture_output=True, text=True).stdout.strip()
    here = os.path.dirname(os.path.abspath(__file__))
    root = os.path.dirname(os.path.dirname(here))
    qv = subprocess.run([QEMU, "--version"], capture_output=True, text=True).stdout.splitlines()
    meta = {
        "example": os.path.relpath(port, os.path.join(root, "vendor_examples")),
        "c_elf": os.path.basename(c_elf), "rust_elf": os.path.basename(r_elf), "c_source": C_SOURCE,
        "nxp_commit": git(NXP, "rev-parse", "--short", "HEAD"),
        "oxidertos_commit": git(root, "rev-parse", "--short", "HEAD"),
        # The port's own files changed or untracked at the time of the run: the commit above lacks them.
        "port_uncommitted": bool(git(root, "status", "--porcelain", "--", os.path.relpath(port, root))),
        "qemu": QEMU, "qemu_version": qv[0] if qv else "", "qemu_commit": git(QEMU_SRC, "rev-parse", "--short", "HEAD"),
        "stimulus": json.load(open(stimulus))["steps"] if stimulus else [],
        "ms": a.ms, "tol_ms": a.tol_ms,
        "qemu_test": {"c": tc, "rust": tr},
        "diffs": diffs, "verdict": "DIFFERENT" if failed else "EQUIVALENT",
        "date": subprocess.run(["date", "-u", "+%Y-%m-%d %H:%M UTC"], capture_output=True, text=True).stdout.strip(),
    }
    with open(os.path.join(a.record, "meta.json"), "w") as f:
        json.dump(meta, f, indent=1)


if __name__ == "__main__":
    sys.exit(main())
