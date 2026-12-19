use super::inflate_raw;

#[test]
fn decodes_stored_block() {
    assert_eq!(
        inflate_raw(&[1, 1, 0, 254, 255, b'x'], 1).ok(),
        Some(vec![b'x'])
    );
}

#[test]
fn rejects_output_limit() {
    assert!(inflate_raw(&[1, 1, 0, 254, 255, b'x'], 0).is_err());
}

#[test]
fn decodes_fixed_huffman_block() {
    assert_eq!(
        inflate_raw(&[0x4b, 0x4c, 0x4a, 0x06, 0x00], 3).ok(),
        Some(b"abc".to_vec())
    );
}

#[test]
fn rejects_distance_symbols_30_and_31() {
    assert!(super::checked_distance(30).is_err());
    assert!(super::checked_distance(31).is_err());
}
