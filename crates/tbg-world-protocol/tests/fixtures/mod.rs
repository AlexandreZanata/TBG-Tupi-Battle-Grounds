//! Load a named exact byte fixture independently of the protocol encoder.

pub fn inherited(name: &str) -> Vec<u8> {
    let mut bytes = section(include_str!("v1_19.hex"), name);
    assert_eq!(&bytes[..6], b"TBGO\x01\x13");
    bytes[5] = tbg_world_protocol::VERSION_MINOR;
    bytes
}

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
