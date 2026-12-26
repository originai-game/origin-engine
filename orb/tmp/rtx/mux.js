// stdin: og render records; argv[2]: ffmpeg, argv[3]: out.mp4, argv[4]: fps
import { spawn } from "node:child_process";
const [, , ff, out, fps] = process.argv; let p, buf = Buffer.alloc(0), n = 0;
for await (const c of process.stdin) {
  buf = Buffer.concat([buf, c]);
  while (buf.length >= 4) {
    const j = buf.readUInt32LE(0); if (buf.length < 4 + j) break;
    const h = JSON.parse(buf.subarray(4, 4 + j).toString()); if (buf.length < 4 + j + h.bytes) break;
    const body = buf.subarray(4 + j, 4 + j + h.bytes);
    if (h.kind === "frame") {
      p ??= spawn(ff, ["-loglevel","error","-y","-f","rawvideo","-pix_fmt","rgba","-s",`${h.width}x${h.height}`,"-r",fps,"-i","-","-c:v","libx264","-crf","18","-preset","medium","-pix_fmt","yuv420p","-movflags","+faststart",out],{stdio:["pipe","inherit","inherit"]});
      if (!p.stdin.write(Buffer.from(body))) await new Promise(r => p.stdin.once("drain", r));
      n++;
    } else console.log(JSON.stringify({ ...h, frames: n }));
    buf = buf.subarray(4 + j + h.bytes);
  }
}
if (p) { p.stdin.end(); await new Promise(r => p.on("close", r)); }
