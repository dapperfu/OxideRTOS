//! Host checks written from the text of SRS-ADP-002.
//!
//! @relation(SRS-ADP-002)

/// Value of one `#define` in the delivered qualified `FreeRTOSConfig.h`.
fn header_value(name: &str) -> String {
    let text = include_str!("../include/FreeRTOSConfig.h");
    let prefix = format!("#define {name} ");
    let line = text
        .lines()
        .find(|line| line.starts_with(&prefix))
        .expect("macro is defined");
    line[prefix.len()..].trim().to_owned()
}

#[test]
fn qualified_header_sets_one_core() {
    assert_eq!(header_value("configNUMBER_OF_CORES"), "1");
}

#[test]
fn kernel_constant_matches_the_header() {
    assert_eq!(oxide_rtos::configNUMBER_OF_CORES, 1);
}
