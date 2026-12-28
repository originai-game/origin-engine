import { file } from "@origingame/engine/author";

// A fern of the shade and the stream's banks, browning at its tips.
export default file.model({ kind: "geometry", desc: { options: { impostor: false }, items: [
  { name: "fern", input: { kind: "plant", desc: { kind: "fern", seed: 2, leaves: { color: [0.035, 0.07, 0.012], color2: [0.06, 0.09, 0.016] } } } },
] } });
