//! A generated terrain seen without a GPU or a game: `og preview terrain`.
//!
//! The terrain is made as the cook makes it, from the project's checked
//! content (only its closure and the scatters' are evaluated; nothing is
//! cooked or written), and each stage that ran is measured as it finishes:
//! its time, heights, volume, change from the stage before and slopes.
//! The surface the cook would write is drawn as images an agent reads to
//! judge it: hillshade, shaded height with contours, slope, the layers'
//! shares, the density of the scatters projected onto it, and each road
//! straightened, close enough to see its ruts and its edge.
//!
//! Stderr says which part is done and which runs, once one takes long.
//!
//! The generator is reached only through [`terrain::Prepared::staged`],
//! a named heights snapshot per stage, so a stage graph can feed the same
//! report by its stage names.

use std::path::Path;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use image::{Rgba, RgbaImage, imageops};
use serde_json::{Value, json};

pub use crate::cook::systems::terrain::FEWER_CLIFFS;

use super::index;
use crate::cook::{
    CookOptions, Laps, authored,
    source_project::Project,
    source_schemas::procedural::ScatterInput,
    systems::terrain::{self, Field},
};
use crate::format::TerrainRiverRow;

/// One image of a preview: where it goes under the output directory, a
/// short capitals label for a contact sheet, and its pixels.
pub struct Image {
    pub file: String,
    pub label: String,
    pub image: RgbaImage,
}

/// A terrain's preview: its report (as `preview.json`) and its images.
pub struct Preview {
    pub report: Value,
    pub images: Vec<Image>,
}

/// Images are drawn with their longer side between these (samples are
/// scaled up by a whole factor or down to the larger), so a small terrain
/// is still legible and a large one stays a file an agent can read.
const SHORTEST_SIDE: u32 = 512;
const LONGEST_SIDE: u32 = 1024;
/// The slope image's ramp runs from flat to this many degrees (and
/// saturates past it), the same for every terrain so images compare.
const SLOPE_RAMP: f32 = 60.0;
/// Slopes counted as flat (buildable) and steep (cliff) in the report.
const FLAT: f32 = 5.0;
const STEEP: f32 = 35.0;
/// Bins of the final heights' histogram.
const HISTOGRAM: usize = 16;

/// Says on stderr how far a preview is: each part that took a second as it
/// ends, and every ten seconds what it is still at.
struct Progress {
    at: Arc<Mutex<(String, Instant)>>,
    /// Dropped with the preview, which ends the ticker.
    _alive: Sender<()>,
}

impl Progress {
    const TICK: Duration = Duration::from_secs(10);

    fn new(first: &str) -> Progress {
        let at = Arc::new(Mutex::new((first.to_owned(), Instant::now())));
        let (alive, ended) = channel::<()>();
        let shown = at.clone();
        std::thread::spawn(move || {
            while let Err(RecvTimeoutError::Timeout) = ended.recv_timeout(Self::TICK) {
                let (doing, since) = shown.lock().expect("no poisoning").clone();
                eprintln!(
                    "og preview terrain: {doing}, {:.0} s so far",
                    since.elapsed().as_secs_f64()
                );
            }
        });
        Progress { at, _alive: alive }
    }

    /// `part` ended; `next` is what runs now. The milliseconds it took.
    fn done(&self, part: &str, next: &str) -> f64 {
        let mut at = self.at.lock().expect("no poisoning");
        let took = at.1.elapsed();
        if took >= Duration::from_secs(1) {
            eprintln!(
                "og preview terrain: {part} took {:.1} s",
                took.as_secs_f64()
            );
        }
        *at = (next.to_owned(), Instant::now());
        took.as_secs_f64() * 1000.0
    }
}

/// The terrain `asset` (a content ID, or the path of its `.ts` file under
/// `root`, or a place's `<id>#terrain`) made stage by stage. `stages` names the stages whose own
/// hillshade and change images are drawn too (`all`: every stage).
pub fn terrain(root: &Path, asset: &str, stages: Option<&str>) -> Result<Preview, String> {
    let started = Instant::now();
    let progress = Progress::new("evaluating the content");
    let project = Project::open(root).map_err(|e| e.to_string())?;
    let entries =
        crate::cook::source_index::Index::open(root, &project).map_err(|e| e.to_string())?;
    let file = asset.replace('\\', "/");
    let id = entries
        .files
        .get(file.trim_start_matches("./"))
        .cloned()
        .unwrap_or_else(|| asset.to_owned());
    // A place brings its land with it.
    let owner = id.strip_suffix("#terrain").unwrap_or(&id).to_owned();
    let entry = entries.entries.get(&owner).ok_or_else(|| {
        format!("{asset}: no such content entry (a content ID or a content .ts path)")
    })?;
    if entry.factory != (if owner == id { "terrain" } else { "place" }) {
        return Err(format!(
            "{id} is a file.{}, not a file.terrain",
            entry.factory
        ));
    }
    // The terrain and every scatter, which may project onto it.
    let mut roots = vec![owner];
    roots.extend(
        entries
            .entries
            .values()
            .filter(|e| e.factory == "scatter")
            .map(|e| e.id.clone()),
    );
    let options = CookOptions {
        roots: Some(roots),
        progress: false,
        ..CookOptions::default()
    };
    let cook_index = index::Index::open(root, &options);
    let mut laps = Laps::new(started, false);
    let made = authored(root, &options, &cook_index, None, &mut laps).map_err(|e| e.to_string())?;
    let source = made
        .sources
        .iter()
        .find(|s| s.rel == id)
        .ok_or_else(|| format!("{id}: not prepared"))?;
    if let Some(e) = &source.error {
        return Err(format!("{id}: {e}"));
    }
    let prepared = terrain::get(source, &id)?;
    let evaluate_ms = progress.done("evaluating the content", "the first stage");

    // Each stage's heights as it finishes, timed from the one before (the
    // first from the start, reading its inputs).
    let mut snapshots: Vec<(String, f64, Vec<f32>)> = Vec::new();
    let field = prepared.staged(&mut |name, heights| {
        let ms = progress.done(&format!("stage {name}"), &format!("after stage {name}"));
        snapshots.push((name.to_owned(), ms, heights.to_vec()));
    })?;
    progress.done("what follows the stages", "measuring and drawing");
    let g = Grid::of(&field);
    if let Some(s) = stages
        && s != "all"
        && !snapshots.iter().any(|(n, ..)| n == s)
    {
        let ran: Vec<_> = snapshots.iter().map(|(n, ..)| n.as_str()).collect();
        return Err(format!(
            "{id} has no stage `{s}`; it ran: {}",
            ran.join(", ")
        ));
    }
    let wanted = |name: &str| stages.is_some_and(|s| s == "all" || s == name);
    let mut records = Vec::new();
    let mut images = Vec::new();
    for (n, (name, ms, heights)) in snapshots.iter().enumerate() {
        if heights.len() != g.n() {
            return Err(format!(
                "{id}: stage {name} has {} samples, the terrain {}",
                heights.len(),
                g.n()
            ));
        }
        let before = n.checked_sub(1).map(|p| &snapshots[p].2);
        let mut record = json!({ "stage": name, "ms": milli(*ms) });
        if let Value::Object(m) = stats(&g, heights) {
            record.as_object_mut().expect("an object").extend(m);
        }
        if let Some(before) = before {
            record["change"] = change(&g, before, heights);
        }
        if wanted(name) {
            images.push(Image {
                file: format!("stages/{n:02}-{name}.hillshade.png"),
                label: format!("{n} {}", name.to_uppercase()),
                image: g.fit(&g.paint(|i| grey(g.shade(heights, i)))),
            });
            // A stage that left the heights as they were (materials) has no change to draw.
            if let Some(before) = before.filter(|b| b.as_slice() != heights.as_slice()) {
                let (img, scale) = delta(&g, before, heights);
                record["change"]["imageScale"] = milli(scale as f64);
                images.push(Image {
                    file: format!("stages/{n:02}-{name}.delta.png"),
                    label: format!("{n} {} CHANGE", name.to_uppercase()),
                    image: g.fit(&img),
                });
            }
        }
        records.push(record);
    }
    let stages_ms: f64 = snapshots.iter().map(|(_, ms, _)| ms).sum();
    let doc = &prepared.doc;
    let sea = doc.generate.as_ref().and_then(|g| g.sea);
    let (fed, dry) = ledges(&field, doc.generate.as_ref(), &g, &snapshots)?;
    drop(snapshots);

    let (lo, hi) = range(&field.heights);
    let mut main = vec![
        Image {
            file: "hillshade.png".into(),
            label: "HILLSHADE".into(),
            image: g.paint(|i| grey(g.shade(&field.heights, i))),
        },
        Image {
            file: "height.png".into(),
            label: format!("HEIGHT {} TO {} M", round1(lo), round1(hi)),
            image: height_image(&g, &field.heights, sea),
        },
        Image {
            file: "slope.png".into(),
            label: format!("SLOPE 0 TO {SLOPE_RAMP} DEG"),
            image: g.paint(|i| ramp(&SLOPE, g.slope(&field.heights, i) / SLOPE_RAMP)),
        },
    ];
    let shares = layer_shares(&g, &field, doc);
    let mut layers = Vec::new();
    if !doc.layers.is_empty() {
        main.push(Image {
            file: "layers.png".into(),
            label: "LAYERS".into(),
            image: g.paint(|i| {
                let k = g.shade(&field.heights, i) * 0.6 + 0.4;
                let mut c = [0.0f32; 3];
                for (l, (_, _, layer)) in doc.layers.iter().enumerate() {
                    for (ch, v) in c.iter_mut().zip(layer.color.to_array()) {
                        *ch += shares[l][i] * srgb(v);
                    }
                }
                Rgba([to8(c[0] * k), to8(c[1] * k), to8(c[2] * k), 255])
            }),
        });
        for (l, (_, _, layer)) in doc.layers.iter().enumerate() {
            let coverage = shares[l].iter().map(|&v| v as f64).sum::<f64>() / g.n() as f64;
            main.push(Image {
                file: format!("layer-{l}.png"),
                label: format!("LAYER {l}"),
                image: g.paint(|i| grey(shares[l][i])),
            });
            layers.push(json!({
                "layer": l,
                "color": layer.color.to_array().map(|v| milli(v as f64)),
                "coverage": milli(coverage),
                "image": format!("layer-{l}.png"),
            }));
        }
    }
    let scatters = scatters(&made, &id)?;
    if !scatters.is_empty() {
        main.push(Image {
            file: "scatter.png".into(),
            label: "SCATTER DENSITY".into(),
            image: scatter_image(&g, &field, &scatters),
        });
    }
    for img in &mut main {
        img.image = g.fit(&img.image);
    }
    let colors: Vec<_> = doc
        .layers
        .iter()
        .map(|(_, _, l)| l.color.to_array())
        .collect();
    for (k, road) in field.settled.iter().flat_map(|s| &s.roads).enumerate() {
        main.push(Image {
            file: format!("road-{k}.png"),
            label: format!("ROAD {k}, {ROAD_ROW} M A ROW"),
            image: road_image(&g, road, &shares, &colors)?,
        });
    }

    let mut histogram = [0u64; HISTOGRAM];
    let span = (hi - lo).max(f32::MIN_POSITIVE);
    for h in &field.heights {
        histogram[(((h - lo) / span * HISTOGRAM as f32) as usize).min(HISTOGRAM - 1)] += 1;
    }
    let mut report = json!({
        "terrain": id,
        "file": entry.file,
        "samples": [field.columns, field.rows],
        "size": field.size.map(|v| milli(v as f64)),
        "cell": [milli(g.cell[0] as f64), milli(g.cell[1] as f64)],
        "orientation": "image top is -z, left is -x; one pixel row per sample row",
        "seaLevel": sea.map(|s| milli(s as f64)),
        "landFraction": sea.map(|s| {
            milli(field.heights.iter().filter(|h| **h > s).count() as f64 / g.n() as f64)
        }),
        "riverLength": field.generated.map(|(_, r)| milli(r as f64)),
        "rivers": rivers(&field),
        "lakes": field.water.iter().flat_map(|w| &w.lakes).map(|l| json!({
            "level": milli(l.level as f64),
            "area": milli(l.area as f64),
            "depth": milli(l.depth as f64),
        })).collect::<Vec<_>>(),
        "fedFalls": fed,
        "dryLedges": dry,
        "roads": roads(&field, doc.generate.as_ref(), &g)?,
        "cliffs": (!field.cliffs.faces.is_empty()).then(|| {
            let c = &field.cliffs;
            json!({
                "faces": c.faces.len(),
                "triangles": c.triangles(),
                "megabytes": milli(c.bytes() as f64 / 1e6),
            })
        }),
        "histogram": { "bins": histogram, "range": [milli(lo as f64), milli(hi as f64)] },
        "final": stats(&g, &field.heights),
        "stages": records,
        "layers": layers,
        "scatter": scatters.iter().map(|s| s.report(&g)).collect::<Vec<_>>(),
        "timings": {
            "evaluateMs": milli(evaluate_ms),
            "stagesMs": milli(stages_ms),
            "totalMs": milli(started.elapsed().as_secs_f64() * 1000.0),
        },
    });
    progress.done("measuring and drawing", "");
    main.extend(images);
    report["images"] = json!(main.iter().map(|i| i.file.clone()).collect::<Vec<_>>());
    Ok(Preview {
        report,
        images: main,
    })
}

/// Each river its water stage made: where it starts and ends, its length,
/// the water it carries from start to end (m³/s) and how wide it is there,
/// and its falls, each at its lip with its drop, width and water.
fn rivers(field: &Field) -> Vec<Value> {
    let rows = field.water.as_ref().map_or(&[][..], |w| &w.rivers);
    let place = |p: &TerrainRiverRow| json!([milli(p.x as f64), milli(p.z as f64)]);
    rows.chunk_by(|a, b| a.river == b.river)
        .map(|course| {
            let run = |w: &[TerrainRiverRow]| (w[1].x - w[0].x).hypot(w[1].z - w[0].z);
            let falls: Vec<Value> = (course.windows(2))
                .filter(|w| og_worldgen::terrain::is_fall(w[0].level - w[1].level, run(w)))
                .map(|w| {
                    json!({
                        "at": place(&w[0]),
                        "drop": milli((w[0].level - w[1].level) as f64),
                        "width": milli(w[0].width as f64),
                        "flow": milli(w[0].flow as f64),
                    })
                })
                .collect();
            let (start, end) = (&course[0], &course[course.len() - 1]);
            json!({
                "from": place(start),
                "to": place(end),
                "length": milli(course.windows(2).map(run).sum::<f32>() as f64),
                "flow": [milli(start.flow as f64), milli(end.flow as f64)],
                "width": [milli(start.width as f64), milli(end.width as f64)],
                "falls": falls,
            })
        })
        .collect()
}

/// What the falls its water stage was asked for were given
/// ([`og_worldgen::terrain::fed_falls`]), and the ledges one may have been
/// meant at that no river reaches ([`og_worldgen::terrain::dry_ledges`]), on
/// the ground the stage found (`snapshots`: each stage's heights).
fn ledges(
    field: &Field,
    generate: Option<&og_api::wire::TerrainDesc>,
    g: &Grid,
    snapshots: &[(String, f64, Vec<f32>)],
) -> Result<(Vec<Value>, Vec<Value>), String> {
    let water = generate
        .iter()
        .flat_map(|d| &d.stages)
        .find_map(|s| match s {
            og_api::wire::TerrainStage::Water(w) => Some(og_generation::terrain_water(w)),
            _ => None,
        });
    let at = snapshots.iter().position(|(name, ..)| name == "water");
    let (Some(water), Some(at)) = (water, at.and_then(|n| n.checked_sub(1))) else {
        return Ok((vec![], vec![]));
    };
    let half = field.size.map(|s| 0.5 * s);
    let courses: Vec<[f32; 3]> = (field.water.iter().flat_map(|w| &w.rivers))
        .map(|p| [p.x + half[0], p.z + half[1], p.width])
        .collect();
    let sea = generate.and_then(|d| d.sea);
    let (cols, rows) = (field.columns as usize, field.rows as usize);
    let heights = &snapshots[at].2;
    let place = |[x, z]: [f32; 2]| json!([milli(x as f64), milli(z as f64)]);
    let fed = og_worldgen::terrain::fed_falls(heights, cols, rows, g.cell, sea, &water)?
        .iter()
        .map(|f| {
            json!({
                "lip": place(f.lip),
                "head": place(f.head),
                "from": if f.edge { "edge" } else { "spring" },
                "added": milli(f.added as f64),
            })
        })
        .collect();
    let dry =
        og_worldgen::terrain::dry_ledges(heights, cols, rows, g.cell, sea, water.source, &courses)
            .iter()
            .map(|l| {
                json!({
                    "at": [milli((l.at[0] - half[0]) as f64), milli((l.at[1] - half[1]) as f64)],
                    "drop": milli(l.drop as f64),
                    "drains": l.drains.round(),
                    "source": water.source,
                })
            })
            .collect();
    Ok((fed, dry))
}

/// Each road its roads stages laid: its length, the least and most of its
/// width and of its deepest hollow (`ruts`), how low and wet and how rocky it
/// lies on the whole (0 to 1), its steepest ten metres, its height every 25 m along (`profile`) and where it crosses water, with the
/// river there. `flow` counts the samples draining to it, the
/// measure `RoadsDesc.ford` and `deep` choose a ford or a bridge by.
fn roads(
    field: &Field,
    generate: Option<&og_api::wire::TerrainDesc>,
    g: &Grid,
) -> Result<Vec<Value>, String> {
    let Some(settled) = &field.settled else {
        return Ok(vec![]);
    };
    // A river carries `width` x `depth` x 2/3 m³/s at `source` (a parabolic
    // channel at 1 m/s), and in proportion to the ground draining to it.
    let samples_per_flow = generate
        .iter()
        .flat_map(|d| &d.stages)
        .rev()
        .find_map(|s| match s {
            og_api::wire::TerrainStage::Water(w) => Some(
                w.source / (g.cell[0] * g.cell[1]) / (w.width * w.depth * (2.0 / 3.0)).max(1e-6),
            ),
            _ => None,
        });
    let rivers = field.water.as_ref().map_or(&[][..], |w| &w.rivers);
    let crossing = |kind: &str, road: &og_api::wire::TerrainRoad, range: &glam::Vec2| {
        let middle = (range.x + range.y) * 0.5;
        let k = road.distances.partition_point(|d| *d < middle);
        let at = road.stations[k.min(road.stations.len() - 1)];
        let mut out = json!({
            "kind": kind,
            "from": milli(range.x as f64),
            "to": milli(range.y as f64),
            "x": milli(at.x as f64),
            "z": milli(at.z as f64),
        });
        let near = |r: &TerrainRiverRow| (r.x - at.x).hypot(r.z - at.z);
        if let Some(r) = rivers.iter().min_by(|a, b| near(a).total_cmp(&near(b)))
            && near(r) <= (range.y - range.x) + r.width
        {
            out["width"] = milli(r.width as f64);
            out["depth"] = milli(r.depth as f64);
            out["flow"] = json!(samples_per_flow.map(|s| (s * r.flow).round()));
        }
        out
    };
    (settled.roads.iter())
        .map(|road| {
            let mut crossings: Vec<Value> = (road.fords.iter().map(|r| ("ford", r)))
                .chain(road.bridges.iter().map(|r| ("bridge", r)))
                .map(|(kind, r)| crossing(kind, road, r))
                .collect();
            crossings.sort_by(|a, b| {
                a["from"]
                    .as_f64()
                    .partial_cmp(&b["from"].as_f64())
                    .expect("finite")
            });
            let length = road.distances.last().copied().unwrap_or(0.0);
            let last = road.stations.len() - 1;
            let at = |d: f32| road.distances.partition_point(|x| *x < d).min(last);
            let rise = |a: usize, b: usize| {
                let run = (road.distances[b] - road.distances[a]).max(1e-6);
                (road.stations[b].y - road.stations[a].y) / run
            };
            let (from, to) = (0..=last)
                .map(|a| (a, at(road.distances[a] + 10.0)))
                .max_by(|x, y| rise(x.0, x.1).abs().total_cmp(&rise(y.0, y.1).abs()))
                .expect("a road has stations");
            let profile: Vec<Value> = (0..=(length / 25.0) as usize)
                .map(|k| json!(milli(road.stations[at(k as f32 * 25.0)].y as f64)))
                .collect();
            // How its section changes along it, off its bridges.
            let laid = crate::cook::formats::scene::roads::line(road, [0.0; 2])?;
            let bridged = |d: f64| laid.bridges.iter().any(|b| d >= b[0] && d <= b[1]);
            let (mut width, mut wear) = ([f64::MAX, f64::MIN], [f64::MAX, f64::MIN]);
            for d in (0..=length as usize)
                .map(|d| d as f64)
                .filter(|&d| !bridged(d))
            {
                let [left, right] = laid.reach(d);
                let tops = (0..=((left + right) * 10.0) as usize)
                    .map(|k| laid.top(d, k as f64 * 0.1 - left))
                    .collect::<Vec<_>>();
                // The deepest hollow under the lower of the crests beside it.
                let mut crests = tops.clone();
                for k in (1..tops.len()).rev() {
                    crests[k - 1] = crests[k - 1].max(crests[k]);
                }
                let (mut crest, mut deep) = (f64::MIN, 0.0f64);
                for (top, after) in tops.iter().zip(&crests) {
                    crest = crest.max(*top);
                    deep = deep.max(crest.min(*after) - top);
                }
                width = [width[0].min(left + right), width[1].max(left + right)];
                wear = [wear[0].min(deep), wear[1].max(deep)];
            }
            let share = |i: usize| {
                let n = road.lies.len().max(1) as f64;
                milli(
                    road.lies
                        .iter()
                        .map(|l| l.to_array()[i] as f64)
                        .sum::<f64>()
                        / n,
                )
            };
            let range = |r: [f64; 2]| json!((r[0] <= r[1]).then(|| r.map(milli)));
            Ok(json!({
                "length": milli(length as f64),
                "width": range(width),
                "ruts": range(wear),
                "low": share(0),
                "rock": share(1),
                "steepest": {
                    "grade": milli(rise(from, to) as f64),
                    "from": milli(road.distances[from] as f64),
                    "x": milli(road.stations[from].x as f64),
                    "z": milli(road.stations[from].z as f64),
                },
                "profile": profile,
                "crossings": crossings,
            }))
        })
        .collect()
}

/// Metres of road in a row of its image, metres of ground past its section
/// either side, and pixels a metre.
const ROAD_ROW: u32 = 200;
const ROAD_BESIDE: f64 = 3.0;
const ROAD_SCALE: u32 = 8;

/// `road` straightened, its start top left and its right side down, a row
/// every [`ROAD_ROW`] metres: the ground's layers, lit across it from the
/// left by the slopes of its own top; its bridges grey.
fn road_image(
    g: &Grid,
    road: &og_api::wire::TerrainRoad,
    shares: &[Vec<f32>],
    colors: &[[f32; 3]],
) -> Result<RgbaImage, String> {
    let half = [0, 1].map(|a| g.cell[a] as f64 * ([g.columns, g.rows][a] - 1) as f64 * 0.5);
    let laid = crate::cook::formats::scene::roads::line(road, half)?;
    let (length, side) = (laid.line.length(), laid.section.half() + ROAD_BESIDE);
    let scale = f64::from(ROAD_SCALE);
    let tall = (2.0 * side * scale).ceil() as u32;
    let gap = ROAD_SCALE;
    let rows = (length / f64::from(ROAD_ROW)).ceil().max(1.0) as u32;
    let wide = (length.min(f64::from(ROAD_ROW)) * scale).ceil() as u32;
    // The layers' colour at a place on the lattice.
    let ground = |x: f64, z: f64| {
        let (x, z) = (x / g.cell[0] as f64, z / g.cell[1] as f64);
        let (x, z) = (
            x.clamp(0.0, (g.columns - 1) as f64),
            z.clamp(0.0, (g.rows - 1) as f64),
        );
        let (c, r) = (
            (x as usize).min(g.columns - 2),
            (z as usize).min(g.rows - 2),
        );
        let (u, v) = ((x - c as f64) as f32, (z - r as f64) as f32);
        let mut out = if colors.is_empty() {
            [0.3f32; 3]
        } else {
            [0.0; 3]
        };
        for (share, color) in shares.iter().zip(colors) {
            let at = |c: usize, r: usize| share[r * g.columns + c];
            let near = at(c, r) * (1.0 - u) + at(c + 1, r) * u;
            let far = at(c, r + 1) * (1.0 - u) + at(c + 1, r + 1) * u;
            for (o, &c) in out.iter_mut().zip(color) {
                *o += (near * (1.0 - v) + far * v) * srgb(c);
            }
        }
        out
    };
    Ok(RgbaImage::from_fn(
        wide,
        rows * (tall + gap) - gap,
        |px, py| {
            let (row, y) = (py / (tall + gap), py % (tall + gap));
            let d = (f64::from(px) + 0.5) / scale + f64::from(row * ROAD_ROW);
            if y >= tall || d > length {
                return Rgba([255; 4]);
            }
            let across = (f64::from(y) + 0.5) / scale - side;
            let s = laid.line.at(d);
            let [rx, rz] = s.right();
            let mut c = ground(s.at[0] + rx * across, s.at[2] + rz * across);
            let light = if laid.bridges.iter().any(|b| d >= b[0] && d <= b[1]) {
                c = [0.35; 3];
                1.0
            } else {
                let e = 0.5 / scale;
                let slope = (laid.top(d, across + e) - laid.top(d, across - e)) / (2.0 * e);
                (0.8 + 2.5 * slope).clamp(0.15, 1.6)
            };
            let [r, g, b] = c.map(|v| to8(v * light as f32));
            Rgba([r, g, b, 255])
        },
    ))
}

/// A terrain's sample grid: columns, rows and metres between samples.
struct Grid {
    columns: usize,
    rows: usize,
    cell: [f32; 2],
    size: [f32; 2],
}

impl Grid {
    fn new(columns: usize, rows: usize, size: [f32; 2]) -> Grid {
        Grid {
            columns,
            rows,
            size,
            cell: [
                size[0] / (columns.max(2) - 1) as f32,
                size[1] / (rows.max(2) - 1) as f32,
            ],
        }
    }

    fn of(f: &Field) -> Grid {
        Grid::new(f.columns as usize, f.rows as usize, f.size)
    }

    fn n(&self) -> usize {
        self.columns * self.rows
    }

    /// The height gradient at sample `i` (central differences, one-sided
    /// at the edges), metres per metre along x and z.
    fn gradient(&self, h: &[f32], i: usize) -> (f32, f32) {
        let (c, r) = (i % self.columns, i / self.columns);
        let (c0, c1) = (c.saturating_sub(1), (c + 1).min(self.columns - 1));
        let (r0, r1) = (r.saturating_sub(1), (r + 1).min(self.rows - 1));
        let at = |c: usize, r: usize| h[r * self.columns + c];
        let dx = (at(c1, r) - at(c0, r)) / ((c1 - c0).max(1) as f32 * self.cell[0]);
        let dz = (at(c, r1) - at(c, r0)) / ((r1 - r0).max(1) as f32 * self.cell[1]);
        (dx, dz)
    }

    /// Degrees from flat at sample `i`.
    fn slope(&self, h: &[f32], i: usize) -> f32 {
        let (dx, dz) = self.gradient(h, i);
        (dx * dx + dz * dz).sqrt().atan().to_degrees()
    }

    /// Lambert shade at sample `i` under a sun from the north-west (-x,
    /// -z, the image's top left) 45° up: 0 facing away, 1 facing it.
    fn shade(&self, h: &[f32], i: usize) -> f32 {
        let (dx, dz) = self.gradient(h, i);
        let n = glam::Vec3::new(-dx, 1.0, -dz).normalize();
        let sun = glam::Vec3::new(-0.5, std::f32::consts::FRAC_1_SQRT_2, -0.5);
        n.dot(sun).max(0.0)
    }

    /// An image of one pixel per sample.
    fn paint(&self, mut f: impl FnMut(usize) -> Rgba<u8>) -> RgbaImage {
        RgbaImage::from_fn(self.columns as u32, self.rows as u32, |x, y| {
            f(y as usize * self.columns + x as usize)
        })
    }

    /// `img` scaled to the preview's size (see [`SHORTEST_SIDE`]).
    fn fit(&self, img: &RgbaImage) -> RgbaImage {
        let longer = img.width().max(img.height());
        let (w, h) = if longer < SHORTEST_SIDE {
            let k = SHORTEST_SIDE.div_ceil(longer);
            (img.width() * k, img.height() * k)
        } else if longer > LONGEST_SIDE {
            let s = LONGEST_SIDE as f64 / longer as f64;
            (
                ((img.width() as f64 * s).round() as u32).max(1),
                ((img.height() as f64 * s).round() as u32).max(1),
            )
        } else {
            return img.clone();
        };
        imageops::resize(img, w, h, imageops::FilterType::Triangle)
    }
}

fn milli(v: f64) -> Value {
    json!((v * 1000.0).round() / 1000.0)
}

fn round1(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}

fn range(h: &[f32]) -> (f32, f32) {
    h.iter()
        .fold((f32::MAX, f32::MIN), |(a, b), &x| (a.min(x), b.max(x)))
}

/// A stage's heights in figures: range, mean, volume above 0 m (each
/// sample standing for one cell), and its slopes (mean, median, 90th
/// percentile, steepest, shares flat and steep).
fn stats(g: &Grid, h: &[f32]) -> Value {
    let (lo, hi) = range(h);
    let sum: f64 = h.iter().map(|&v| v as f64).sum();
    let mean = sum / h.len().max(1) as f64;
    // Slopes in half-degree bins, for the percentiles.
    let mut bins = [0u64; 181];
    let (mut total, mut max, mut flat, mut steep) = (0.0f64, 0.0f32, 0u64, 0u64);
    for i in 0..h.len() {
        let s = g.slope(h, i);
        bins[((s * 2.0) as usize).min(180)] += 1;
        total += s as f64;
        max = max.max(s);
        flat += u64::from(s < FLAT);
        steep += u64::from(s > STEEP);
    }
    let n = h.len().max(1) as f64;
    let percentile = |p: f64| {
        let target = (p * n).ceil() as u64;
        let mut seen = 0;
        for (b, c) in bins.iter().enumerate() {
            seen += c;
            if seen >= target {
                return b as f64 / 2.0;
            }
        }
        90.0
    };
    json!({
        "height": { "min": milli(lo as f64), "max": milli(hi as f64), "mean": milli(mean) },
        "volume": milli(sum * (g.cell[0] * g.cell[1]) as f64),
        "slope": {
            "mean": milli(total / n),
            "p50": percentile(0.5),
            "p90": percentile(0.9),
            "max": milli(max as f64),
            "flat": milli(flat as f64 / n),
            "steep": milli(steep as f64 / n),
        },
    })
}

/// What a stage changed: net metres per sample (its volume change over
/// the area), mean and largest change, and the volume change in m³.
fn change(g: &Grid, before: &[f32], after: &[f32]) -> Value {
    let (mut net, mut abs, mut max) = (0.0f64, 0.0f64, 0.0f32);
    for (a, b) in before.iter().zip(after) {
        let d = b - a;
        net += d as f64;
        abs += d.abs() as f64;
        max = max.max(d.abs());
    }
    let n = after.len().max(1) as f64;
    json!({
        "net": milli(net / n),
        "meanAbs": milli(abs / n),
        "maxAbs": milli(max as f64),
        "volume": milli(net * (g.cell[0] * g.cell[1]) as f64),
    })
}

/// A stage's change: lowered blue, raised red, white unchanged, over the
/// largest change (returned, metres).
fn delta(g: &Grid, before: &[f32], after: &[f32]) -> (RgbaImage, f32) {
    let scale = before
        .iter()
        .zip(after)
        .fold(0.0f32, |m, (a, b)| m.max((b - a).abs()))
        .max(1e-6);
    let img = g.paint(|i| {
        let t = ((after[i] - before[i]) / scale).clamp(-1.0, 1.0);
        let (r, gr, b) = if t < 0.0 {
            (1.0 + t, 1.0 + t * 0.6, 1.0)
        } else {
            (1.0, 1.0 - t * 0.7, 1.0 - t)
        };
        Rgba([to8(r), to8(gr), to8(b), 255])
    });
    (img, scale)
}

fn to8(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn grey(v: f32) -> Rgba<u8> {
    let g = to8(v);
    Rgba([g, g, g, 255])
}

/// Linear to sRGB-encoded (the layer colours are linear).
fn srgb(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

type Ramp = [(f32, [u8; 3])];

/// Slope: green flat, yellow, orange, red, purple steep.
const SLOPE: [(f32, [u8; 3]); 5] = [
    (0.0, [38, 110, 60]),
    (0.25, [205, 200, 80]),
    (0.5, [225, 135, 50]),
    (0.75, [185, 45, 40]),
    (1.0, [95, 20, 70]),
];
/// Land, low to high: green, khaki, brown, grey, white.
const LAND: [(f32, [u8; 3]); 5] = [
    (0.0, [45, 120, 75]),
    (0.3, [150, 175, 95]),
    (0.55, [200, 175, 120]),
    (0.8, [145, 110, 85]),
    (1.0, [245, 245, 245]),
];
/// Sea, deep to shallow.
const SEA: [(f32, [u8; 3]); 2] = [(0.0, [20, 40, 95]), (1.0, [90, 160, 205])];

fn ramp(stops: &Ramp, t: f32) -> Rgba<u8> {
    let t = t.clamp(0.0, 1.0);
    let k = stops
        .windows(2)
        .position(|w| t <= w[1].0)
        .unwrap_or(stops.len() - 2);
    let ((a, ca), (b, cb)) = (stops[k], stops[k + 1]);
    let f = ((t - a) / (b - a).max(1e-6)).clamp(0.0, 1.0);
    let c = |i: usize| (ca[i] as f32 + (cb[i] as f32 - ca[i] as f32) * f).round() as u8;
    Rgba([c(0), c(1), c(2), 255])
}

/// The step between contours: 1, 2 or 5 × 10ⁿ metres, about ten over `span`.
fn contour_step(span: f32) -> f32 {
    let raw = (span / 10.0).max(1e-3);
    let p = 10f32.powf(raw.log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|m| m * p)
        .find(|s| *s >= raw)
        .unwrap_or(10.0 * p)
}

/// Height tinted low to high (below `sea`, blue by depth), shaded by the
/// hillshade, with a dark contour every [`contour_step`] metres.
fn height_image(g: &Grid, h: &[f32], sea: Option<f32>) -> RgbaImage {
    let (lo, hi) = range(h);
    let floor = sea.map_or(lo, |s| s.max(lo));
    let step = contour_step(hi - lo);
    let band = |v: f32| (v / step).floor() as i64;
    g.paint(|i| {
        let v = h[i];
        let mut c = match sea {
            Some(s) if v <= s => ramp(&SEA, (v - lo) / (s - lo).max(1e-6)),
            _ => ramp(&LAND, (v - floor) / (hi - floor).max(1e-6)),
        };
        let k = 0.55 + 0.45 * g.shade(h, i);
        let (col, row) = (i % g.columns, i / g.columns);
        let line = (col + 1 < g.columns && band(h[i + 1]) != band(v))
            || (row + 1 < g.rows && band(h[i + g.columns]) != band(v));
        let k = if line { k * 0.45 } else { k };
        for ch in &mut c.0[..3] {
            *ch = (*ch as f32 * k).round() as u8;
        }
        c
    })
}

/// Each layer's share of the ground at each sample, as the renderer
/// blends them (`grass_layer_share` in terrain_grass_far.wgsl): its control
/// weight (1 without a control map) times its slope and altitude bands,
/// over all layers'; layer 0 where none shows.
fn layer_shares(g: &Grid, f: &Field, doc: &terrain::TerrainDoc) -> Vec<Vec<f32>> {
    let count = doc.layers.len();
    let mut out = vec![vec![0.0f32; g.n()]; count];
    let band = |x: f32, [lo, hi]: [f32; 2], fade: f32| {
        let f = fade.max(1e-4);
        let s = |e0: f32, e1: f32, x: f32| {
            let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        s(lo - f, lo, x) * (1.0 - s(hi, hi + f, x))
    };
    let control = |l: usize, i: usize| -> f32 {
        let Some(c) = &f.control else { return 1.0 };
        if l / 4 >= c.pages() as usize {
            return 0.0;
        }
        let (col, row) = (i % g.columns, i / g.columns);
        let x = (col * c.width as usize / g.columns).min(c.width as usize - 1);
        let y = (row * c.height as usize / g.rows).min(c.height as usize - 1);
        let page = c.width as usize * c.height as usize * 4;
        c.rgba[(l / 4) * page + (y * c.width as usize + x) * 4 + l % 4] as f32 / 255.0
    };
    let mut w = vec![0.0f32; count];
    for i in 0..g.n() {
        let (slope, alt) = (g.slope(&f.heights, i), f.heights[i]);
        for (l, (_, _, layer)) in doc.layers.iter().enumerate() {
            w[l] = control(l, i)
                * band(slope, layer.slope, layer.slope_fade)
                * band(alt, layer.altitude, layer.altitude_fade);
        }
        let sum: f32 = w.iter().sum();
        for l in 0..count {
            out[l][i] = if sum < 1e-4 {
                f32::from(l == 0)
            } else {
                w[l] / sum
            };
        }
    }
    out
}

/// A scatter projected onto the previewed terrain: its points' places.
struct Scatter {
    id: String,
    target: String,
    /// Terrain-space xz of the points on the terrain.
    points: Vec<[f32; 2]>,
    outside: usize,
    holes: usize,
    /// Its GPU layers, placed at run time: the copies they are expected to
    /// place by their density maps.
    gpu: Vec<crate::cook::formats::scene::GpuLayer>,
}

/// GPU layer `l`'s expected copies at each of its map's samples over a
/// terrain of `size` metres: map / 255 · density · the sample's area.
fn expected(
    l: &crate::cook::formats::scene::GpuLayer,
    size: [f32; 2],
) -> impl Iterator<Item = ([f32; 2], f64)> + '_ {
    let (c, r) = (l.columns as usize, l.rows as usize);
    let cell = [
        f64::from(size[0]) / (c - 1).max(1) as f64,
        f64::from(size[1]) / (r - 1).max(1) as f64,
    ];
    // Edge samples own half a cell, corners a quarter.
    let w = |i: usize, n: usize| if i == 0 || i + 1 == n { 0.5 } else { 1.0 };
    l.map
        .iter()
        .enumerate()
        .filter(|(_, m)| **m > 0)
        .map(move |(i, m)| {
            let (x, z) = (i % c, i / c);
            let at = [
                x as f32 / (c - 1).max(1) as f32,
                z as f32 / (r - 1).max(1) as f32,
            ];
            let n = f64::from(*m) / 255.0
                * f64::from(l.density)
                * cell[0]
                * cell[1]
                * w(x, c)
                * w(z, r);
            (at, n)
        })
}

impl Scatter {
    fn report(&self, g: &Grid) -> Value {
        let area = (g.size[0] * g.size[1]) as f64 / 10_000.0;
        let gpu: Vec<Value> = self
            .gpu
            .iter()
            .map(|l| {
                let copies: f64 = expected(l, g.size).map(|(_, n)| n).sum();
                json!({
                    "layer": l.index,
                    "kind": l.kind,
                    "copies": copies.round(),
                    "perHectare": milli(copies / area.max(1e-9)),
                })
            })
            .collect();
        json!({
            "scatter": self.id,
            "target": self.target,
            "points": self.points.len(),
            "outside": self.outside,
            "inHoles": self.holes,
            "perHectare": milli(self.points.len() as f64 / area.max(1e-9)),
            "gpu": gpu,
        })
    }
}

/// The scatters of `made` that project onto `terrain`, their points
/// placed as the cook places them.
fn scatters(made: &crate::cook::Authored, terrain: &str) -> Result<Vec<Scatter>, String> {
    use crate::cook::source_schemas::procedural::ScatterTarget;
    let mut out = Vec::new();
    for s in &made.sources {
        if made
            .content
            .nodes
            .get(&s.rel)
            .is_none_or(|n| n.entry.factory != "scatter")
            || s.error.is_some()
        {
            continue;
        }
        let input: ScatterInput = s.input()?;
        let Some(project) = &input.project else {
            continue;
        };
        if made.content.outputs[&project.id].asset != terrain {
            continue;
        }
        let target = input
            .kinds
            .iter()
            .map(|k| match &k.target {
                ScatterTarget::Model { asset } | ScatterTarget::Prefab { asset } => {
                    asset.id.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(", ");
        let placed = crate::cook::formats::scene::placement(s, &made.content)?;
        let scatter = Scatter {
            id: s.rel.clone(),
            target,
            points: placed
                .set
                .instances
                .iter()
                .map(|i| [i.position[0], i.position[2]])
                .chain(placed.entities.iter().map(|e| [e.1.x, e.1.z]))
                .collect(),
            outside: placed.outside.len(),
            holes: placed.holes.len(),
            gpu: placed.gpu,
        };
        out.push(scatter);
    }
    Ok(out)
}

/// The scatters' copies per square metre (their points and their GPU
/// layers' expected copies) in bins of about 1/64 of the terrain's longer
/// side, heat over the hillshade in grey; its ramp runs to the densest bin.
fn scatter_image(g: &Grid, field: &Field, scatters: &[Scatter]) -> RgbaImage {
    let bin = (g.columns.max(g.rows) / 64).max(1);
    let (bx, bz) = (g.columns.div_ceil(bin), g.rows.div_ceil(bin));
    let mut counts = vec![0f64; bx * bz];
    let mut add = |u: f32, v: f32, n: f64| {
        let c = (u * (g.columns - 1) as f32).round() as usize;
        let r = (v * (g.rows - 1) as f32).round() as usize;
        let (c, r) = (c.min(g.columns - 1) / bin, r.min(g.rows - 1) / bin);
        counts[r * bx + c] += n;
    };
    for s in scatters {
        for p in &s.points {
            add(p[0] / g.size[0] + 0.5, p[1] / g.size[1] + 0.5, 1.0);
        }
        for (at, n) in s.gpu.iter().flat_map(|l| expected(l, g.size)) {
            add(at[0], at[1], n);
        }
    }
    let most = counts.iter().copied().fold(0.0, f64::max).max(1.0) as f32;
    let heat = [
        (0.0, [255, 255, 255]),
        (0.33, [250, 220, 60]),
        (0.66, [235, 110, 30]),
        (1.0, [160, 20, 30]),
    ];
    g.paint(|i| {
        let (c, r) = (i % g.columns / bin, i / g.columns / bin);
        let t = counts[r * bx + c] as f32 / most;
        let base = 0.35 + 0.5 * g.shade(&field.heights, i);
        if t <= 0.0 {
            return grey(base);
        }
        let h = ramp(&heat, t);
        let a = 0.35 + 0.65 * t;
        let mix = |ch: u8| to8(base * (1.0 - a) + ch as f32 / 255.0 * a);
        Rgba([mix(h.0[0]), mix(h.0[1]), mix(h.0[2]), 255])
    })
}

/// One copy a scatter places, in its terrain's (or area's) frame about the
/// centre.
pub struct Copy {
    pub kind: u16,
    pub position: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: f32,
    pub tags: u32,
}

/// A scatter's copies as the cook places them, and the largest radius of
/// each kind's layers (index by kind; 0 for a kind no layer places):
/// `og set --pin-at` or `og set --pin-area` turns them into pin edits.
pub fn scatter_copies(root: &Path, id: &str) -> Result<(Vec<Copy>, Vec<f32>), String> {
    let project = Project::open(root).map_err(|e| e.to_string())?;
    let entries =
        crate::cook::source_index::Index::open(root, &project).map_err(|e| e.to_string())?;
    let entry = entries
        .entries
        .get(id)
        .ok_or_else(|| format!("{id}: no such content entry"))?;
    if entry.factory != "scatter" {
        return Err(format!(
            "{id} is a file.{}, not a file.scatter",
            entry.factory
        ));
    }
    let options = CookOptions {
        roots: Some(vec![id.to_owned()]),
        progress: false,
        ..CookOptions::default()
    };
    let cook_index = index::Index::open(root, &options);
    let mut laps = Laps::new(Instant::now(), false);
    let made = authored(root, &options, &cook_index, None, &mut laps).map_err(|e| e.to_string())?;
    let s = made
        .sources
        .iter()
        .find(|s| s.rel == id)
        .ok_or_else(|| format!("{id}: not prepared"))?;
    if let Some(e) = &s.error {
        return Err(format!("{id}: {e}"));
    }
    let input: ScatterInput = s.input()?;
    let mut radius = vec![0.0f32; input.kinds.len()];
    for l in input.layers.iter().flatten().map(|l| &l.0) {
        if let Some(r) = radius.get_mut(l.kind as usize) {
            *r = r.max(l.radius).max(l.max_radius);
        }
    }
    let placed = crate::cook::formats::scene::placement(s, &made.content)?;
    // The given points come first in both lists; only the layers' copies
    // are placed (and so pinned).
    use crate::cook::source_schemas::procedural::ScatterRole;
    let (mut set_points, mut entity_points, mut at) = (0, 0, 0);
    for g in input.points.iter().flatten() {
        let entity = input
            .kinds
            .get(g.kind as usize)
            .is_some_and(|k| k.role == Some(ScatterRole::Entity));
        for _ in 0..g.positions.len() / 3 {
            if !placed.outside.contains(&at) && !placed.holes.contains(&at) {
                if entity {
                    entity_points += 1;
                } else {
                    set_points += 1;
                }
            }
            at += 1;
        }
    }
    let mut copies: Vec<Copy> = placed.set.instances[set_points..]
        .iter()
        .map(|i| Copy {
            kind: i.kind,
            position: i.position,
            rotation: i.rotation().to_array(),
            scale: i.scale().x,
            tags: i.tags,
        })
        .collect();
    copies.extend(
        placed.entities[entity_points..]
            .iter()
            .map(|(k, p, q, s)| Copy {
                kind: *k as u16,
                position: p.to_array(),
                rotation: q.to_array(),
                scale: s.x,
                tags: 0,
            }),
    );
    Ok((copies, radius))
}
