use crate::engine::Img;

pub const NAMES: [&str; 43] = ["Brightness","Contrast","Saturation","Exposure","Gamma","Invert","Grayscale","Sepia","Warm","Cool",
"Threshold","Posterize","Solarize","Fade","Duotone","Hue Shift","Channel Swap","Night Vision","Flicker","Vignette","Film Grain","Scanlines","Halftone",
"Pixelate","Wave","Ripple","Swirl","Bulge","Mirror","Kaleidoscope","Camera Shake","Glitch","Zoom","Spin","Tiles",
"Blur","Directional Blur","Zoom Blur","Chromatic Aberration","Glow","Sharpen","Find Edges","Emboss"];

fn noise(x: f32) -> f32 { (x.sin() * 43758.547).fract().abs() }

fn warp(id: usize, a: f32, t: f32, u: f32, v: f32) -> (f32, f32) {
    let (x, y) = (u - 0.5, v - 0.5);
    let (r, th) = (x.hypot(y), y.atan2(x));
    let polar = |r: f32, th: f32| (0.5 + r * th.cos(), 0.5 + r * th.sin());
    match id {
        23 => { let n = 200. - a * 185.; (((u*n).floor()+0.5)/n, ((v*n).floor()+0.5)/n) }
        24 => (u + (v * 25. + t * 5.).sin() * a * 0.08, v),
        25 => polar(r + (r * 50. - t * 8.).sin() * a * 0.03, th),
        26 => polar(r, th + a * 8. * (0.5 - r).max(0.)),
        27 => polar(r * (1. - a * 0.7 * (1. - r * 2.).max(0.)), th),
        28 => (if u > 0.5 { 1. - u } else { u }, v),
        29 => { let s = 6.2832 / (3. + (a * 9.).floor()); polar(r, (th.rem_euclid(s) - s / 2.).abs()) }
        30 => (u + (t * 47.).sin() * a * 0.04, v + (t * 61.).cos() * a * 0.04),
        31 => { let band = (v * 20.).floor() + (t * 12.).floor() * 31.; (if noise(band) > 0.7 { u + (noise(band + 1.) - 0.5) * a * 0.3 } else { u }, v) }
        32 => (0.5 + x / (1. + a * 2.), 0.5 + y / (1. + a * 2.)),
        33 => polar(r, th + t * a * 6.),
        34 => { let n = 1. + (a * 5.).floor(); ((u * n).fract(), (v * n).fract()) }
        _ => (u, v),
    }
}

pub fn apply(id: usize, a: f32, t: f32, img: &mut Img) {
    let src = img.px.clone();
    let (w, h) = (img.w, img.h);
    let get = |u: f32, v: f32| -> [f32; 3] {
        let x = ((u * w as f32) as isize).clamp(0, w as isize - 1) as usize;
        let y = ((v * h as f32) as isize).clamp(0, h as isize - 1) as usize;
        let i = (y * w + x) * 4;
        [0, 1, 2].map(|c| src[i + c] as f32 / 255.)
    };
    for y in 0..h {
        for x in 0..w {
            let (u, v) = ((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
            let (su, sv) = warp(id, a, t, u, v);
            let mut c = get(su, sv);
            let l = c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
            let (dx, dy) = (1. / w as f32, 1. / h as f32);
            let avg = |f: &dyn Fn(f32) -> (f32, f32)| {
                let mut s = [0.; 3];
                for i in 0..9 { let p = f(i as f32 / 8. - 0.5); let q = get(p.0, p.1); for k in 0..3 { s[k] += q[k] / 9. } }
                s
            };
            let disc = || avg(&|i| { let g = (i + 0.5) * 20.; let r = (i + 0.5).sqrt() * a * 0.03; (u + g.cos() * r, v + g.sin() * r) });
            match id {
                0 => c = c.map(|p| p + a - 0.5),
                1 => c = c.map(|p| (p - 0.5) * a * 2. + 0.5),
                2 => c = c.map(|p| l + (p - l) * a * 2.),
                3 => c = c.map(|p| p * 2f32.powf(a * 4. - 2.)),
                4 => c = c.map(|p| p.powf(0.2 + a * 1.8)),
                5 => c = c.map(|p| p + (1. - 2. * p) * a),
                6 => c = c.map(|p| p + (l - p) * a),
                7 => { let s = [l * 1.2, l, l * 0.8]; for k in 0..3 { c[k] += (s[k] - c[k]) * a } }
                8 => { c[0] += a * 0.25; c[2] -= a * 0.25 }
                9 => { c[0] -= a * 0.25; c[2] += a * 0.25 }
                10 => c = [if l > a { 1. } else { 0. }; 3],
                11 => { let n = 2. + (1. - a) * 10.; c = c.map(|p| (p * n).round() / n) }
                12 => c = c.map(|p| if p > a { 1. - p } else { p }),
                13 => c = c.map(|p| p * (1. - a) + a * 0.6),
                14 => c = [0.1 + l * 0.9, 0.05 + l * a, 0.4 - l * 0.2],
                15 => { let (s, k) = (a * 6.2832).sin_cos(); let q = (c[0]+c[1]+c[2]) / 3. * (1. - k);
                    c = [0, 1, 2].map(|i| c[i] * k + (c[(i+2)%3] - c[(i+1)%3]) * s * 0.577 + q) }
                16 => c = [c[1], c[2], c[0]],
                17 => c = [l * 0.1, l * (1. + a), l * 0.1],
                18 => c = c.map(|p| p * (1. - a * noise((t * 24.).floor()))),
                19 => { let d = (u - 0.5).hypot(v - 0.5); c = c.map(|p| p * (1. - d * d * a * 3.)) }
                20 => { let n = (noise(u * 917. + v * 533. + t) - 0.5) * a * 0.5; c = c.map(|p| p + n) }
                21 => if y % 4 < 2 { c = c.map(|p| p * (1. - a)) },
                22 => { let s = 4. + a * 8.; let d = (x as f32 % s - s/2.).hypot(y as f32 % s - s/2.); c = [if d < (1. - l) * s * 0.7 { 0. } else { 1. }; 3] }
                35 => c = disc(),
                36 => c = avg(&|i| (u + i * a * 0.1, v)),
                37 => c = avg(&|i| (u + (u - 0.5) * i * a * 0.3, v + (v - 0.5) * i * a * 0.3)),
                38 => { c[0] = get(u + a * 0.02, v)[0]; c[2] = get(u - a * 0.02, v)[2] }
                39 => { let b = disc(); for k in 0..3 { c[k] = 1. - (1. - c[k]) * (1. - b[k] * a) } }
                40..=42 => {
                    let (p, q) = (get(u - dx, v - dy), get(u + dx, v + dy));
                    for k in 0..3 {
                        c[k] = match id {
                            40 => c[k] + (2. * c[k] - p[k] - q[k]) * a * 2.,
                            41 => (q[k] - p[k]).abs() * a * 6.,
                            _ => 0.5 + (q[k] - p[k]) * a * 3.,
                        }
                    }
                }
                _ => {}
            }
            let i = (y * w + x) * 4;
            for k in 0..3 { img.px[i + k] = (c[k].clamp(0., 1.) * 255.) as u8 }
            let ax = ((su * w as f32) as isize).clamp(0, w as isize - 1) as usize;
            let ay = ((sv * h as f32) as isize).clamp(0, h as isize - 1) as usize;
            img.px[i + 3] = src[(ay * w + ax) * 4 + 3];
        }
    }
}
