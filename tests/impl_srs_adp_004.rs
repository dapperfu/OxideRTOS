//! Host checks written from the text of SRS-ADP-004.
//!
//! @relation(SRS-ADP-004)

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
fn qualified_header_sets_the_macro_to_one() {
    assert_eq!(header_value("configSUPPORT_STATIC_ALLOCATION"), "1");
}

#[test]
fn kernel_constant_matches_the_header() {
    assert_eq!(oxide_rtos::configSUPPORT_STATIC_ALLOCATION, 1);
}
