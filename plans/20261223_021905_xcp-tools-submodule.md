# xcp-tools-rs as a submodule

## Goal

`devkit-mpc5744p` depends on the Rust XCP server by absolute path
(`/projects/xcp-tools-rs/...`). Add `xcp-tools-rs` as a git submodule and
point the dependency at it, so the example builds from a fresh clone.

## Design

- Submodule `third-party/xcp-tools-rs`, URL
  `https://github.com/dapperfu/xcp-tools-rs.git` (https, as the other
  submodules), pinned at 46951f3, the commit the example was tested with.
- `devkit-mpc5744p/Cargo.toml`: `path = "../third-party/xcp-tools-rs/server-reference/rust/xcp-server"`.
- Rebuild `xcp_blink` and rerun `tools/xcp_blink_sil.py`.

## Questions (answered with defaults)

1. Location? Default: `third-party/xcp-tools-rs`.
2. URL scheme? Default: https, readable without keys.
3. Pinned commit? Default: the tested one, 46951f3 (origin/main).
4. Track a branch? Default: no, a fixed pin.
5. Shallow? Default: no.
6. Whole repo or only the server crate? Default: whole repo (git has no partial submodule); only the crate is built.
7. README note on `git submodule update --init`? Default: yes.
8. Do the qualified build or CI need it? Default: no; only the DEVKIT demo uses it.
9. Keep the local /projects/xcp-tools-rs checkout? Default: untouched.
10. Its uncommitted client change? Default: not included; the pin is the committed tree.

## TODO

- [x] Save this plan to `plans/`
- [x] Add the submodule
- [x] Point the dependency at it; xcp_blink builds and its SIL test passes
- [x] README note
