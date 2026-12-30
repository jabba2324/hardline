//! Gives the program its icon on Windows. There is nothing to do elsewhere.

fn main() {
    println!("cargo::rerun-if-changed=packaging/windows/icon.ico");
    #[cfg(windows)]
    winresource::WindowsResource::new().set_icon("packaging/windows/icon.ico").set("ProductName", "Hardline").set("FileDescription", "Hardline").compile().unwrap();
}
