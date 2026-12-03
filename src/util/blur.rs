//! Fond flouté du mode « aperçu » : l'image est réduite, puis floutée par
//! trois passes de flou « boîte » (proche d'un flou gaussien). Réduire
//! d'abord rend le flou large peu coûteux ; l'agrandissement à l'affichage,
//! interpolé, adoucit le reste.

/// Image RGBA, ligne par ligne.
#[derive(Debug, Clone, PartialEq)]
pub struct Pixels {
    pub width: usize,
    pub height: usize,
    pub data: Vec<[u8; 4]>,
}

impl Pixels {
    /// Morceau `[x, y, width, height]`, borné à l'image.
    pub fn crop(&self, [x, y, width, height]: [usize; 4]) -> Self {
        let x = x.min(self.width);
        let y = y.min(self.height);
        let width = width.min(self.width - x);
        let height = height.min(self.height - y);
        let mut data = Vec::with_capacity(width * height);
        for row in y..y + height {
            let start = row * self.width + x;
            data.extend_from_slice(&self.data[start..start + width]);
        }
        Self {
            width,
            height,
            data,
        }
    }

    /// Moyenne de chaque carré de `factor` × `factor` pixels.
    pub fn shrink(&self, factor: usize) -> Self {
        let factor = factor.max(1);
        let width = self.width.div_ceil(factor);
        let height = self.height.div_ceil(factor);
        let mut data = Vec::with_capacity(width * height);
        for by in 0..height {
            for bx in 0..width {
                let mut sum = [0u32; 4];
                let mut count = 0;
                for y in by * factor..((by + 1) * factor).min(self.height) {
                    for x in bx * factor..((bx + 1) * factor).min(self.width) {
                        let p = self.data[y * self.width + x];
                        for c in 0..4 {
                            sum[c] += u32::from(p[c]);
                        }
                        count += 1;
                    }
                }
                data.push(sum.map(|s| (s / count.max(1)) as u8));
            }
        }
        Self {
            width,
            height,
            data,
        }
    }

    /// Flou d'un rayon de `radius` pixels.
    pub fn blur(mut self, radius: usize) -> Self {
        if self.width == 0 || self.height == 0 || radius == 0 {
            return self;
        }
        for _ in 0..3 {
            for y in 0..self.height {
                box_pass(&mut self.data, y * self.width, 1, self.width, radius);
            }
            for x in 0..self.width {
                box_pass(&mut self.data, x, self.width, self.height, radius);
            }
        }
        self
    }
}

/// Moyenne glissante sur une ligne ou une colonne (`len` pixels à partir de
/// `start`, espacés de `stride`). Les bords se prolongent.
fn box_pass(data: &mut [[u8; 4]], start: usize, stride: usize, len: usize, radius: usize) {
    let line: Vec<[u8; 4]> = (0..len).map(|i| data[start + i * stride]).collect();
    let last = len as isize - 1;
    let pixel = |i: isize| line[i.clamp(0, last) as usize];
    let radius = radius as isize;
    let window = (2 * radius + 1) as u32;
    let mut sum = [0u32; 4];
    for i in -radius..=radius {
        let p = pixel(i);
        for c in 0..4 {
            sum[c] += u32::from(p[c]);
        }
    }
    for i in 0..len {
        data[start + i * stride] = sum.map(|s| (s / window) as u8);
        let (leaving, entering) = (pixel(i as isize - radius), pixel(i as isize + radius + 1));
        for c in 0..4 {
            sum[c] = sum[c] + u32::from(entering[c]) - u32::from(leaving[c]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(width: usize, height: usize, f: impl Fn(usize, usize) -> u8) -> Pixels {
        let data = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .map(|(x, y)| {
                let v = f(x, y);
                [v, v, v, 255]
            })
            .collect();
        Pixels {
            width,
            height,
            data,
        }
    }

    #[test]
    fn crops_within_bounds() {
        let source = image(4, 3, |x, y| (y * 4 + x) as u8);
        let part = source.crop([2, 1, 10, 10]);
        assert_eq!((part.width, part.height), (2, 2));
        assert_eq!(part.data[0][0], 6);
        assert_eq!(part.data[3][0], 11);
        assert_eq!(source.crop([9, 9, 2, 2]).data.len(), 0);
    }

    #[test]
    fn shrinks_by_averaging() {
        let small = image(5, 4, |x, _| if x < 2 { 0 } else { 200 }).shrink(2);
        assert_eq!((small.width, small.height), (3, 2));
        assert_eq!(small.data[0][0], 0);
        assert_eq!(small.data[1][0], 200);
        assert_eq!(small.data[2][0], 200);
    }

    #[test]
    fn blur_softens_edges_and_keeps_flat_areas() {
        let flat = image(6, 6, |_, _| 90).blur(2);
        assert!(flat.data.iter().all(|p| *p == [90, 90, 90, 255]));
        let edge = image(20, 1, |x, _| if x < 10 { 0 } else { 255 }).blur(2);
        let row: Vec<u8> = edge.data.iter().map(|p| p[0]).collect();
        assert_eq!(row[0], 0);
        assert_eq!(row[19], 255);
        assert!(row[9] > 0 && row[10] < 255);
        assert!(row.windows(2).all(|w| w[0] <= w[1]));
    }
}
