//! Load a named exact byte fixture independently of the protocol encoder.

pub fn section(source: &str, name: &str) -> Vec<u8> {
    let section = format!("[{name}]");
    let bytes: Vec<_> = source
        .lines()
        .skip_while(|line| *line != section.as_str())
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .flat_map(str::split_ascii_whitespace)
        .map(|octet| u8::from_str_radix(octet, 16).expect("fixture octet must be hexadecimal"))
        .collect();
    assert!(!bytes.is_empty(), "fixture missing: {name}");
    bytes
}

/// Version 1.13 keeps the inherited payloads; the header selects the new feature set.
#[allow(dead_code)]
pub fn current(name: &str) -> Vec<u8> {
    let mut bytes = section(include_str!("v1_12.hex"), name);
    assert_eq!(&bytes[..6], b"TBGO\x01\x0c");
    bytes[5] = 13;
    bytes
}
