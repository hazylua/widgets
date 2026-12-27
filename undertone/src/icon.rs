use std::f32::consts::PI;

const TILE: [f32; 3] = [28.0, 26.0, 23.0];
const CREAM: [f32; 3] = [240.0, 234.0, 227.0];
const CORNER: f32 = 0.18;
const BAR_WIDTH: f32 = 0.12;
const BAR_BOTTOM: f32 = 0.78;
const BAR_TOPS: [f32; 4] = [0.24, 0.34, 0.5, 0.64];
const FIRST_BAR: f32 = 0.17;
const BAR_STEP: f32 = 0.18;
const DRAWN_FROM: u32 = 32;
const SAMPLES: u32 = 8;

struct Line {
    bow: f32,
    radii: [f32; 2],
}

const LINES: [Line; BAR_TOPS.len()] = [
    Line { bow: 0.016, radii: [0.052, 0.062] },
    Line { bow: -0.014, radii: [0.062, 0.054] },
    Line { bow: 0.010, radii: [0.053, 0.061] },
    Line { bow: -0.006, radii: [0.060, 0.053] },
];

pub fn draw(size: u32) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            pixels.extend(pixel(size, x, y));
        }
    }
    pixels
}

fn pixel(size: u32, x: u32, y: u32) -> [u8; 4] {
    let (mut tile, mut bars) = (0, 0);
    for step in 0..SAMPLES * SAMPLES {
        let at = |pixel: u32, sample: u32| {
            (pixel as f32 + (sample as f32 + 0.5) / SAMPLES as f32) / size as f32
        };
        let point = (at(x, step % SAMPLES), at(y, step / SAMPLES));
        tile += u32::from(is_on_tile(point));
        bars += u32::from(is_on_bar(point, size));
    }
    if tile == 0 {
        return [0; 4];
    }
    let share = bars as f32 / tile as f32;
    let channel = |index: usize| (TILE[index] + (CREAM[index] - TILE[index]) * share).round() as u8;
    let opacity = 255 * tile / (SAMPLES * SAMPLES);
    [channel(0), channel(1), channel(2), opacity as u8]
}

fn is_on_tile((x, y): (f32, f32)) -> bool {
    let past = |along: f32| (CORNER - along).max(along - (1.0 - CORNER)).max(0.0);
    past(x).hypot(past(y)) <= CORNER
}

fn is_on_bar(point: (f32, f32), size: u32) -> bool {
    BAR_TOPS.iter().zip(&LINES).enumerate().any(|(index, (&top, line))| {
        if size < DRAWN_FROM {
            is_on_square_bar(point, index as f32, top, size)
        } else {
            is_on_line(point, index as f32, top, line)
        }
    })
}

fn is_on_square_bar((x, y): (f32, f32), index: f32, top: f32, size: u32) -> bool {
    let snap = |along: f32| (along * size as f32).round() / size as f32;
    let left = snap(FIRST_BAR) + snap(BAR_STEP) * index;
    let right = left + snap(BAR_WIDTH);
    (left..right).contains(&x) && (snap(top)..snap(BAR_BOTTOM)).contains(&y)
}

fn is_on_line((x, y): (f32, f32), index: f32, top: f32, line: &Line) -> bool {
    let [above, below] = line.radii;
    let (from, to) = (top, BAR_BOTTOM - below);
    let along = ((y - from) / (to - from)).clamp(0.0, 1.0);
    let middle = FIRST_BAR + BAR_STEP * index + BAR_WIDTH / 2.0;
    let center = middle + line.bow * (along * PI).sin();
    (x - center).hypot(y - from - (to - from) * along) <= above + (below - above) * along
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_size_has_clear_corners_and_visible_bars() {
        for size in [16, 20, 24, 32, 64] {
            let pixels = draw(size);
            assert_eq!(pixels.len(), (size * size * 4) as usize);
            assert!(pixels[3] < 128, "the corner at {size}");
            let is_cream = |pixel: &[u8]| pixel[..3] == [240, 234, 227];
            assert!(pixels.chunks(4).any(is_cream), "the bars at {size}");
        }
    }
}
