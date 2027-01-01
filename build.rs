fn main() {
    println!("cargo:rerun-if-changed=ui/cineso.ico");
    winresource::WindowsResource::new()
        .set_icon("ui/cineso.ico")
        .set("ProductName", "Cineso")
        .set("FileDescription", "Cineso")
        .set("OriginalFilename", "Cineso.exe")
        .compile()
        .unwrap();
}
