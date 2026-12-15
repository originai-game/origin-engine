// og-cover grid.rs: the placement's passes, one invocation per cell of
// the step's rule (cover_step: rule, round, pass, cells). A cell is four
// words: x, z (units, i32 bits), radius | edge << 15, and a dart's rank or
// a kept point's 1. Dispatch ceil(cells / 64) workgroups, over x up to
// 65535 and the rest over y.

fn cover_slot(id: vec3<u32>, n: vec3<u32>) -> u32 {
  return id.x + id.y * n.x * 64u;
}

fn cover_cell_hash(seed: u32, ci: i32, cj: i32) -> u32 {
  return cover_mix(cover_mix(seed, u32(ci)), u32(cj));
}

fn cover_cell_of(rule: CoverRule, slot: u32) -> vec2<i32> {
  let w = u32(rule.grid.z);
  return rule.grid.xy + vec2<i32>(i32(slot % w), i32(slot / w));
}

// Rule `rule`'s cells within `d` of `v` along `axis`: [lo, hi).
fn cover_around(rule: CoverRule, v: i32, d: u32, axis: u32) -> vec2<u32> {
  let c = i32(rule.radius.w);
  let lo = cover_floor_div(v - i32(d), c) - rule.grid[axis];
  let hi = cover_floor_div(v + i32(d), c) - rule.grid[axis] + 1;
  let n = rule.grid[axis + 2u];
  return vec2<u32>(u32(clamp(lo, 0, n)), u32(clamp(hi, 0, n)));
}

// Whether a kept point of rule `e` stands nearer (x, z) than `gap` (or,
// with gap 0, the larger of `radius` and its own), looking `reach` round.
fn cover_near(e: u32, x: i32, z: i32, reach: u32, gap: u32, radius: u32) -> bool {
  let rule = cover_job.rules[e];
  let cs = cover_around(rule, x, reach, 0u);
  let rs = cover_around(rule, z, reach, 1u);
  let w = u32(rule.grid.z);
  for (var r = rs.x; r < rs.y; r++) {
    for (var c = cs.x; c < cs.y; c++) {
      let k = cover_cells[rule.place.x + r * w + c];
      if (k.w == 0u) { continue; }
      var g = gap;
      if (g == 0u) { g = max(radius, k.z & 0x7fffu); }
      if (cover_nearer(i32(k.x) - x, i32(k.y) - z, g)) { return true; }
    }
  }
  return false;
}

fn cover_dart_site(k: u32, slot: u32) -> vec4<u32> {
  let rule = cover_job.rules[k];
  let cell = cover_cell_of(rule, slot);
  let size = rule.radius.w;
  let seed = cover_cell_hash(rule.ident.z, cell.x, cell.y);
  let h = cover_mix(seed, cover_step.y);
  let x = cell.x * i32(size) + i32(cover_mul_shr(cover_draw16(h, 1u), size, 16u));
  let z = cell.y * i32(size) + i32(cover_mul_shr(cover_draw16(h, 2u), size, 16u));
  return vec4<u32>(u32(x), u32(z), seed, h);
}

fn cover_make_dart(k: u32, slot: u32) -> vec4<u32> {
  let none = vec4<u32>(0u);
  let rule = cover_job.rules[k];
  let site = cover_dart_site(k, slot);
  let x = i32(site.x);
  let z = i32(site.y);
  let seed = site.z;
  let h = site.w;
  let area = cover_job.area;
  if (x < area.x || z < area.y || x >= area.z || z >= area.w) { return none; }
  let ch = cover_dart_chance(slot, k, x, z);
  if (cover_draw16(seed, 3u) >= ch.x) { return none; }
  for (var e = 0u; e < k; e++) {
    let d = max(rule.rules.x, cover_job.rules[e].rules.x);
    if (d > 0u && cover_near(e, x, z, d, d, 0u)) { return none; }
  }
  let share = cover_share(rule.radius.z, x, z, 0u);
  let radius = rule.radius.x + cover_mul_shr(rule.radius.y - rule.radius.x, share, 16u);
  if (cover_near(k, x, z, rule.radius.y, 0u, radius)) { return none; }
  return vec4<u32>(u32(x), u32(z), radius | (ch.y << 15u), cover_hash(h ^ 0x27d4eb2fu));
}

@compute @workgroup_size(64)
fn cover_darts(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) n: vec3<u32>) {
  let slot = cover_slot(id, n);
  if (slot >= cover_step.w) { return; }
  let k = cover_step.x;
  var dart = vec4<u32>(0u);
  if (cover_cells[cover_job.rules[k].place.x + slot].w == 0u) { dart = cover_make_dart(k, slot); }
  cover_dart_buf[slot] = dart;
}

// a outranks b: by rank, then row, then column.
fn cover_outranks(a: vec3<u32>, b: vec3<u32>) -> bool {
  if (a.x != b.x) { return a.x > b.x; }
  if (a.y != b.y) { return a.y > b.y; }
  return a.z > b.z;
}

@compute @workgroup_size(64)
fn cover_resolve(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) n: vec3<u32>) {
  let slot = cover_slot(id, n);
  if (slot >= cover_step.w) { return; }
  let rule = cover_job.rules[cover_step.x];
  let d = cover_dart_buf[slot];
  if (d.z == 0u) { return; }
  let x = i32(d.x);
  let z = i32(d.y);
  let w = u32(rule.grid.z);
  let me = vec3<u32>(d.w, slot / w, slot % w);
  let cs = cover_around(rule, x, rule.radius.y, 0u);
  let rs = cover_around(rule, z, rule.radius.y, 1u);
  for (var r = rs.x; r < rs.y; r++) {
    for (var c = cs.x; c < cs.y; c++) {
      let o = r * w + c;
      let od = cover_dart_buf[o];
      if (o == slot || od.z == 0u) { continue; }
      let g = max(d.z & 0x7fffu, od.z & 0x7fffu);
      if (cover_nearer(i32(od.x) - x, i32(od.y) - z, g) && cover_outranks(vec3<u32>(od.w, r, c), me)) { return; }
    }
  }
  cover_cells[rule.place.x + slot] = vec4<u32>(d.x, d.y, d.z, 1u);
}

// Each cell's copy where it is kept and stands in the owned area: x, z,
// radius | edge << 15 and its own hash (zero elsewhere), at the cell's
// place in the copies buffer (the cell buffer's layout).
@compute @workgroup_size(64)
fn cover_emit(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) n: vec3<u32>) {
  let slot = cover_slot(id, n);
  if (slot >= cover_step.w) { return; }
  let rule = cover_job.rules[cover_step.x];
  let k = cover_cells[rule.place.x + slot];
  let x = i32(k.x);
  let z = i32(k.y);
  let own = cover_job.own;
  var out = vec4<u32>(0u);
  if (k.w != 0u && x >= own.x && z >= own.y && x < own.z && z < own.w) {
    let cell = cover_cell_of(rule, slot);
    out = vec4<u32>(k.x, k.y, k.z, cover_cell_hash(rule.ident.z, cell.x, cell.y));
  }
  cover_copies[rule.place.x + slot] = out;
}
