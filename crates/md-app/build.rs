fn main() {
    println!("cargo::rerun-if-changed=../../assets/icon.ico");
    println!("cargo::rerun-if-changed=Cargo.toml");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("../../assets/icon.ico")
        .compile()
        .expect("program icon");
}
