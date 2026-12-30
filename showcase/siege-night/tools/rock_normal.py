# rock-nor.png from rock-diff.jpg: the stone's height by its cracks and faces,
# band by band, then that height's normals (red to the right, green up).
#   python3 tools/rock_normal.py assets/textures/rock-diff.jpg assets/textures/rock-nor.png
import sys
import numpy as np
from PIL import Image

src, out = sys.argv[1:3]
rgb = np.asarray(Image.open(src).convert("RGB"), np.float64) / 255
lum = np.where(rgb <= 0.04045, rgb / 12.92, ((rgb + 0.055) / 1.055) ** 2.4) @ [0.2126, 0.7152, 0.0722]
F = np.fft.fft2(np.log(lum + 0.02))
n = len(lum)
f = np.fft.fftfreq(n)
r2 = f[:, None] ** 2 + f[None, :] ** 2

# The picture carries a faint even weave: single frequencies far above those
# round them. Stone has none, so they are brought down to their neighbours.
power = np.abs(F)
ring = np.minimum((np.sqrt(r2) * n).astype(int), n)
usual = np.sqrt(np.bincount(ring.ravel(), (power ** 2).ravel()) / np.maximum(np.bincount(ring.ravel()), 1))
# A ring's own mean holds its spikes, so take the least of the rings about it.
usual = np.min([np.roll(usual, k) for k in range(-6, 7)], 0)[ring]
fine = r2 > 0.05 ** 2
F = np.where(fine, F * np.minimum(1, 2.5 * usual / np.maximum(power, 1e-12)), F)


def low(sigma):
    return np.fft.ifft2(F * np.exp(-2 * np.pi ** 2 * sigma ** 2 * r2)).real


height = np.zeros_like(lum)
sigmas = [0.7, 1.5, 3, 6, 12, 24, 48]
for a, b, share in zip(sigmas, sigmas[1:], [0.05, 0.10, 0.22, 0.42, 0.55, 0.6]):
    band = low(a) - low(b)
    # As deep as its share of its width, and a crack deeper than a crystal is high.
    height += share * a * np.where(band < 0, 1.25, 0.8) * np.tanh(band / (2 * band.std()))
right = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) / 2
down = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) / 2
normal = np.dstack([-right, down, np.ones_like(height)])
normal /= np.linalg.norm(normal, axis=2, keepdims=True)
Image.fromarray(np.uint8(np.round((normal * 0.5 + 0.5) * 255))).save(out, optimize=True)
