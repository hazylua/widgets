use std::{env, io};

fn main() -> io::Result<()> {
    println!("cargo:rerun-if-changed=icons/poe-tools.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return Ok(());
    }
    let mut resource = winresource::WindowsResource::new();
    resource.set_icon("icons/poe-tools.ico");
    resource.set("FileDescription", "poe-tools");
    resource.set("ProductName", "poe-tools");
    resource.compile()
}
