#[allow(dead_code)]
#[path = "src/icon.rs"]
mod icon;

use std::path::PathBuf;
use std::{env, fs, io};

const SIZES: [u32; 6] = [16, 20, 24, 32, 48, 64];
const ICON_HEADER: usize = 6;
const ICON_ENTRY: usize = 16;
const BITMAP_HEADER: u32 = 40;

fn main() -> io::Result<()> {
    println!("cargo:rerun-if-changed=src/icon.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return Ok(());
    }
    let folder = env::var_os("OUT_DIR").ok_or(io::ErrorKind::NotFound)?;
    let path = PathBuf::from(folder).join("undertone.ico");
    fs::write(&path, ico())?;
    let mut resource = winresource::WindowsResource::new();
    resource.set_icon(&path.to_string_lossy());
    resource.set("FileDescription", "undertone");
    resource.set("ProductName", "undertone");
    resource.compile()
}

fn ico() -> Vec<u8> {
    let images = SIZES.map(|size| (size, bitmap(size)));
    let mut file = Vec::new();
    for word in [0_u16, 1, SIZES.len() as u16] {
        file.extend(word.to_le_bytes());
    }
    let mut offset = ICON_HEADER + ICON_ENTRY * images.len();
    for (size, image) in &images {
        file.extend([*size as u8, *size as u8, 0, 0, 1, 0, 32, 0]);
        file.extend((image.len() as u32).to_le_bytes());
        file.extend((offset as u32).to_le_bytes());
        offset += image.len();
    }
    file.extend(images.into_iter().flat_map(|(_, image)| image));
    file
}

fn bitmap(size: u32) -> Vec<u8> {
    let mask = size.div_ceil(32) * 4 * size;
    let mut image = Vec::new();
    for value in
        [BITMAP_HEADER, size, size * 2, 1 | 32 << 16, 0, size * size * 4 + mask, 0, 0, 0, 0]
    {
        image.extend(value.to_le_bytes());
    }
    let pixels = icon::draw(size, icon::Look::WhiteOnBlack);
    for row in pixels.chunks(size as usize * 4).rev() {
        for pixel in row.chunks(4) {
            image.extend([pixel[2], pixel[1], pixel[0], pixel[3]]);
        }
    }
    image.resize(image.len() + mask as usize, 0);
    image
}
