type Color = [f32; 3];
type Contour = &'static [(f32, f32)];

const TILE: Color = [52.0, 31.0, 47.0];
const SKY: Color = [206.0, 216.0, 229.0];
const PALE: Color = [235.0, 227.0, 230.0];
const PLUM: Color = [47.0, 27.0, 43.0];
const CORNER: f32 = 0.18;
const MOON_ON_TILE: f32 = 0.66;
const MOON_ALONE: f32 = 0.96;
const SAMPLES: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Look {
    Tile,
    Pale,
    Plum,
}

pub fn draw(size: u32, look: Look) -> Vec<u8> {
    let (moon, scale) = match look {
        Look::Tile => (SKY, MOON_ON_TILE),
        Look::Pale => (PALE, MOON_ALONE),
        Look::Plum => (PLUM, MOON_ALONE),
    };
    let side = size as usize;
    let mut tiles = vec![0_u32; side * side];
    let mut moons = tiles.clone();
    let at = |sample: u32| (sample as f32 + 0.5) / (size * SAMPLES) as f32;
    for row in 0..size * SAMPLES {
        let y = at(row);
        let crossings = moon_crossings((y - 0.5) / scale);
        for column in 0..size * SAMPLES {
            let x = at(column);
            let pixel = (row / SAMPLES * size + column / SAMPLES) as usize;
            let before = crossings.iter().filter(|&&crossing| crossing < (x - 0.5) / scale);
            moons[pixel] += u32::from(before.count() % 2 == 1);
            tiles[pixel] += u32::from(look == Look::Tile && is_on_tile((x, y)));
        }
    }
    let mix = |(tile, moon_part): (u32, u32)| {
        let covered = tile.max(moon_part);
        if covered == 0 {
            return [0; 4];
        }
        let share = moon_part as f32 / covered as f32;
        let channel = |index: usize| (TILE[index] + (moon[index] - TILE[index]) * share) as u8;
        let opacity = 255 * covered / (SAMPLES * SAMPLES);
        [channel(0), channel(1), channel(2), opacity as u8]
    };
    tiles.into_iter().zip(moons).flat_map(mix).collect()
}

fn is_on_tile((x, y): (f32, f32)) -> bool {
    let past = |along: f32| (CORNER - along).max(along - (1.0 - CORNER)).max(0.0);
    past(x).hypot(past(y)) <= CORNER
}

fn moon_crossings(y: f32) -> Vec<f32> {
    let mut crossings = Vec::new();
    for contour in MOON {
        let ends = contour.iter().cycle().skip(1);
        for (&(from_x, from_y), &(to_x, to_y)) in contour.iter().zip(ends) {
            if (from_y <= y) != (to_y <= y) {
                crossings.push(from_x + (y - from_y) / (to_y - from_y) * (to_x - from_x));
            }
        }
    }
    crossings
}

#[rustfmt::skip]
const MOON: &[Contour] = &[
    &[(0.366, 0.368), (0.418, 0.330), (0.429, 0.316), (0.451, 0.280), (0.458, 0.265), (0.461, 0.251), (0.459, 0.240), (0.458, 0.237), (0.448, 0.230), (0.433, 0.226), (0.363, 0.219), (0.275, 0.226), (0.229, 0.223), (0.173, 0.212), (0.119, 0.192), (0.080, 0.172), (0.047, 0.151), (0.020, 0.131), (-0.009, 0.104), (-0.035, 0.074), (-0.059, 0.043), (-0.078, 0.009), (-0.092, -0.021), (-0.109, -0.072), (-0.117, -0.118), (-0.118, -0.147), (-0.117, -0.175), (-0.108, -0.231), (-0.092, -0.276), (-0.077, -0.305), (-0.067, -0.321), (-0.051, -0.344), (-0.032, -0.366), (-0.022, -0.376), (-0.009, -0.384), (-0.004, -0.389), (0.025, -0.436), (0.033, -0.452), (0.038, -0.467), (0.037, -0.482), (0.027, -0.490), (0.012, -0.495), (-0.004, -0.498), (-0.051, -0.500), (-0.061, -0.500), (-0.075, -0.497), (-0.142, -0.474), (-0.191, -0.451), (-0.237, -0.423), (-0.280, -0.390), (-0.315, -0.358), (-0.347, -0.322), (-0.379, -0.279), (-0.403, -0.237), (-0.423, -0.194), (-0.439, -0.149), (-0.452, -0.097), (-0.459, -0.044), (-0.461, 0.002), (-0.458, 0.055), (-0.450, 0.107), (-0.438, 0.151), (-0.420, 0.200), (-0.396, 0.247), (-0.365, 0.295), (-0.341, 0.326), (-0.309, 0.359), (-0.275, 0.389), (-0.233, 0.419), (-0.187, 0.445), (-0.139, 0.467), (-0.089, 0.483), (-0.036, 0.494), (0.017, 0.500), (0.071, 0.500), (0.125, 0.494), (0.178, 0.483), (0.224, 0.469), (0.256, 0.455), (0.279, 0.441), (0.316, 0.411), (0.349, 0.380)],
    &[(-0.177, -0.335), (-0.202, -0.278), (-0.216, -0.231), (-0.226, -0.176), (-0.229, -0.119), (-0.225, -0.062), (-0.214, -0.005), (-0.197, 0.050), (-0.172, 0.103), (-0.141, 0.154), (-0.108, 0.195), (-0.085, 0.219), (-0.061, 0.242), (-0.019, 0.275), (0.032, 0.306), (0.062, 0.320), (0.087, 0.330), (0.138, 0.346), (0.203, 0.358), (0.158, 0.376), (0.127, 0.386), (0.090, 0.394), (0.052, 0.400), (0.014, 0.401), (-0.030, 0.399), (-0.057, 0.396), (-0.100, 0.386), (-0.131, 0.376), (-0.171, 0.359), (-0.199, 0.343), (-0.230, 0.321), (-0.258, 0.297), (-0.280, 0.274), (-0.304, 0.244), (-0.324, 0.212), (-0.342, 0.174), (-0.353, 0.143), (-0.363, 0.107), (-0.368, 0.075), (-0.371, 0.037), (-0.370, -0.001), (-0.365, -0.039), (-0.356, -0.081), (-0.342, -0.123), (-0.327, -0.158), (-0.309, -0.192), (-0.288, -0.224), (-0.272, -0.247), (-0.243, -0.279), (-0.215, -0.305)],
];

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: [u32; 5] = [16, 20, 24, 32, 64];

    fn has(pixels: &[u8], color: [u8; 3]) -> bool {
        pixels.chunks(4).any(|pixel| pixel[..3] == color && pixel[3] > 200)
    }

    #[test]
    fn every_size_shows_the_moon_on_a_tile_with_clear_corners() {
        for size in SIZES {
            let pixels = draw(size, Look::Tile);
            assert_eq!(pixels.len(), (size * size * 4) as usize);
            assert!(pixels[3] < 128, "the corner at {size}");
            assert!(has(&pixels, [206, 216, 229]), "the moon at {size}");
        }
    }

    #[test]
    fn a_moon_alone_has_nothing_behind_it() {
        for size in SIZES {
            for (look, color) in [(Look::Pale, [235, 227, 230]), (Look::Plum, [47, 27, 43])] {
                let pixels = draw(size, look);
                assert!(has(&pixels, color), "{look:?} at {size}");
                let clear = pixels.chunks(4).filter(|pixel| pixel[3] == 0).count();
                assert!(clear > (size * size / 3) as usize, "{look:?} at {size}");
            }
        }
    }
}
