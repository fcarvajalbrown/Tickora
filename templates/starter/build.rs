use std::env;

const ICON: &str = "icon.ico";

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed={ICON}");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let made = winresource::WindowsResource::new().set_icon(ICON).compile();
    if let Err(error) = made {
        println!("cargo::warning=the program has no icon: {error}");
    }
}
