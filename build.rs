fn main() {
    println!("cargo:rerun-if-changed=assets/app-icon.ico");
    winres::WindowsResource::new()
        .set_icon("assets/app-icon.ico")
        .compile()
        .unwrap();
}
