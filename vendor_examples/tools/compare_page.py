#!/usr/bin/env python3
# Purpose: Write the comparison page of one vendor port from its sil_compare.py --record directory.
# Rationale: A page built only from the recorded QEMU captures shows the evidence itself (every pin,
#   LED, CAN frame and UART byte of both images), not a summary someone typed.
# Assumptions: DIR holds meta.json, c.json and r.json as sil_compare.py --record writes them, the
#   surveys run with --full.
# Constraints: Python standard library only; one self-contained HTML file with inline SVG, no script.
# Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
"""Write docs/vendor/examples/<group>/<name>/index.html from a sil_compare.py record.

usage: compare_page.py RECORD_DIR OUT_HTML
"""
import html
import json
import os
import sys

LEVEL = {"high": 1.0, "on": 1.0, "low": 0.0, "off": 0.0}
C_COLOR, R_COLOR = "#b5532a", "#2a6fb5"
W, LEFT, RIGHT = 960, 170, 20


def esc(x):
    return html.escape(str(x))


def y_of(level):
    if isinstance(level, (int, float)):
        return None
    return LEVEL.get(level, 0.5)


def edges(rec, sig):
    return rec.get("trace", {}).get("edges", {}).get(sig, [])


def paired_dt(a, b):
    """Largest |t_C - t_Rust| over edges paired in order with the same value (None if they differ)."""
    if len(a) != len(b):
        return None
    worst = 0.0
    for (ta, va, *_), (tb, vb, *_) in zip(a, b):
        if va != vb:
            return None
        worst = max(worst, abs(ta - tb))
    return worst


def xpos(t, t0, t1):
    return LEFT + (W - LEFT - RIGHT) * (min(max(t, t0), t1) - t0) / (t1 - t0)


def step_path(ev, t0, t1, top, h):
    """SVG path of a digital trace: level held until the next edge."""
    if not ev:
        return "", []
    pts, labels = [], []
    level = None
    for t, v, *_ in ev:
        y = y_of(v)
        if y is None:
            labels.append((t, v))
            continue
        yy = top + h * (1 - y)
        if level is None:
            pts.append(f"M{xpos(t, t0, t1):.1f},{yy:.1f}")
        else:
            pts.append(f"H{xpos(t, t0, t1):.1f}V{yy:.1f}")
        level = yy
        if y == 0.5:
            labels.append((t, v))
    if level is not None:
        pts.append(f"H{xpos(t1, t0, t1):.1f}")
    return "".join(pts), labels


def axis(t0, t1, y, ticks=8):
    out = [f'<line x1="{LEFT}" y1="{y}" x2="{W - RIGHT}" y2="{y}" stroke="#999"/>']
    for i in range(ticks + 1):
        t = t0 + (t1 - t0) * i / ticks
        x = xpos(t, t0, t1)
        out.append(f'<line x1="{x:.1f}" y1="{y}" x2="{x:.1f}" y2="{y + 4}" stroke="#999"/>')
        out.append(f'<text x="{x:.1f}" y="{y + 16}" font-size="11" text-anchor="middle">{t:.4g} ms</text>')
    return out


def signal_plot(c, r, sigs, t0, t1, title):
    """One SVG: per signal a C trace above a Rust trace."""
    row, h = 46, 14
    height = 30 + row * len(sigs) + 26
    out = [f'<svg viewBox="0 0 {W} {height}" width="100%" role="img" aria-label="{esc(title)}" '
           f'xmlns="http://www.w3.org/2000/svg" font-family="monospace">']
    for i, s in enumerate(sigs):
        top = 20 + i * row
        stim = any(e[2:3] == ["part"] for e in edges(c, s))
        out.append(f'<text x="4" y="{top + 18}" font-size="12">{esc(s)}</text>')
        if stim:
            out.append(f'<text x="4" y="{top + 31}" font-size="9" fill="#777">stimulus</text>')
        out.append(f'<text x="{LEFT - 8}" y="{top + 11}" font-size="10" text-anchor="end" fill="{C_COLOR}">C</text>')
        out.append(f'<text x="{LEFT - 8}" y="{top + h + 17}" font-size="10" text-anchor="end" fill="{R_COLOR}">Rust</text>')
        for k, (rec, color, dy) in enumerate(((c, C_COLOR, 0), (r, R_COLOR, h + 6))):
            d, labels = step_path(edges(rec, s), t0, t1, top + dy, h)
            if d:
                out.append(f'<path d="{d}" fill="none" stroke="{color}" stroke-width="1.4"/>')
            for t, v in labels[:6]:
                out.append(f'<text x="{xpos(t, t0, t1) + 2:.1f}" y="{top + dy + 10}" font-size="9" fill="{color}">{esc(v)}</text>')
        out.append(f'<line x1="{LEFT}" y1="{top + row - 4}" x2="{W - RIGHT}" y2="{top + row - 4}" stroke="#eee"/>')
    out += axis(t0, t1, height - 24)
    out.append("</svg>")
    return "\n".join(out)


def can_plot(c, r, t0, t1):
    fc, fr = c.get("trace", {}).get("can", []), r.get("trace", {}).get("can", [])
    ids = sorted({f"{f['dir']} {f['id']}" for f in fc + fr})
    if not ids:
        return ""
    row = 40
    height = 30 + row * len(ids) + 26
    out = [f'<svg viewBox="0 0 {W} {height}" width="100%" role="img" aria-label="CAN frames" '
           f'xmlns="http://www.w3.org/2000/svg" font-family="monospace">']
    for i, key in enumerate(ids):
        top = 20 + i * row
        out.append(f'<text x="4" y="{top + 16}" font-size="12">{esc(key)}</text>')
        for frames, color, dy in ((fc, C_COLOR, 0), (fr, R_COLOR, 16)):
            for f in frames:
                if f"{f['dir']} {f['id']}" == key and t0 <= f["t_ms"] <= t1:
                    x = xpos(f["t_ms"], t0, t1)
                    out.append(f'<line x1="{x:.1f}" y1="{top + dy}" x2="{x:.1f}" y2="{top + dy + 12}" stroke="{color}"/>')
    out += axis(t0, t1, height - 24)
    out.append("</svg>")
    return "\n".join(out)


def uart_text(rec, key):
    raw = bytes.fromhex(rec.get("trace", {}).get(key, ""))
    return raw.decode("latin-1")


def table(rows, head):
    out = ["<table><tr>" + "".join(f"<th>{esc(h)}</th>" for h in head) + "</tr>"]
    for row in rows:
        out.append("<tr>" + "".join(f"<td>{c}</td>" for c in row) + "</tr>")
    out.append("</table>")
    return "\n".join(out)


def main():
    rec_dir, out_html = sys.argv[1], sys.argv[2]
    meta = json.load(open(os.path.join(rec_dir, "meta.json")))
    c = json.load(open(os.path.join(rec_dir, "c.json")))
    r = json.load(open(os.path.join(rec_dir, "r.json")))
    name = meta["example"].split("/")[-1]
    ms = meta["ms"]
    sigs = sorted(set(c["edges"]) | set(r["edges"]))
    eq = meta["verdict"] == "EQUIVALENT"

    # Per-signal evidence from the full traces.
    sig_rows, worst = [], 0.0
    for s in sigs:
        a, b = edges(c, s), edges(r, s)
        dt = paired_dt(a, b)
        if dt is not None:
            worst = max(worst, dt)
        first = lambda ev: f"{ev[0][0]:.3f} ms {esc(ev[0][1])}" if ev else "-"
        sig_rows.append([esc(s), len(a), len(b), first(a), first(b),
                         f"{dt * 1000:.0f} µs" if dt is not None else "<b>differ</b>"])
    fc, fr = c.get("trace", {}).get("can", []), r.get("trace", {}).get("can", [])
    can_same = [(f["dir"], f["id"], f["data"]) for f in fc] == [(f["dir"], f["id"], f["data"]) for f in fr]
    can_dt = max((abs(x["t_ms"] - y["t_ms"]) for x, y in zip(fc, fr)), default=0.0) if can_same else None
    u = {k: (uart_text(c, k), uart_text(r, k)) for k in ("serial0", "serial1")}

    # Start-up window: up to a little after the latest first edge.
    firsts = [e[0] for s in sigs for ev in (edges(c, s), edges(r, s)) for e in ev[:1] if e[2:3] == ["mcu"]]
    t_start = min(ms, max(firsts) * 1.25 + 1) if firsts else ms
    if t_start >= ms * 0.9:
        t_start = min(ms, 60.0)

    tc, tr = meta["qemu_test"]["c"], meta["qemu_test"]["rust"]
    test_rows = []
    if tc is not None:
        for i in range(max(len(tc), len(tr or []))):
            lc = tc[i] if i < len(tc) else "-"
            lr = tr[i] if tr and i < len(tr) else "-"
            vc, txt = (lc.split(":", 1) + [""])[:2]
            vr = lr.split(":", 1)[0]
            test_rows.append([esc(txt.strip()), esc(vc), esc(vr), "same" if lc == lr else "<b>DIFF</b>"])

    port_note = (", with the port's files as they were before their own commit"
                 if meta.get("port_uncommitted", True) else "")
    verdict_cls = "eq" if eq else "diff"
    parts = [f"""<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8">
<title>{esc(name)}: C and Rust compared under QEMU SIL</title>
<meta name="viewport" content="width=device-width, initial-scale=1">
<style>
body{{font-family:system-ui,sans-serif;max-width:1000px;margin:2em auto;padding:0 1em;color:#222;line-height:1.45}}
h1{{font-size:1.6em}} h2{{margin-top:1.8em;border-bottom:1px solid #ddd}}
table{{border-collapse:collapse;margin:.6em 0;font-size:.9em}} td,th{{border:1px solid #ccc;padding:3px 8px;text-align:left}}
th{{background:#f4f4f4}} .eq{{color:#17702a}} .diff{{color:#b00}} pre{{background:#f7f7f7;padding:.6em;overflow:auto;font-size:.82em;max-height:22em}}
.k{{display:inline-block;width:1.4em;height:.3em;vertical-align:middle;margin:0 .3em}} .cols{{display:grid;grid-template-columns:1fr 1fr;gap:1em}}
</style></head><body>
<p><a href="../../index.html">All vendor example comparisons</a></p>
<h1>{esc(name)}</h1>
<p>NXP's C example <code>examples/{esc(meta['example'])}</code> and its Rust port on oxidertos-hal
(<code>vendor_examples/{esc(meta['example'])}</code>), run side by side in the e200 QEMU fork under the
software-in-the-loop harness. Every plot below is drawn from the recorded QEMU captures, not typed in.</p>
<p><b>Result: <span class="{verdict_cls}">{esc(meta['verdict'])}</span></b>
(tolerance {meta['tol_ms']} ms per event over {ms} ms of virtual time).
<span class="k" style="background:{C_COLOR}"></span>C <span class="k" style="background:{R_COLOR}"></span>Rust</p>

<h2>Justification for publication</h2>
<ul>
<li>The C image is the gold standard: {esc(meta['c_elf'])}, {esc(meta.get('c_source', {}).get('how', 'from the NXP repository'))}
at NXP repository commit {esc(meta.get('c_source', {}).get('commit', meta['nxp_commit']))}.
The Rust image is {esc(meta['rust_elf'])} from OxideRTOS at {esc(meta['oxidertos_commit'])}{port_note}.</li>
<li>Both ran the same stimulus on the same emulator ({esc(meta['qemu_version'])}, git {esc(meta['qemu_commit'])}),
deterministic instruction counting, strict lockstep.</li>
<li>Signals: {len(sigs)} pins and LEDs; {sum(1 for x in sig_rows if 'differ' not in str(x[5]))} change the same number of times
with the same values, the largest time difference of any paired change being {worst * 1000:.0f} µs.</li>
<li>CAN: {len(fc)} frames in the C run, {len(fr)} in the Rust run (frames the harness sent as stimulus included); identifiers, data and order {'identical' if can_same else '<b>differ</b>'}
{f'(largest time difference {can_dt * 1000:.0f} µs)' if can_same and fc else ''}.</li>
<li>UART: LINFlexD_0 {'identical' if u['serial0'][0] == u['serial0'][1] else '<b>differs</b>'} ({len(u['serial0'][0])} bytes),
LINFlexD_1 {'identical' if u['serial1'][0] == u['serial1'][1] else '<b>differs</b>'} ({len(u['serial1'][0])} bytes).</li>
<li>The example's own qemu_test.py: {'not present' if tc is None else f'{sum(1 for x in test_rows if x[3] == "same")} of {len(test_rows)} verdicts the same on both images'}.</li>
<li>Limits: SIL shows what the QEMU model shows. Analog levels, clock outputs, electrical timing and anything the
model does not implement are not evidence here; QEMU charges a fixed time per instruction, so absolute timing is
the model's, not the chip's. The comparison holds for this stimulus and this window.</li>
</ul>
"""]
    if meta["diffs"]:
        parts.append("<h2>Differences</h2><ul>" + "".join(f"<li>{esc(d)}</li>" for d in meta["diffs"]) + "</ul>")
    if sigs:
        parts.append(f"<h2>Pins and LEDs, whole run (0–{ms} ms)</h2>")
        parts.append(signal_plot(c, r, sigs, 0.0, float(ms), "pins and LEDs, whole run"))
        parts.append(f"<h2>Start-up (0–{t_start:.4g} ms)</h2>")
        parts.append(signal_plot(c, r, sigs, 0.0, t_start, "pins and LEDs, start-up"))
        parts.append("<h2>Signal table</h2>")
        parts.append(table(sig_rows, ["signal", "changes C", "changes Rust", "first C", "first Rust", "largest Δt"]))
    if fc or fr:
        parts.append(f"<h2>CAN frames (0–{ms} ms)</h2>")
        parts.append(can_plot(c, r, 0.0, float(ms)))
        rows = [[f"{x['t_ms']:.3f}", f"{y['t_ms']:.3f}" if y else "-", esc(x["dir"]), esc(x["id"]), esc(x["data"]),
                 "same" if y and (x["id"], x["data"]) == (y["id"], y["data"]) else "<b>DIFF</b>"]
                for x, y in zip(fc[:12], (fr + [None] * 12)[:12])]
        parts.append(table(rows, ["t C (ms)", "t Rust (ms)", "dir", "id", "data", ""]))
    for k, label in (("serial0", "LINFlexD_0"), ("serial1", "LINFlexD_1")):
        a, b = u[k]
        if a or b:
            parts.append(f"<h2>UART {label}</h2><div class='cols'><div><b>C</b><pre>{esc(a[:4000])}</pre></div>"
                         f"<div><b>Rust</b><pre>{esc(b[:4000])}</pre></div></div>")
    if test_rows:
        parts.append("<h2>qemu_test.py verdicts</h2>")
        parts.append(table(test_rows, ["check", "C", "Rust", ""]))
    if meta["stimulus"]:
        parts.append("<h2>Stimulus</h2>")
        parts.append(table([[s.get("t_ms"), esc({k: v for k, v in s.items() if k != "t_ms"})] for s in meta["stimulus"]],
                           ["t (ms)", "step"]))
    parts.append(f"""<h2>Reproduce</h2>
<pre>cd vendor_examples/{esc(meta['example'])} &amp;&amp; make
cd ../../.. &amp;&amp; python3 vendor_examples/tools/sil_compare.py vendor_examples/{esc(meta['example'])} --ms {ms} --record DIR
python3 vendor_examples/tools/compare_page.py DIR docs/vendor/examples/{esc(meta['example'])}/index.html</pre>
<p>Recorded {esc(meta['date'])}.</p>
</body></html>
""")
    os.makedirs(os.path.dirname(out_html), exist_ok=True)
    with open(out_html, "w") as f:
        f.write("\n".join(parts))


if __name__ == "__main__":
    main()
