use std::fs;

fn main() {
    let interfaces = fs::read_dir("/sys/class/net")
        .expect("Failed to read network interface");

    for interface in interfaces {
        let interface = interface.unwrap();
        let name = interface.file_name();

        println!("{}", name.to_string_lossy());
    }
}