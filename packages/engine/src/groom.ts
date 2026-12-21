// A visual simulation, owned by the caller. The solver never reads the camera.
import type * as Api from "@origingame/engine";
import { sincos, vec3 } from "./math.ts";

type V = Api.Vector3;
const { add, sub, scale, dot, cross, length, normalize, lerp, distance } = vec3;
const zero = { x: 0, y: 0, z: 0 };
const up = { x: 0, y: 1, z: 0 };
const finite = (p: V) => Number.isFinite(p.x) && Number.isFinite(p.y) && Number.isFinite(p.z);
const read = (v: Float32Array, i: number): V => ({ x: v[3 * i], y: v[3 * i + 1], z: v[3 * i + 2] });
function write(v: Float32Array, i: number, p: V) {
  v[3 * i] = p.x;
  v[3 * i + 1] = p.y;
  v[3 * i + 2] = p.z;
}
function perpendicular(n: V) {
  return normalize(cross(n, Math.abs(n.y) < 0.9 ? up : { x: 1, y: 0, z: 0 }));
}

type Root = { a: number; b: number; c: number; u: number; v: number };
function attribute(values: Float32Array, r: Root, stride = 1, channel = 0) {
  return values[r.a * stride + channel] * (1 - r.u - r.v) + values[r.b * stride + channel] * r.u + values[r.c * stride + channel] * r.v;
}
function position(p: Float32Array, r: Root) {
  return add(scale(read(p, r.a), 1 - r.u - r.v), add(scale(read(p, r.b), r.u), scale(read(p, r.c), r.v)));
}
function frame(p: Float32Array, r: Root) {
  const a = read(p, r.a),
    x = normalize(sub(read(p, r.b), a));
  const z = normalize(cross(x, sub(read(p, r.c), a)));
  return { x, y: cross(z, x), z };
}

// Area times mean density is the integral over a linearly painted triangle.
// Select a corner by paint, then sample the corresponding barycentric basis
// (Dirichlet 2,1,1 via four uniform spacings). No retries on sparse masks.
function sampler(
  p: Float32Array,
  indices: Uint32Array,
  density: Float32Array | null | undefined,
  random: () => number,
) {
  const count = p.length / 3;
  if (!count || p.length % 3 || !p.every(Number.isFinite) || indices.length % 3 || indices.some((i) => i >= count)) {
    throw new RangeError("Groom requires finite xyz positions and valid triangles");
  }
  if (density && (density.length !== count || density.some((d) => !Number.isFinite(d) || d < 0))) {
    throw new RangeError("Groom density must give a nonnegative weight per vertex");
  }
  const ends = new Float64Array(indices.length / 3);
  let total = 0;
  for (let i = 0; i < indices.length; i += 3) {
    const a = read(p, indices[i]),
      b = read(p, indices[i + 1]),
      c = read(p, indices[i + 2]);
    const weight = density ? density[indices[i]] + density[indices[i + 1]] + density[indices[i + 2]] : 3;
    total += length(cross(sub(b, a), sub(c, a))) * weight;
    ends[i / 3] = total;
  }
  if (!total) throw new RangeError("Groom has no painted surface area");
  return (): Root => {
    const sample = random() * total;
    let lo = 0,
      hi = ends.length - 1;
    while (lo < hi) {
      const mid = (lo + hi) >>> 1;
      if (sample < ends[mid]) hi = mid;
      else lo = mid + 1;
    }
    const i = lo * 3,
      a = indices[i],
      b = indices[i + 1],
      c = indices[i + 2];
    const da = density?.[a] ?? 1,
      db = density?.[b] ?? 1,
      dc = density?.[c] ?? 1;
    const pick = random() * (da + db + dc);
    const [, y, z] = [random(), random(), random()].sort((a, b) => a - b);
    // Keep the original first edge as the axis for authored guides.
    if (pick < da) return { a, b, c, u: z - y, v: 1 - z };
    if (pick < da + db) return { a, b, c, u: y, v: z - y };
    return { a, b, c, u: 1 - z, v: y };
  };
}

function outside(p: V, capsules: readonly Api.GroomCapsule[], radius: number) {
  for (const c of capsules) {
    const axis = sub(c.b, c.a);
    const t = Math.max(0, Math.min(1, dot(sub(p, c.a), axis) / (dot(axis, axis) || 1)));
    const centre = add(c.a, scale(axis, t)),
      delta = sub(p, centre),
      d = length(delta);
    if (d < c.radius + radius) {
      const n = d ? scale(delta, 1 / d) : t ? perpendicular(normalize(axis)) : up;
      p = add(centre, scale(n, c.radius + radius));
    }
  }
  return p;
}

// Keeps the moving nodes of different guides `gap` apart. `gather` lists the
// pairs within twice that once a substep, through a hashed grid; `apply`
// then relaxes the list between the length sweeps, whose corrections are
// smaller than the spare gap. Adjacent segments of the same guide belong
// together; only different locks repel one another.
class Separation {
  private readonly head: Int32Array;
  private readonly next: Int32Array;
  private readonly cell: Int32Array;
  private pairs = new Int32Array(1024);
  private count = 0;

  constructor(nodes: number, private readonly stride: number, private readonly gap: number) {
    this.head = new Int32Array(2 ** Math.ceil(Math.log2(2 * nodes)));
    this.next = new Int32Array(nodes);
    this.cell = new Int32Array(3 * nodes);
  }

  gather(p: Float32Array) {
    const { head, next, cell, stride } = this,
      mask = head.length - 1,
      reach = 2 * this.gap;
    const slot = (h: number) => (h ^ (h >>> 15)) & mask;
    head.fill(-1);
    this.count = 0;
    for (let base = 0; base < next.length; base += stride) {
      // A guide's nodes enter the grid after all of them have looked.
      for (let i = base + 1; i < base + stride; i++) {
        const ax = p[3 * i],
          ay = p[3 * i + 1],
          az = p[3 * i + 2];
        const x = (cell[3 * i] = Math.floor(ax / reach)),
          y = (cell[3 * i + 1] = Math.floor(ay / reach)),
          z = (cell[3 * i + 2] = Math.floor(az / reach));
        for (let u = x - 1; u <= x + 1; u++) {
          const hu = Math.imul(u, 73856093);
          for (let v = y - 1; v <= y + 1; v++) {
            const hv = hu ^ Math.imul(v, 19349663);
            for (let w = z - 1; w <= z + 1; w++) {
              for (let j = head[slot(hv ^ Math.imul(w, 83492791))]; j >= 0; j = next[j]) {
                if (cell[3 * j] !== u || cell[3 * j + 1] !== v || cell[3 * j + 2] !== w) continue;
                const dx = ax - p[3 * j],
                  dy = ay - p[3 * j + 1],
                  dz = az - p[3 * j + 2];
                if (dx * dx + dy * dy + dz * dz >= reach * reach) continue;
                if (this.count === this.pairs.length) {
                  const wider = new Int32Array(2 * this.pairs.length);
                  wider.set(this.pairs);
                  this.pairs = wider;
                }
                this.pairs[this.count++] = 3 * i;
                this.pairs[this.count++] = 3 * j;
              }
            }
          }
        }
      }
      for (let i = base + 1; i < base + stride; i++) {
        const h = slot(Math.imul(cell[3 * i], 73856093) ^ Math.imul(cell[3 * i + 1], 19349663) ^ Math.imul(cell[3 * i + 2], 83492791));
        next[i] = head[h];
        head[h] = i;
      }
    }
  }

  apply(p: Float32Array) {
    const { pairs, count, gap } = this;
    for (let k = 0; k < count; k += 2) {
      const i = pairs[k],
        j = pairs[k + 1];
      const dx = p[i] - p[j],
        dy = p[i + 1] - p[j + 1],
        dz = p[i + 2] - p[j + 2];
      const square = dx * dx + dy * dy + dz * dz;
      if (square >= gap * gap) continue;
      const d = Math.sqrt(square),
        s = (0.5 * (gap - d)) / (d || 1);
      p[i] += dx * s;
      p[i + 1] += d ? dy * s : s;
      p[i + 2] += dz * s;
      p[j] -= dx * s;
      p[j + 1] -= d ? dy * s : s;
      p[j + 2] -= dz * s;
    }
  }
}

type Strand = { root: Root; links: { index: number; weight: number }[]; cut: number; shade: number; phase: number };

export class Groom implements Api.Groom {
  private static readonly sessions = new WeakMap<Api.World, Map<string, Groom>>();

  static forWorld(world: Api.World, name: string, scalp?: Api.BufferGeometryDesc, desc?: Api.GroomDesc) {
    let session = Groom.sessions.get(world);
    if (!session) {
      session = new Map();
      Groom.sessions.set(world, session);
    }
    let groom = session.get(name);
    if (!groom) {
      groom = new Groom(scalp, desc);
      session.set(name, groom);
    }
    return groom;
  }

  readonly guides: Float32Array;
  private readonly previous: Float32Array;
  private readonly edges: V[] = [];
  // Rest edges turned with the scalp, xyz and length per segment.
  private readonly rest: Float64Array;
  private readonly roots: Root[] = [];
  private readonly hairs: Strand[] = [];
  private readonly surface: Float32Array;
  private readonly segments: number;
  private readonly width: number;
  private readonly stiffness: number;
  private readonly drag: number;
  private readonly clump: number;
  private readonly separation: Separation | null;
  private capsules: readonly Api.GroomCapsule[] = [];
  private lastDt = 0;
  private readonly mesh;

  constructor(scalp: Api.BufferGeometryDesc = {}, desc: Api.GroomDesc = {}) {
    const {
      guides = 96,
      strands = 2048,
      segments = 12,
      length: len = 0.15,
      width = 0.001,
      seed = 1,
      curl = 0,
      turns = 2,
      clump = 0.45,
      stiffness = 0.25,
      drag = 5,
      separation = 0,
      edges,
      comb,
      flow,
      lengths,
    } = desc;
    if (
      ![guides, strands, segments].every((n) => Number.isSafeInteger(n) && n >= 1) ||
      segments > 256 ||
      guides * (segments + 1) > 1_000_000 ||
      strands * (segments + 1) > 4_000_000 ||
      !Number.isInteger(seed) ||
      ![len, width, curl, turns, drag, separation, clump, stiffness].every((n) => Number.isFinite(n) && n >= 0) ||
      !len ||
      !width ||
      stiffness > 1 ||
      clump > 1 ||
      (comb && !finite(comb))
    )
      throw new RangeError("Invalid groom dimensions or style");
    if (edges && (edges.length !== guides * segments * 3 || !edges.every(Number.isFinite)))
      throw new RangeError("Expected one xyz edge per guide segment");
    this.segments = segments;
    this.width = width;
    this.stiffness = stiffness;
    this.drag = drag;
    this.clump = clump;
    this.rest = new Float64Array(guides * segments * 4);
    this.separation = separation ? new Separation(guides * (segments + 1), segments + 1, separation) : null;
    const p = (this.surface = scalp.positions?.slice() ?? new Float32Array());
    let state = seed >>> 0;
    const random = () => (state = (Math.imul(state, 1664525) + 1013904223) >>> 0) / 4294967296;
    const indices = scalp.indices ?? Uint32Array.from({ length: p.length / 3 }, (_, i) => i);
    const sample = sampler(p, indices, desc.density, random);
    const colors = scalp.colors;
    const channels = colors ? colors.length / (p.length / 3) : 0;
    if (colors && ((channels !== 3 && channels !== 4) || !colors.every(Number.isFinite)))
      throw new RangeError("Expected RGB or RGBA per scalp vertex");
    if (flow && (flow.length !== p.length || !flow.every(Number.isFinite)))
      throw new RangeError("Expected one xyz comb direction per scalp vertex");
    if (lengths && (lengths.length !== p.length / 3 || lengths.some((s) => !Number.isFinite(s) || s <= 0)))
      throw new RangeError("Expected a positive length scale per scalp vertex");
    const roots = desc.roots;
    if (roots && (roots.length !== guides * 3 || !roots.every(Number.isFinite)))
      throw new RangeError("Expected one triangle and two weights per guide");
    function guideRoot(g: number): Root {
      if (!roots) return sample();
      const triangle = roots[3 * g], u = roots[3 * g + 1], v = roots[3 * g + 2];
      const i = triangle * 3;
      if (!Number.isInteger(triangle) || i < 0 || i >= indices.length || u < 0 || v < 0 || Math.fround(u + v) > 1)
        throw new RangeError("Invalid groom root triangle or barycentric weights");
      return { a: indices[i], b: indices[i + 1], c: indices[i + 2], u, v };
    }
    this.guides = new Float32Array(guides * (segments + 1) * 3);
    this.previous = new Float32Array(this.guides.length);
    const anchors: V[] = [];
    const outward: V[] = [];
    for (let g = 0; g < guides; g++) {
      const r = guideRoot(g),
        f = frame(p, r);
      this.roots.push(r);
      anchors.push(position(p, r));
      outward.push(f.z);
      const direction = flow ? position(flow, r) : comb;
      const lay = direction && length(direction) ? normalize(direction) : f.z;
      const localLength = lengths ? len * attribute(lengths, r) : len;
      const side = perpendicular(lay),
        other = cross(lay, side);
      const phase = random(),
        step = (localLength * (0.86 + 0.14 * random())) / segments;
      for (let j = 0; j < segments; j++) {
        if (edges) {
          const edge = read(edges, g * segments + j);
          if (!length(edge)) throw new RangeError("A guide edge cannot have zero length");
          this.edges.push(edge);
          continue;
        }
        const t = (j + 0.5) / segments;
        const [s, c] = sincos(2 * Math.PI * (t * turns + phase));
        const wave = scale(add(scale(side, c), scale(other, s)), (curl * 2 * Math.PI * turns) / localLength);
        const direction = add(lerp(f.z, lay, Math.min(1, t * 3)), wave);
        const edge = scale(length(direction) ? normalize(direction) : lay, step);
        this.edges.push({ x: dot(edge, f.x), y: dot(edge, f.y), z: dot(edge, f.z) });
      }
    }
    this.reset();
    const n = strands * (segments + 1) * 2;
    this.mesh = {
      positions: new Float32Array(n * 3),
      normals: new Float32Array(n * 3),
      tangents: new Float32Array(n * 4),
      uvs: new Float32Array(n * 2),
      colors: new Float32Array(n * 3),
      indices: new Uint32Array(6 * strands * segments),
      dynamic: true,
      physics: false,
    };
    for (let i = 0; i < strands; i++) {
      const root = sample(),
        at = position(p, root);
      // On an ear or a folded scalp the Euclidean nearest guide can
      // grow out of the opposite face. Prefer the same hemisphere.
      const normal = frame(p, root).z;
      const links = anchors
        .map((a, index) => ({
          index: index * (segments + 1),
          weight: (Math.max(0, dot(normal, outward[index])) / (distance(a, at) + 1e-6)) ** 2,
        }))
        .sort((a, b) => b.weight - a.weight)
        .slice(0, 3);
      const total = links.reduce((sum, g) => sum + g.weight, 0);
      if (total) {
        for (const link of links) link.weight /= total;
      } else {
        const nearest = anchors.reduce((best, a, k) => distance(a, at) < distance(anchors[best], at) ? k : best, 0);
        links.length = 1;
        links[0] = { index: nearest * (segments + 1), weight: 1 };
      }
      const shade = 0.6 + random() * 0.65;
      const pigment = colors ? [0, 1, 2].map((k) => attribute(colors, root, channels, k)) : [1, 1, 1];
      this.hairs.push({ root, links, cut: 0.88 + random() * 0.12, shade, phase: random() * 2 * Math.PI });
      for (let j = 0; j <= segments; j++) {
        const v = (i * (segments + 1) + j) * 2,
          t = j / segments;
        this.mesh.uvs.set([0, t, 1, t], v * 2);
        for (let k = 0; k < 3; k++) {
          const tone = pigment[k] * shade * (0.34 + 0.66 * Math.sqrt(t));
          this.mesh.colors[v * 3 + k] = this.mesh.colors[v * 3 + k + 3] = tone;
        }
        if (j < segments) this.mesh.indices.set([v, v + 1, v + 2, v + 2, v + 1, v + 3], 6 * (i * segments + j));
      }
    }
  }

  private bind(positions?: Float32Array | null) {
    const p = positions ?? this.surface;
    if (p.length !== this.surface.length || !p.every(Number.isFinite))
      throw new RangeError("Invalid animated scalp positions");
    const frames = this.roots.map((r) => frame(p, r));
    if (frames.some((f) => !length(f.z))) throw new RangeError("Collapsed guide triangle");
    this.surface.set(p);
    for (let g = 0; g < frames.length; g++) {
      const f = frames[g];
      for (let j = 0; j < this.segments; j++) {
        const i = g * this.segments + j,
          e = this.edges[i];
        const rest = add(add(scale(f.x, e.x), scale(f.y, e.y)), scale(f.z, e.z));
        this.rest.set([rest.x, rest.y, rest.z, length(rest)], 4 * i);
      }
    }
  }

  reset(positions?: Float32Array | null) {
    this.bind(positions);
    for (let g = 0; g < this.roots.length; g++) {
      let at = position(this.surface, this.roots[g]);
      for (let j = 0; j <= this.segments; j++) {
        write(this.guides, g * (this.segments + 1) + j, at);
        if (j < this.segments) {
          const [x, y, z] = this.rest.subarray(4 * (g * this.segments + j));
          at = add(at, { x, y, z });
        }
      }
    }
    this.previous.set(this.guides);
    this.lastDt = 0;
    this.capsules = [];
  }

  step(dt: number, input: Api.GroomStep = {}) {
    const gravity = input.gravity ?? { x: 0, y: -9.81, z: 0 },
      wind = input.wind ?? zero,
      caps = input.capsules ?? [];
    if (
      !(dt > 0 && dt <= 0.1) ||
      !finite(gravity) ||
      !finite(wind) ||
      caps.some((c) => !finite(c.a) || !finite(c.b) || !Number.isFinite(c.radius) || c.radius < 0)
    ) {
      throw new RangeError("Invalid groom time, forces or contact shape");
    }
    if (input.positions) this.bind(input.positions);
    this.capsules = caps;
    const { guides: p, previous, rest, segments } = this,
      stride = segments + 1;
    const steps = Math.ceil(dt * 120),
      h = dt / steps,
      damping = 1 / (1 + this.drag * h);
    const force = scale(add(gravity, scale(wind, this.drag)), h * h * damping);
    // Every guide node passes here dozens of times a tick: plain numbers
    // over the packed arrays, no vectors allocated.
    for (let tick = 0; tick < steps; tick++) {
      const keep = (this.lastDt ? h / this.lastDt : 1) * damping;
      this.lastDt = h;
      for (let g = 0; g < this.roots.length; g++) {
        const base = g * stride;
        write(p, base, lerp(read(p, base), position(this.surface, this.roots[g]), 1 / (steps - tick)));
        for (let k = 3 * (base + 1); k < 3 * (base + stride); k += 3) {
          const x = p[k],
            y = p[k + 1],
            z = p[k + 2];
          p[k] = x + (x - previous[k]) * keep + force.x;
          p[k + 1] = y + (y - previous[k + 1]) * keep + force.y;
          p[k + 2] = z + (z - previous[k + 2]) * keep + force.z;
          previous[k] = x;
          previous[k + 1] = y;
          previous[k + 2] = z;
        }
      }
      this.separation?.gather(p);
      for (let pass = 0; pass < 6; pass++) {
        const last = pass === 5;
        // Alternate with length projection: a push along the strand
        // would otherwise be undone before it could part the locks.
        if (!last) this.separation?.apply(p);
        for (let g = 0; g < this.roots.length; g++) {
          for (let j = 1; j < stride; j++) {
            const k = 3 * (g * stride + j),
              r = 4 * (g * segments + j - 1);
            const ax = p[k - 3],
              ay = p[k - 2],
              az = p[k - 1],
              bx = p[k],
              by = p[k + 1],
              bz = p[k + 2];
            // Groom attraction falls off toward the free end. The last
            // sweep propagates exact lengths outward from the pinned root.
            const bend = last ? 0 : this.stiffness * (j === 1 ? 1 : 0.16 / j);
            let x = bx - ax,
              y = by - ay,
              z = bz - az;
            x += (rest[r] - x) * bend;
            y += (rest[r + 1] - y) * bend;
            z += (rest[r + 2] - z) * bend;
            const l = Math.sqrt(x * x + y * y + z * z);
            const s = l ? rest[r + 3] / l : 1;
            if (!l) [x, y, z] = [rest[r], rest[r + 1], rest[r + 2]];
            const share = j === 1 || last ? 1 : 0.5;
            const mx = (ax + x * s - bx) * share,
              my = (ay + y * s - by) * share,
              mz = (az + z * s - bz) * share;
            if (j !== 1 && !last) {
              p[k - 3] = ax - mx;
              p[k - 2] = ay - my;
              p[k - 1] = az - mz;
            }
            // Final length cleanup moves only the child. Transport its
            // history too, or this one-sided correction pumps energy
            // into the free end of a long chain even in still air.
            if (last) {
              previous[k] += mx;
              previous[k + 1] += my;
              previous[k + 2] += mz;
            }
            p[k] = bx + mx;
            p[k + 1] = by + my;
            p[k + 2] = bz + mz;
            for (const c of caps) {
              const ux = c.b.x - c.a.x,
                uy = c.b.y - c.a.y,
                uz = c.b.z - c.a.z;
              const along = (p[k] - c.a.x) * ux + (p[k + 1] - c.a.y) * uy + (p[k + 2] - c.a.z) * uz;
              const t = Math.max(0, Math.min(1, along / (ux * ux + uy * uy + uz * uz || 1)));
              const dx = p[k] - (c.a.x + ux * t),
                dy = p[k + 1] - (c.a.y + uy * t),
                dz = p[k + 2] - (c.a.z + uz * t),
                reach = c.radius + this.width / 2;
              if (dx * dx + dy * dy + dz * dz < reach * reach) write(p, k / 3, outside(read(p, k / 3), [c], this.width / 2));
            }
          }
        }
      }
    }
  }

  geometry(eye: V) {
    if (!finite(eye)) throw new RangeError("Invalid groom eye");
    const n = this.segments,
      p = this.guides,
      line: V[] = [];
    const { positions, normals, tangents } = this.mesh;
    for (let i = 0; i < this.hairs.length; i++) {
      const hair = this.hairs[i],
        root = position(this.surface, hair.root);
      const nearest = hair.links[0].index;
      const offset = sub(read(p, nearest), root);
      const f = frame(this.surface, hair.root);
      const [s, c] = sincos(hair.phase);
      let radial = add(scale(f.x, s), scale(f.y, c));
      line[0] = root;
      let previous = root;
      for (let j = 1; j <= n; j++) {
        const t = j / n,
          gather = this.clump * t;
        let at = add(root, scale(offset, gather));
        for (const { index, weight } of hair.links) {
          const share = weight * (1 - gather) + (index === nearest ? gather : 0);
          at = add(at, scale(sub(read(p, index + j), read(p, index)), share * hair.cut));
        }
        // Transport the flyaway around the local shaft instead of
        // scattering in world XZ. Its curl follows the moving surface.
        const delta = sub(at, previous);
        previous = at;
        if (length(delta)) {
          const axis = normalize(delta);
          const projected = sub(radial, scale(axis, dot(axis, radial)));
          radial = length(projected) > 1e-6 ? normalize(projected) : perpendicular(axis);
          const [sn, cs] = sincos((1.5 + hair.phase) / n);
          radial = add(scale(radial, cs), scale(cross(axis, radial), sn));
        }
        const spread = this.width * t * (hair.shade < 0.66 ? 8 : 1.8);
        line[j] = outside(add(at, scale(radial, spread)), this.capsules, this.width / 2);
      }
      let last: V | undefined;
      for (let j = 0; j <= n; j++) {
        const point = line[j],
          delta = sub(line[Math.min(n, j + 1)], line[Math.max(0, j - 1)]);
        const along = length(delta) ? normalize(delta) : up;
        let side = cross(along, sub(eye, point));
        side = length(side) > 1e-8 ? normalize(side) : perpendicular(along);
        if (last && dot(last, side) < 0) side = scale(side, -1);
        last = side;
        const normal = cross(side, along),
          t = j / n;
        const half = scale(side, 0.5 * this.width * (1 - 0.95 * t * t));
        const v = 2 * (i * (n + 1) + j);
        write(positions, v, sub(point, half));
        write(positions, v + 1, add(point, half));
        for (const k of [v, v + 1]) {
          write(normals, k, normal);
          tangents.set([side.x, side.y, side.z, 1], k * 4);
        }
      }
    }
    return this.mesh;
  }
}
