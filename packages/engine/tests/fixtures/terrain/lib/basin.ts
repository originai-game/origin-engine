export const columns = 129, rows = 65, size = { x: 128, y: 64 };
export const heights = Float32Array.from({length:columns * rows}, (_, i) => {
  const x = i % columns, z = Math.floor(i / columns);
  return 18 - 0.08 * x + Math.abs(z - 32) * 0.37 + (x < 60 ? 14 : 0);
});
export const channel = {columns, rows, size, stages: [{kind: "water", source: 480, minLength: 4, rock: 0}]} as const;
