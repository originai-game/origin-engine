// Art preparation only. Pillow exchanges straight RGBA8 pixels over stdio.
export interface Image {
  w: number;
  h: number;
  /** RGBA8, row-major. */
  px: Uint8Array;
}

export function image(w: number, h: number): Image {
  return { w, h, px: new Uint8Array(w * h * 4) };
}

function pillow(stdin: Uint8Array, ...args: number[]) {
  const cmd = ["python3", `${import.meta.dir}/png.py`, ...args.map(String)];
  const { success, stdout, stderr } = Bun.spawnSync(cmd, { stdin });
  if (!success) throw new Error(stderr.toString());
  return stdout;
}

export function decode(bytes: Uint8Array): Image {
  const raw = pillow(bytes);
  return { w: raw.readUInt32BE(0), h: raw.readUInt32BE(4), px: raw.subarray(8) };
}

export function encode(img: Image): Uint8Array {
  return pillow(img.px, img.w, img.h, 1, 0);
}

/** An animated PNG of equally sized frames, each shown `delayMs`, looping. */
export function encodeAnimated(frames: Image[], delayMs: number): Uint8Array {
  const { w, h } = frames[0]!;
  if (frames.some((f) => f.w !== w || f.h !== h)) throw new Error("animated frames differ in size");
  return pillow(Buffer.concat(frames.map((f) => f.px)), w, h, frames.length, delayMs);
}
