use avnm::network::{InterfaceKind, list_interfaces};

#[test]
fn test_list_interfaces_including_loopback() {
    let interfaces = list_interfaces().expect("failed to list /sys/class/net interfaces");

    let lo = interfaces
    .iter()
    .find(|i| i.kind == InterfaceKind::Loopback)
    .expect("expected a loopback interface");

    assert!(!interfaces.is_empty(), "expected at least one interface");
    assert_eq!(lo.name, "lo");
}

#[test]
fn test_interface_names_are_non_empty() {
    let interfaces = list_interfaces().expect("failed to list /sys/class/net interfaces");

    for interface in interfaces {
        if interface.name.is_empty() {
            assert!(!interface.name.is_empty(), "interface name should not be empty")
        }
    }
}