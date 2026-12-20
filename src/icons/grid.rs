use super::bitmap::Bgra;
use crate::config::IconConfig;

/// Square cell (pixels) inside the grid canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub x: u32,
    pub y: u32,
    pub size: u32,
}

/// Grid edge length for `count` icons (two icons use a 2x2 grid).
pub fn grid_edge(count: usize) -> u32 {
    match count {
        0 => 0,
        2 => 2,
        n => (n as f64).sqrt().ceil() as u32,
    }
}

/// Number of items a grid mode uses: grid 2 takes 4, grid 3 takes 9.
pub fn max_items(grid: u32, cfg: &IconConfig) -> usize {
    if grid >= 3 { cfg.grid3_count } else { cfg.grid2_count }
}

/// Grid 3 needs a full set of items; other modes accept any non-empty list.
pub fn grid_allowed(grid: u32, available: usize, cfg: &IconConfig) -> bool {
    available > 0 && (grid < 3 || available >= cfg.grid3_count)
}

/// Draw cells (after padding) for `count` icons on a `canvas` square.
pub fn layout(count: usize, canvas: u32, cfg: &IconConfig) -> Vec<Cell> {
    let edge = grid_edge(count);
    if edge == 0 {
        return Vec::new();
    }
    let cell = canvas / edge;
    let inner = cell.saturating_sub(cfg.grid_padding * 2).max(1);
    (0..count as u32)
        .map(|i| {
            let (col, row) = if count == 2 { (i, 1 - i) } else { (i % edge, i / edge) };
            Cell { x: col * cell + cfg.grid_padding, y: row * cell + cfg.grid_padding, size: inner }
        })
        .collect()
}

/// Composes pre-scaled icons onto a transparent canvas; `scale` resizes an icon to a square.
pub fn compose(
    icons: &[Bgra],
    canvas: u32,
    cfg: &IconConfig,
    scale: &mut dyn FnMut(&Bgra, u32, u32) -> Option<Bgra>,
) -> Bgra {
    let mut out = Bgra::transparent(canvas, canvas);
    for (icon, cell) in icons.iter().zip(layout(icons.len(), canvas, cfg)) {
        if let Some(scaled) = scale(icon, cell.size, cell.size) {
            out.blend(&scaled, cell.x, cell.y);
        }
    }
    out
}
