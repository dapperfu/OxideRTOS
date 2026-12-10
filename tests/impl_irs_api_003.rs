//! Host checks written from the text of IRS-API-003.
//!
//! The host C compiler stands in for the target toolchain: each of the nine
//! IF-API headers is included from a C file and compiled.
//!
//! @relation(IRS-API-003)

use std::path::PathBuf;
use std::process::Command;

const HEADERS: [&str; 9] = [
    "FreeRTOS.h",
    "task.h",
    "queue.h",
    "semphr.h",
    "timers.h",
    "event_groups.h",
    "stream_buffer.h",
    "message_buffer.h",
    "FreeRTOSConfig.h",
];

#[test]
fn the_nine_headers_are_present_and_compile_from_c() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let include = root.join("include");
    let mut source = String::new();
    for header in HEADERS {
        assert!(include.join(header).is_file(), "{header} is missing");
        source.push_str(&format!("#include \"{header}\"\n"));
    }
    source.push_str("int irs_api_003(void) { return 0; }\n");
    let dir = root.join("target").join("impl_irs_api_003");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("headers.c");
    std::fs::write(&file, source).unwrap();
    let out = Command::new("cc")
        .args(["-std=c99", "-Wall", "-Wextra", "-Werror", "-c"])
        .arg("-I")
        .arg(&include)
        .arg(&file)
        .arg("-o")
        .arg(dir.join("headers.o"))
        .output()
        .expect("a host C compiler named cc is required");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}
