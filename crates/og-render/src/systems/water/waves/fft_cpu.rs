//! A wave field's cascades on the CPU, for a device without compute (the
//! GL tier): the same spectrum evolved and transformed as water_fft.wgsl
//! does, its mips averaged, and every layer uploaded each frame in the
//! layout the shaders read. Its cascades are 64 texels across
//! ([`CPU_TEXELS`]): each keeps its band (every cascade, so the pixels see
//! the same spread of slopes) at a sixteenth of the transforms of 256.

use super::spectrum::FieldSpectrum;

/// Texels across a cascade transformed on the CPU.
pub(super) const CPU_TEXELS: u32 = 64;

type Complex = [f32; 2];

fn mul(a: Complex, b: Complex) -> Complex {
    [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
}

fn i_times(a: Complex) -> Complex {
    [-a[1], a[0]]
}

fn scale(a: Complex, s: f32) -> Complex {
    [a[0] * s, a[1] * s]
}

fn add(a: Complex, b: Complex) -> Complex {
    [a[0] + b[0], a[1] + b[1]]
}

/// The in-place inverse transform y[j] = Σ x[n] e^{+2πi jn/N} of `line`,
/// `stride` apart, `twiddles` the N / 2 roots e^{+2πi k/N}.
fn inverse(line: &mut [Complex], n: usize, stride: usize, twiddles: &[Complex]) {
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if j > i {
            line.swap(i * stride, j * stride);
        }
    }
    let mut half = 1;
    while half < n {
        let step = n / (2 * half);
        for start in (0..n).step_by(2 * half) {
            for k in 0..half {
                let (a, b) = ((start + k) * stride, (start + k + half) * stride);
                let t = mul(line[b], twiddles[k * step]);
                let x = line[a];
                line[a] = add(x, t);
                line[b] = [x[0] - t[0], x[1] - t[1]];
            }
        }
        half *= 2;
    }
}

/// Every layer of `spectrum`'s cascades at `phase` (the waves' clock over
/// the fold, 0 to 1), mip 0 first and each mip after it, layer after layer:
/// the texture's contents, as rgba16float.
pub(super) fn transform(spectrum: &FieldSpectrum, phase: f64) -> Vec<Vec<u16>> {
    let n = spectrum.texels as usize;
    let twiddles: Vec<Complex> = (0..n / 2)
        .map(|k| {
            let a = std::f64::consts::TAU * k as f64 / n as f64;
            [a.cos() as f32, a.sin() as f32]
        })
        .collect();
    let lambda = spectrum.lambda as f32;
    // Per cascade, three layers of n² rgba.
    let mut layers: Vec<Vec<[f32; 4]>> = Vec::with_capacity(3 * spectrum.cascades.len());
    for c in &spectrum.cascades {
        let dk = (std::f64::consts::TAU / c.tile) as f32;
        let mut signals = vec![[[0f32; 2]; 4]; n * n];
        for (t, (a, out)) in c.amplitudes.iter().zip(signals.iter_mut()).enumerate() {
            if a[2] == 0.0 {
                continue;
            }
            let signed = |i: usize| {
                if i < n / 2 {
                    i as f32
                } else {
                    i as f32 - n as f32
                }
            };
            let (kx, kz) = (signed(t % n) * dk, signed(t / n) * dk);
            let k = (kx * kx + kz * kz).sqrt();
            let turn = (f64::from(a[2]) * phase).rem_euclid(1.0) * std::f64::consts::TAU;
            let (s, co) = (turn.sin() as f32, turn.cos() as f32);
            let h = [a[0] * co + a[1] * s, a[1] * co - a[0] * s];
            let ih = i_times(h);
            let (ux, uz) = (kx / k, kz / k);
            out[0] = add(scale(ih, lambda * ux), i_times(h));
            out[1] = add(scale(ih, lambda * uz), i_times(scale(h, -lambda * kx * ux)));
            out[2] = add(scale(ih, kx), i_times(scale(ih, kz)));
            out[3] = add(
                scale(h, -lambda * kz * uz),
                i_times(scale(h, -lambda * kx * uz)),
            );
        }
        for p in 0..4 {
            let mut line: Vec<Complex> = signals.iter().map(|s| s[p]).collect();
            for row in 0..n {
                inverse(&mut line[row * n..(row + 1) * n], n, 1, &twiddles);
            }
            for column in 0..n {
                inverse(&mut line[column..], n, n, &twiddles);
            }
            for (s, v) in signals.iter_mut().zip(line) {
                s[p] = v;
            }
        }
        let a: Vec<[f32; 4]> = signals
            .iter()
            .map(|s| [s[0][0], s[0][1], s[1][0], s[1][1]])
            .collect();
        let b: Vec<[f32; 4]> = signals
            .iter()
            .map(|s| [s[2][0], s[2][1], s[3][0], s[3][1]])
            .collect();
        let m: Vec<[f32; 4]> = b
            .iter()
            .map(|v| [v[0] * v[0], v[1] * v[1], v[0] * v[1], 0.0])
            .collect();
        layers.extend([a, b, m]);
    }
    let mut mips = Vec::new();
    let mut size = n;
    loop {
        mips.push(
            layers
                .iter()
                .flatten()
                .flat_map(|v| v.map(og_core::half::f32_to_f16))
                .collect(),
        );
        if size == 1 {
            break;
        }
        let half = size / 2;
        for layer in &mut layers {
            let mut next = vec![[0f32; 4]; half * half];
            for (i, out) in next.iter_mut().enumerate() {
                let (x, z) = (2 * (i % half), 2 * (i / half));
                for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let v = layer[(z + dz) * size + x + dx];
                    for (o, v) in out.iter_mut().zip(v) {
                        *o += 0.25 * v;
                    }
                }
            }
            *layer = next;
        }
        size = half;
    }
    mips
}

/// Uploads [`transform`]'s mips into `texture`.
pub(super) fn upload(queue: &wgpu::Queue, texture: &wgpu::Texture, mips: &[Vec<u16>]) {
    let layers = texture.depth_or_array_layers();
    for (m, data) in mips.iter().enumerate() {
        let size = (texture.width() >> m).max(1);
        crate::traffic::write_texture(
            queue,
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: m as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            bytemuck::cast_slice(data),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size * 8),
                rows_per_image: Some(size),
            },
            wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: layers,
            },
        );
    }
}
