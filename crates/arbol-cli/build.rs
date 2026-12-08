// Embed the icon and version info into the Windows .exe (MSVC builds).
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../assets/arbol.ico");
    let windows = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    let msvc = std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    if windows && msvc {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/arbol.ico")
            .set("ProductName", "Arbol")
            .set("FileDescription", DESCRIPTION)
            .set("CompanyName", "Arbol contributors")
            .set("LegalCopyright", "GPL-3.0-or-later");
        res.compile().expect("failed to embed Windows resources");
    }
}

const DESCRIPTION: &str = "Arbol command line";
