use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=ui");
    println!("cargo:rerun-if-changed=resources/cineso.ico");
    embed_ui();
    winresource::WindowsResource::new()
        .set_icon("resources/cineso.ico")
        .set("ProductName", "Cineso")
        .set("FileDescription", "Cineso")
        .set("OriginalFilename", "Cineso.exe")
        .compile()
        .unwrap();
}

// Keep the WebView self-contained. Classic scripts share a scope in manifest order.
fn embed_ui() {
    let mut styles = String::new();
    let mut scripts = String::new();
    for file in include_str!("ui/bundle.txt")
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let path = PathBuf::from("ui").join(file);
        let contents =
            fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let bundle = match path.extension().and_then(|ext| ext.to_str()) {
            Some("css") => &mut styles,
            Some("js") => &mut scripts,
            _ => panic!("Unknown UI asset: {file}"),
        };
        bundle.push_str(&contents);
        bundle.push('\n');
    }
    let html = include_str!("ui/index.html")
        .replace("/*STYLE*/", &styles)
        .replace("<!--MARK-->", include_str!("ui/assets/logo.svg"))
        .replace("/*APP*/", &scripts);
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("index.html"), html).unwrap();
}
