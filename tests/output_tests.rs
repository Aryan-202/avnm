use avnm::cli::output::{format_bytes, format_ips};

#[test]
fn test_format_bytes() {
    assert_eq!(format_bytes(500), "500 B");
    assert_eq!(format_bytes(1024), "1.00 KiB");
    assert_eq!(format_bytes(1024 * 1024), "1.00 MiB");
    assert_eq!(format_bytes(1024 * 1024 * 1024), "1.00 GiB");
}

#[test]
fn test_format_ips() {
    assert_eq!(format_ips(&[]), "N/A");
    assert_eq!(format_ips(&["192.168.1.1".to_string()]), "192.168.1.1");
    assert_eq!(
        format_ips(&["192.168.1.1".to_string(), "10.0.0.1".to_string()]),
        "192.168.1.1, 10.0.0.1"
    );
}
