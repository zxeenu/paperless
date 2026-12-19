/// A value as one path segment: anything but letters, digits and `-._~` is percent-encoded, so a
/// value can't add segments or a query. Used by the `path()` the route macros put beside each
/// handler, such as `review_page::path(&workflow)`.
pub fn segment(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::segment;

    #[test]
    fn a_segment_cant_reach_beyond_itself() {
        assert_eq!(segment("0196-ab_c.d~e"), "0196-ab_c.d~e");
        assert_eq!(segment("../x?y=1"), "..%2Fx%3Fy%3D1");
        assert_eq!(segment("މ"), "%DE%89");
    }
}
