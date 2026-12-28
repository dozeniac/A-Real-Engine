//! A Fourier transform: it tells which tones a piece of sound is made of, and
//! puts sound together from tones. Long echoes are much cheaper that way.

use std::f32::consts::TAU;

pub(super) struct Fft {
    turns: Vec<(f32, f32)>,
    places: Vec<u32>,
}

impl Fft {
    /// `size` has to be a power of two.
    pub fn new(size: usize) -> Self {
        assert!(size.is_power_of_two() && size > 1);
        let bits = size.trailing_zeros();
        Self {
            turns: (0..size / 2)
                .map(|k| (-TAU * k as f32 / size as f32).sin_cos())
                .map(|(sin, cos)| (cos, sin))
                .collect(),
            places: (0..size as u32)
                .map(|k| k.reverse_bits() >> (32 - bits))
                .collect(),
        }
    }

    pub fn size(&self) -> usize {
        self.places.len()
    }

    /// Swap `re` and `im` for the way back, whose result is `size` times too
    /// large.
    pub fn run(&self, re: &mut [f32], im: &mut [f32]) {
        let size = self.size();
        let (re, im) = (&mut re[..size], &mut im[..size]);
        for (k, &place) in self.places.iter().enumerate() {
            let place = place as usize;
            if k < place {
                re.swap(k, place);
                im.swap(k, place);
            }
        }
        let mut half = 1;
        while half < size {
            let stride = size / (2 * half);
            let pairs = re.chunks_exact_mut(2 * half);
            for (re, im) in pairs.zip(im.chunks_exact_mut(2 * half)) {
                let (re, re_far) = re.split_at_mut(half);
                let (im, im_far) = im.split_at_mut(half);
                for k in 0..half {
                    let (cos, sin) = self.turns[k * stride];
                    let far_re = re_far[k] * cos - im_far[k] * sin;
                    let far_im = re_far[k] * sin + im_far[k] * cos;
                    re_far[k] = re[k] - far_re;
                    im_far[k] = im[k] - far_im;
                    re[k] += far_re;
                    im[k] += far_im;
                }
            }
            half *= 2;
        }
    }
}
