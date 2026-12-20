const ICONDIR_LEN: usize = 6;
const ENTRY_LEN: usize = 16;
const ICO_TYPE: u16 = 1;
const BIT_COUNT: u16 = 32;
const PLANES: u16 = 1;

/// One PNG-encoded frame of an ICO file.
pub struct IcoFrame {
    pub size: u32,
    pub png: Vec<u8>,
}

/// Dimension byte of a directory entry: 256 is stored as 0.
fn dim_byte(size: u32) -> u8 {
    if size >= 256 { 0 } else { size as u8 }
}

/// Assembles an ICO container around PNG frames.
pub fn build_ico(frames: &[IcoFrame]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&ICO_TYPE.to_le_bytes());
    out.extend_from_slice(&(frames.len() as u16).to_le_bytes());
    let mut offset = (ICONDIR_LEN + ENTRY_LEN * frames.len()) as u32;
    for f in frames {
        out.extend_from_slice(&[dim_byte(f.size), dim_byte(f.size), 0, 0]);
        out.extend_from_slice(&PLANES.to_le_bytes());
        out.extend_from_slice(&BIT_COUNT.to_le_bytes());
        out.extend_from_slice(&(f.png.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += f.png.len() as u32;
    }
    for f in frames {
        out.extend_from_slice(&f.png);
    }
    out
}
