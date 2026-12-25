import { file } from "@origingame/engine/author";

// An order's plate for a skin's `frame`: dark iron in a gilt rim, a gem at
// each end. The slice keeps the ends' 80 px and stretches the middle. Its lit
// state is the same solids with a `glow` on the first.
export default file["ui-part"]({
  size: [640, 144],
  solids: [
    { shape: { kind: "box", rect: [16, 16, 624, 128], corner: { kind: "cut", size: 26 } }, height: 8, material: { kind: "metal", color: "#3d3a38", wear: 0.6 } },
    { shape: { kind: "box", rect: [16, 16, 624, 128], corner: { kind: "cut", size: 26 } }, rim: 13, height: 7, bevel: 5, material: { kind: "metal", color: "#c8963e" }, grooves: [{ inset: 4.5, width: 2.5 }] },
    { shape: { kind: "disc", at: [34, 72], radius: 12 }, height: 9, bevel: 12, mirror: "x", material: { kind: "enamel", color: "#a3231c" } },
  ],
});
