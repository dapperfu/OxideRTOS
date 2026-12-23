#!/usr/bin/env python3
# Purpose: Write docs/vendor/examples/index.html, the overview of every vendor example comparison.
# Rationale: One table drawn from the sil_compare.py records (meta.json, c.json, r.json), so the overview
#   cannot claim a result that no recorded QEMU run shows; each row links to its compare_page.py page.
# Assumptions: Records live in vendor_examples/records/<group>/<name>, pages in
#   docs/vendor/examples/<group>/<name>/index.html.
# Reference: plans/20261223_101327_vendor-basics-ports-and-comparison-pages.md
"""index_page.py RECORDS_DIR OUT_HTML [--pending GROUP/NAME=REASON ...]"""
import argparse
import html
import json
import os
import sys


def esc(x):
    return html.escape(str(x))


def load(path):
    with open(path) as f:
        return json.load(f)


def qt_cell(q):
    """qemu_test.py verdict lines as 'n pass / m fail'."""
    if q is None:
        return "no test"
    passed = sum(1 for l in q if l.startswith("PASS:"))
    return f"{passed} pass / {len(q) - passed} fail"


def row(records, group, name):
    d = os.path.join(records, group, name)
    meta = load(os.path.join(d, "meta.json"))
    c = load(os.path.join(d, "c.json"))
    r = load(os.path.join(d, "r.json"))
    sigs = sorted(set(c.get("edges", {})) | set(r.get("edges", {})))
    same = sum(1 for s in sigs
               if c["edges"].get(s, {}).get("count") == r["edges"].get(s, {}).get("count"))
    qt = meta.get("qemu_test") or {}
    src = meta.get("c_source", {})
    cls = "eq" if meta["verdict"] == "EQUIVALENT" else "diff"
    link = f"{group}/{name}/index.html"
    diffs = meta.get("diffs") or []
    why = f"<br><small>{esc(diffs[0])}{' (and more)' if len(diffs) > 1 else ''}</small>" if diffs else ""
    return (f"<tr><td>{esc(group)}</td><td><a href=\"{esc(link)}\">{esc(name)}</a></td>"
            f"<td class=\"{cls}\"><b>{esc(meta['verdict'])}</b>{why}</td>"
            f"<td>{same} of {len(sigs)}</td>"
            f"<td>{c.get('can', {}).get('count', 0)} | {r.get('can', {}).get('count', 0)}</td>"
            f"<td>{esc(qt_cell(qt.get('c')))} | {esc(qt_cell(qt.get('rust')))}</td>"
            f"<td>{esc(src.get('how', 'committed'))} at {esc(src.get('commit', meta['nxp_commit']))}</td>"
            f"<td>{esc(meta['date'])}</td></tr>"), meta["verdict"] == "EQUIVALENT"


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("records")
    ap.add_argument("out")
    ap.add_argument("--pending", action="append", default=[],
                    help="GROUP/NAME=REASON for an example with no record yet")
    a = ap.parse_args()
    rows, n_eq, n = [], 0, 0
    for group in sorted(os.listdir(a.records)):
        gdir = os.path.join(a.records, group)
        for name in sorted(os.listdir(gdir)):
            if not os.path.exists(os.path.join(gdir, name, "meta.json")):
                continue
            text, eq = row(a.records, group, name)
            rows.append(text)
            n += 1
            n_eq += eq
    pend = "".join(f"<tr><td>{esc(p.split('=', 1)[0])}</td><td>{esc(p.split('=', 1)[1])}</td></tr>"
                   for p in a.pending)
    pend_html = (f"<h2>Not yet compared</h2><table><tr><th>Example</th><th>Why</th></tr>{pend}</table>"
                 if pend else "")
    page = f"""<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><title>NXP vendor examples: C and Rust compared under QEMU SIL</title>
<style>
body{{font-family:system-ui,sans-serif;max-width:1100px;margin:2em auto;padding:0 1em;color:#222;line-height:1.45}}
table{{border-collapse:collapse;margin:.6em 0;font-size:.9em}} td,th{{border:1px solid #ccc;padding:3px 8px;text-align:left}}
th{{background:#f4f4f4}} .eq{{color:#17702a}} .diff{{color:#b00}} h2{{margin-top:1.6em;border-bottom:1px solid #ddd}}
</style></head><body>
<h1>NXP DEVKIT-MPC5744P examples: C and Rust compared under QEMU SIL</h1>
<p>Each NXP C example is the gold standard. Its Rust port in <code>vendor_examples/</code> runs on
oxidertos-hal (and OxideRTOS where the C example runs FreeRTOS). <code>vendor_examples/tools/sil_compare.py</code>
runs both images in the e200 QEMU fork under the same software-in-the-loop stimulus, records every pin edge,
CAN frame and UART byte, and runs the example's own <code>qemu_test.py</code> on both when it has one. A port is
EQUIVALENT when every signal changes the same number of times with the same values, each paired change
within the tolerance, and the CAN frames and UART bytes match.</p>
<p><b>{n_eq} of {n}</b> recorded examples are EQUIVALENT. Each page shows the captured signals as plots.</p>
<h2>Compared</h2>
<table><tr><th>Group</th><th>Example</th><th>Result</th><th>Signals matching</th><th>CAN frames C | Rust</th>
<th>qemu_test.py C | Rust</th><th>C image</th><th>Recorded</th></tr>
{''.join(rows)}</table>
{pend_html}
<h2>What this does and does not show</h2>
<ul>
<li>It shows that, in the QEMU model, the Rust port drives the same pins, LEDs, CAN frames and UART bytes at
the same virtual times as the C example, for the recorded stimulus and window.</li>
<li>It does not show electrical timing, analog behaviour or anything the model does not implement, and QEMU
charges a fixed time per instruction, so absolute timing is the model's, not the chip's.</li>
<li>Regenerate: <code>python3 vendor_examples/tools/sil_compare.py GROUP/NAME --record vendor_examples/records/GROUP/NAME</code>,
then <code>compare_page.py</code> for the page and <code>index_page.py</code> for this overview.</li>
</ul>
</body></html>
"""
    os.makedirs(os.path.dirname(a.out) or ".", exist_ok=True)
    with open(a.out, "w") as f:
        f.write(page)
    return 0


if __name__ == "__main__":
    sys.exit(main())
