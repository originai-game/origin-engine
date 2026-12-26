exec(open('/tmp/ed1.py').read().split('# worldgen: the jet')[0])
sub('crates/og-render-data/shaders/water_curtain.wgsl',[
('''// The seconds of its water a curtain's strands end over where a fluid's begins or ends (curtain.rs PART), and those
// each thins out over.
const CURTAIN_PART: f32 = 0.35;
const CURTAIN_THINS: f32 = 0.08;
''','''// The seconds of its water a curtain breaks up over where a fluid's begins or ends (curtain.rs PART).
const CURTAIN_PART: f32 = 0.35;
'''),
('''  // Where it gives way to a fluid's water it ends strand by strand.
  let frayed = (CURTAIN_PART - CURTAIN_THINS) * clamp(1.7 * strand - 0.35, 0.0, 1.0);
  let begins = smoothstep(0.0, CURTAIN_THINS, in.sheet.z - in.part.x + frayed + CURTAIN_THINS);
  let ends = smoothstep(0.0, CURTAIN_THINS, in.part.y - frayed - in.sheet.z);
  let cover = sheet_cover * side * film * above_pool * begins * ends;''','''  // Where a fluid's water follows it or runs ahead of it, it breaks up among that water along the same turbulence.
  let since = in.sheet.z - in.part.x + CURTAIN_PART;
  let until = in.part.y + min(in.part.y, CURTAIN_PART) - in.sheet.z;
  let whole = clamp(min(since, until) / CURTAIN_PART, 0.0, 1.0);
  let parted = smoothstep(0.0, 0.3, 1.3 * whole - (0.5 - 0.35 * clamp(core, -1.4, 1.4)));
  let cover = sheet_cover * side * film * above_pool * parted;'''),
])
sub('crates/og-render/src/systems/water/fall/curtain.rs',[
('''/// The seconds of its water a curtain's strands end over where a fluid's
/// begins or ends, CURTAIN_PART in water_curtain.wgsl: the first of a fluid
/// falls some 0.15 s behind the last of its curtain.
''','''/// The seconds of its water a curtain breaks up over where a fluid's begins
/// or ends, CURTAIN_PART in water_curtain.wgsl: the first of a fluid falls
/// some 0.15 s behind the last of its curtain.
'''),
('and of the strands it ends in, over','and of what it breaks up into, over'),
('partition_point(|&s| s < mesh[1])','partition_point(|&s| s < mesh[1] + PART)'),
])
sub('crates/og-render/src/systems/water/fall/mod.rs',[("each ending in strands\n//!   among the fluid's water;","each breaking up\n//!   among the fluid's water;")])
