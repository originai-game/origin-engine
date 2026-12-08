use super::{ArgSpec, CommandSpec, OptionSpec, ValueType, docs};
use serde_json::{Map, Value, json};

#[cfg(test)]
fn object_schema(properties: Value) -> Value {
    json!({"type":"object","properties":properties,"additionalProperties":true})
}

#[cfg(test)]
fn array_schema(items: Value) -> Value {
    json!({"type":"array","items":items})
}

#[cfg(test)]
fn nullable_schema(schema: Value) -> Value {
    json!({"anyOf":[schema,{"type":"null"}]})
}

impl CommandSpec {
    pub fn name(&self) -> String {
        self.path.replace(' ', "_")
    }
    #[cfg(test)]
    pub fn output_schema(&self) -> Value {
        let s = json!({"type":"string"});
        let n = json!({"type":"number"});
        let i = json!({"type":"integer"});
        let b = json!({"type":"boolean"});
        let strings = array_schema(s.clone());
        let numbers = array_schema(n.clone());
        let record = json!({"type":"object"});
        let records = array_schema(record.clone());
        let written = object_schema(json!({"path":s,"bytes":i}));
        let diagnostic = object_schema(json!({
            "file":nullable_schema(s.clone()),"line":nullable_schema(i.clone()),
            "col":nullable_schema(i.clone()),"code":{"oneOf":[i,s]},"message":s
        }));
        let entry = object_schema(json!({
            "kind":s,"name":s,"summary":s,"page":s,"text":s,"data":{},
            "members":s,"score":n,"bm25":nullable_schema(n.clone()),"cosine":n
        }));
        let measure = object_schema(json!({
            "triangles":i,"vertices":i,"size":numbers,"bounds":record,
            "area":n,"volume":n
        }));
        let material = object_schema(json!({
            "name":s,"color_space":s,"color":numbers,"opacity":n,
            "metalness":n,"roughness":n,"emissive":numbers,
            "double_sided":b,"maps":records,"defaults":strings,"dropped":strings
        }));
        let imported = object_schema(json!({
            "format":s,"parts":array_schema(object_schema(json!({
                "name":s,"material":s,"triangles":i,"vertices":i,"uvs":b,
                "colors":b,"look":material
            }))),"triangles":i,"skinned":b,"clips":records,"images":records,"skipped":strings
        }));
        let repair = object_schema(json!({
            "welded":i,"degenerate":i,"duplicates":i,"floaters":i,
            "holes_filled":i,"holes_left":i,"flipped":i,
            "non_manifold":nullable_schema(record.clone()),
            "thickened":nullable_schema(record.clone()),"fused":nullable_schema(record.clone())
        }));
        let decimate = object_schema(json!({
            "triangles_before":i,"triangles":i,"target":i,"error":n,
            "folds_refused":i,"uv_islands":i,"uv_charts":i,
            "blocked":object_schema(json!({"fixed":i,"error":i,"link":i,"turn":i,"uv":i,"fold":i,"not_retried":i}))
        }));
        let unwrap = object_schema(json!({"charts":i,"scale":n}));
        // Success payloads are operation-specific. Only `ok` is unconditional:
        // any operation can instead terminate with a transport/usage error.
        // Open records below represent authored or host-dependent data, not an
        // invented closed schema for values the owning subsystem may extend.
        let properties = match self.path {
            "create" => json!({"dir":s,"name":s,"id":s,"files":strings,"choices":record}),
            path if path.starts_with("add ") || path == "set" || path == "mv" || path == "rm" => {
                let mut properties = json!({
                    "kind":s,"ids":strings,"files":strings,"wired":strings,"cooked":b,
                    "code":s,"referencedBy":strings,"findings":records
                });
                match path {
                    "add asset" => {
                        // Texture/video dimensions are pixels; model dimensions
                        // are metres. Empty flipbooks report null facts.
                        let mut asset = object_schema(json!({
                            "id":s,"kind":s,
                            "dimensions":nullable_schema(json!({"type":"array","items":n,"minItems":2,"maxItems":3})),
                            "faces":i,"duration":nullable_schema(n.clone()),
                            "frames":nullable_schema(i.clone())
                        }));
                        asset["required"] = json!(["id", "kind"]);
                        properties["assets"] = array_schema(asset);
                    }
                    "rm" => {
                        properties["validated"] = b.clone();
                        properties["diagnostics"] = array_schema(diagnostic.clone());
                    }
                    _ => {}
                }
                properties
            }
            "check" => json!({
                "event":s,"uncheckedCount":i,"tool":s,"version":nullable_schema(s.clone()),
                "config":s,"ms":n,"diagnostics":array_schema(diagnostic),
                "findings":array_schema(object_schema(json!({"severity":s,"code":s,"message":s,"file":s,"line":i})))
            }),
            "doctor" => json!({
                "og":s,"repository":nullable_schema(s.clone()),"problems":i,"uncheckedCount":i,
                "checks":array_schema(object_schema(json!({"status":s,"name":s,"detail":s,"fix":s}))),
                "engine":nullable_schema(object_schema(json!({"version":s,"path":s}))),
                "pin":object_schema(json!({"pinned":nullable_schema(s.clone()),"installed":nullable_schema(s.clone()),"compatible":b})),
                "renderer":record
            }),
            "api list" => {
                let mut groups = Map::new();
                for kind in [
                    "module",
                    "fn",
                    "record",
                    "type",
                    "member",
                    "const",
                    "value",
                    "column",
                    "component",
                    "behavior",
                    "ui",
                    "file",
                    "control",
                    "layout",
                    "system",
                    "genre",
                    "look",
                    "theme",
                    "dimension",
                    "vfx",
                    "font",
                    "sfx",
                    "commands",
                    "creation",
                ] {
                    let group = if matches!(kind, "commands" | "creation" | "vfx" | "sfx") {
                        kind.into()
                    } else {
                        format!("{kind}s")
                    };
                    groups.insert(group, array_schema(entry.clone()));
                }
                Value::Object(groups)
            }
            "api find" | "api show" => json!({
                "query":s,"total":i,"entries":array_schema(entry)
            }),
            "brief" => json!({
                "kind":s,"subject":s,"style":nullable_schema(s.clone()),"medium":s,"prompt":s,"avoid":strings,"palette":records,
                "references":array_schema(object_schema(json!({"role":s,"path":s}))),"image":record,"model":record,"ui":record,
                "music":record,"mood":s,"genre":s,"premise":s,"direction":s,
                "cues":array_schema(object_schema(json!({"id":s,"role":s,"prompt":s,"bpm":n,"seconds":n,"loop":b,"stems":strings,"file":s}))),
                "sfx":array_schema(object_schema(json!({"id":s,"event":s,"prompt":s,"seconds":n,"bus":s,"variants":i,"preset":nullable_schema(s.clone()),"file":s}))),
                "presets":array_schema(object_schema(json!({"id":s,"preset":s,"seed":i,"pitch":n,"length":n,"volume":n,"file":s,"ts":s}))),
                "requests":array_schema(object_schema(json!({"material":s,"source":s,"tile":{},"requestHash":s,"brief":record})))
            }),
            "inspect project" => json!({
                "engine":s,"input":object_schema(json!({"name":s,"id":s,"entry":s,"look":{},"ui":record,"create":record})),
                "startup":object_schema(json!({"profile":s,"tick":i,"seed":i,"scene":s,"scenes":record,"look":s,"ui":record,"flow":record,"saveVersion":i})),
                "publish":record,"dependencies":strings
            }),
            "inspect assets" => json!({
                "assets":array_schema(object_schema(json!({"id":s,"source":s,"kind":s,"factory":s,"unused":b,"refs":strings,"by":strings,"perceptual":nullable_schema(s.clone())}))),
                "duplicates":array_schema(object_schema(json!({"left":s,"right":s,"exact":b,"distance":i}))),
                "cooked":b,"computed":array_schema(object_schema(json!({"source":s,"line":i,"prefix":s,"reason":s}))),"references":s
            }),
            "inspect prefab" => json!({
                "prefab":s,"scene":nullable_schema(s.clone()),"instance":nullable_schema(s.clone()),
                "tree":object_schema(json!({"name":s,"components":record,"children":records,"origins":records,"link":nullable_schema(record.clone())})),
                "orphans":array_schema(object_schema(json!({"source":s,"line":i,"instance":s,"node":i,"field":s})))
            }),
            "inspect vfx" => json!({
                "id":s,"kind":s,"duration":nullable_schema(n.clone()),"looping":nullable_schema(b.clone()),
                "sustain":nullable_schema(numbers.clone()),"elementCount":i,"eventCount":i,"paramCount":i,
                "particleSlotBudget":i,"cpuFallbackReasons":strings,"layered2dUnsupported":strings,
                "uiEffectUnsupported":strings,"colorSources":strings,"unusedParams":strings,
                "hookShaders":strings,"derivedInlineAssets":strings
            }),
            "inspect flow" => {
                json!({"flows":array_schema(object_schema(json!({"dialogue":s,"file":s,"declared":b,"nodes":records,"routes":records,"truncated":b,"unreached":strings,"unreachableNodes":strings,"cycles":records})))})
            }
            "inspect i18n" => json!({
                "keys":record,"uses":array_schema(object_schema(json!({"key":s,"args":strings,"source":s}))),
                "tables":array_schema(object_schema(json!({"id":s,"path":s,"locale":s,"base":b,"direction":s,"fallback":nullable_schema(s.clone()),"fonts":strings,"entries":record,"missing":strings}))),
                "errors":array_schema(object_schema(json!({"path":s,"error":s}))),"stories":i,"complete":b
            }),
            "inspect ui" | "preview ui" => json!({
                "cells":i,"findings":{"oneOf":[i,array_schema(record.clone())]},"measures":i,
                "frames":records,"report":s,"sheets":strings,"index":s,"film":s,"uncheckedCount":i
            }),
            "inspect art" => json!({
                "contract":nullable_schema(object_schema(json!({"look":s,"extends":strings,"sets":record,"palette":nullable_schema(record.clone()),"art":record,"style":nullable_schema(record.clone())}))),
                "message":s,"coverage":record,
                "assets":array_schema(object_schema(json!({"asset":s,"role":s,"optedOut":b,"measures":record,"checks":records,"notes":strings,"ok":b}))),
                "frames":records,"optOuts":array_schema(object_schema(json!({"asset":s,"why":s}))),"frameErrors":strings,
                "texelsPerPixel":nullable_schema(i.clone()),"densitySpread":nullable_schema(n.clone()),"summary":object_schema(json!({"assets":i,"offContract":i,"optOuts":i}))
            }),
            "inspect frame" => json!({
                "image":s,"size":numbers,"region":numbers,"against":nullable_schema(numbers.clone()),
                "metrics":object_schema(json!({
                    "contrast":object_schema(json!({"ratio":n,"ground":object_schema(json!({"luminance":n,"colour":s,"from":s})),"ink":object_schema(json!({"luminance":n,"colour":s,"side":s}))})),
                    "highpass":object_schema(json!({"energy":n,"sigma":n,"against":n,"ratio":nullable_schema(n.clone())})),
                    "mean":object_schema(json!({"rgb":numbers,"colour":s,"grey":n,"greyStdDev":n,"luminance":n})),
                    "ramp":object_schema(json!({"rows":i,"bands":array_schema(object_schema(json!({"y":numbers,"grey":n}))),"maxStep":nullable_schema(object_schema(json!({"step":n,"from":numbers,"to":numbers})))}))
                }))
            }),
            "inspect compare" => json!({
                "width":i,"height":i,"iou":n,"referencePixels":i,"renderPixels":i,"bothPixels":i,
                "deltaE00":object_schema(json!({"mean":n,"p95":n})),
                "regions":array_schema(object_schema(json!({"name":s,"pixels":i,"both":i,"iou":n,"deltaE00":object_schema(json!({"mean":n,"p95":n}))}))),
                "sheet":s,"flip":object_schema(json!({"ppd":n,"mean":n,"p50":n,"p95":n,"p99":n,"max":n,"heatMap":s,"regions":records}))
            }),
            "inspect model" => json!({
                "name":s,"parts":records,"whole":nullable_schema(measure.clone()),"axes":record,
                "size":numbers,"triangles":i,"vertices":i,"partCount":i,"colours":i,"materials":records,"look":record,
                "views":array_schema(object_schema(json!({"view":s,"iou":n,"iouOnePixel":n,"aspect":object_schema(json!({"model":nullable_schema(n.clone()),"image":nullable_schema(n.clone()),"ratio":nullable_schema(n.clone())})),"parts":records}))),
                "view":s,"iou":n,"iouOnePixel":n,"aspect":record,"byIou":records,"byAspect":records,"byColour":records,"byWidth":records
            }),
            "inspect sprite" => json!({
                "out":s,"format":s,"width":i,"height":i,"duration":n,"clampedDelays":i,"border":record,"keyed":nullable_schema(record.clone()),"alphaLevels":i,
                "frames":array_schema(object_schema(json!({"delay":n,"bounds":nullable_schema(numbers.clone()),"centroid":nullable_schema(numbers.clone()),"coverage":nullable_schema(n.clone()),"duplicateOf":nullable_schema(i.clone())}))),
                "seam":n,"stepMean":n,"stepMax":n,"fringe":record
            }),
            "inspect video" => json!({
                "sheet":s,"first":s,"last":s,"source":s,"media":record,"duration":n,"samples":records,"at":records,"cuts":records,"changes":records,"windows":records,"palette":record
            }),
            "preview style" => json!({"out":s,"index":s,"runs":records}),
            "preview vfx" => json!({"items":array_schema(object_schema(json!({
                "effect":s,"type":s,"sheet":s,"durationSeconds":n,"loop":b,"impactSeconds":nullable_schema(n.clone()),"shownSeconds":n,"frameSeconds":numbers,
                "bounds":nullable_schema(record.clone()),"core":nullable_schema(record.clone()),"draws":i,"peakParticles":i,"warnings":strings,"cost":nullable_schema(record.clone())
            })))}),
            "preview terrain" => {
                json!({"id":s,"images":strings,"out":s,"final":record,"stages":records})
            }
            "preview model" => json!({
                "images":array_schema(object_schema(json!({"output":written,"shows":record}))),"undrawn":array_schema(object_schema(json!({"part":s,"why":s}))),"views":records
            }),
            "process script" => json!({"key":s,"output":nullable_schema(s.clone()),"data":{}}),
            "process mesh" | "process repair" | "process decimate" | "process unwrap"
            | "process place" | "process collide" | "process rig" | "process program" => json!({
                "import":imported,"repair":repair,"decimate":nullable_schema(decimate.clone()),"unwrap":nullable_schema(unwrap.clone()),"place":record,
                "material":material,"textures":records,"measures":measure,"output":nullable_schema(written.clone()),
                "triangles_in":i,"levels":array_schema(object_schema(json!({"decimate":decimate,"output":nullable_schema(written.clone())}))),
                "units":s,"skeleton":object_schema(json!({"joints":records})),"fit":nullable_schema(record.clone()),"bind":record,"check":record,
                "name":s,"parts":records,"booleans":records,"bytes_before":i,"bytes_after":i,"file_before":i,"reordered":i,"views":i,"compressed":i,"quantized":nullable_schema(record.clone()),"settings":written,"collider":written
            }),
            "bake materials" => json!({
                "made":array_schema(object_schema(json!({"material":s,"width":i,"height":i,"density":numbers,"seamBefore":n,"seamAfter":n,"interior":n,"files":strings,"written":strings,"cached":b}))),"missing":strings
            }),
            "bake textures" => json!({
                "size":i,"views":records,"coverage":records,"output":object_schema(json!({"textures":array_schema(written.clone()),"model":nullable_schema(written.clone())}))
            }),
            "bake lightmaps" => {
                json!({"target":s,"project":s,"scene":nullable_schema(s.clone()),"samples":i,"bounces":i})
            }
            "bake probes" => json!({"target":s,"count":i,"out":s}),
            path if path.starts_with("bake projection ") => json!({
                "step":s,"seconds":n,"run":record,"points":i,"views":i,"view":nullable_schema(i.clone()),"unpaintedProbePixels":i,"texture":s,"glb":s,"coverage":n,
                "kind":s,"mode":s,"skip":b,"unknownFraction":n,"parts":{},"roofShare":n,"floorShare":n,"state":s,"edit":s,"castSeconds":n,"claySeconds":n,"seen":i,"written":i,"left":i,"projectSeconds":n
            }),
            "export model" => json!({
                "path":s,"format":s,"id":s,"lod":i,"levels":i,"primitives":i,"triangles":i,"materials":i,"textures":{"oneOf":[i,strings]},"bytes":i,
                "geometry":s,"meshes":strings,"not_written":strings,"atlas":record,"own_uvs":strings
            }),
            "export sfx" => json!({"preset":s,"path":s,"sampleRate":i,"bytes":i}),
            "serve" => json!({"event":s,"url":s,"port":i,"server":b,"auth":s}),
            "run" => json!({
                "entry":s,"ticks":i,"tick":i,"hash":s,"netHash":s,"entities":i,"facts":{},"advanceMs":n,
                "frames":object_schema(json!({"stepped":i,"rendered":i,"stepMedianMs":n,"stepP95Ms":n,"renderMedianMs":n,"renderP95Ms":n})),
                "timings":object_schema(json!({"frameMs":nullable_schema(object_schema(json!({"p50":n,"p95":n,"frames":i}))),"gpuPasses":nullable_schema(records.clone()),"missing":record})),
                "systems":array_schema(object_schema(json!({"name":s,"meanMs":n,"totalMs":n,"runs":i}))),
                "runtime":s,"tier":s,"renderer":s,"adapterError":nullable_schema(s.clone()),"gpuTimestamps":b,"quit":b,"unchecked":strings,"uncheckedCount":i,
                "audio":record,"outputs":strings,"warnings":strings,"expectations":record,"assertions":record,"forks":records,"restart":record
            }),
            // `og ui` serves its workbench through dev's web server and reports as it does.
            "dev" | "ui" => {
                json!({"event":s,"url":s,"build":i,"restarts":i,"check":record,"report":record,"tick":i,"rendered":b,"timings":record,"latencyMs":n})
            }
            "probe" => {
                json!({"jsonrpc":s,"id":{},"result":{},"value":{},"items":array_schema(json!({})),"code":i,"message":s,"data":{}})
            }
            "test" => json!({
                "event":s,"host":s,"jobs":i,"durationMs":i,"simAbiId":s,
                "summary":object_schema(json!({
                    "suites":i,"cases":i,"passed":i,"failed":i,"skipped":i,"uncheckedSuites":i,"uncheckedCount":i
                })),
                "suites":array_schema(object_schema(json!({
                    "file":s,"ok":b,"durationMs":i,"workerId":i,"cases":records
                }))),
                "shots":strings,
                "renderer":nullable_schema(s.clone()),"adapterError":nullable_schema(s.clone()),"adapterErrors":strings,
                "check":nullable_schema(object_schema(json!({"ok":b,"ms":n,"errors":i,"error":s}))),
                "capture":s,"frames":i,"ticks":i
            }),
            "explore" => json!({
                "kind":s,"engine":s,"entry":s,"seed":i,
                "budget":object_schema(json!({"ticks":i,"seconds":n,"memoryMb":n,"jobs":i,"horizon":i})),
                "used":object_schema(json!({"ticks":i,"searchMs":n,"totalMs":n,"iterations":i,"restores":i,"peakRssMb":n,"archiveMb":n,"stopped":strings})),
                "inputs":records,"cells":record,"coverage":record,"findings":records,"workers":records
            }),
            "replay record" => json!({"trace":s,"ticks":i,"hashes":i,"keyframes":i,"engine":s}),
            "replay compare" => json!({
                "same":b,"recorded":object_schema(json!({"engine":s,"ticks":i})),"replayed":object_schema(json!({"engine":s,"ticks":i})),
                "sourceChanged":b,"ticksCompared":i,"firstDivergentTick":nullable_schema(i.clone()),"keyframe":nullable_schema(record.clone()),"divergentKeyframes":records
            }),
            "render" => {
                json!({"event":s,"frames":i,"expected":i,"seconds":n,"framesPerSecond":n,"framesJson":s,"video":nullable_schema(s.clone()),"contactSheet":nullable_schema(s.clone()),"timeline":nullable_schema(s.clone()),"audio":nullable_schema(s.clone()),"ffmpeg":nullable_schema(s.clone()),"warnings":strings})
            }
            "cost" => {
                let timing = object_schema(
                    json!({"median":n,"min":n,"max":n,"runs":array_schema(object_schema(json!({"median":n,"frames":i,"load":nullable_schema(n.clone())}))),"load":nullable_schema(object_schema(json!({"min":n,"max":n})))}),
                );
                json!({"ticks":nullable_schema(numbers.clone()),"on":timing,"off":timing,"cost":object_schema(json!({"median":n,"min":n,"max":n}))})
            }
            "build" => {
                json!({"event":s,"out":s,"publish":b,"files":array_schema(object_schema(json!({"path":s,"bytes":i,"compressed":i}))),"total":object_schema(json!({"bytes":i,"compressed":i})),"probe":nullable_schema(object_schema(json!({"build":s,"members":strings}))),"manifest":record})
            }
            "upgrade" => {
                json!({"status":s,"project":s,"from":s,"to":s,"installed":s,"kind":s,"simulation":s,"versions":strings,"dryRun":b,"edited":strings,"codemods":records,"manual":records,"review":records,"reason":s})
            }
            "migrate three" => {
                json!({"event":s,"file":s,"out":nullable_schema(s.clone()),"rewritten":i,"removed":i,"manual":i,"items":array_schema(object_schema(json!({"line":i,"kind":s,"three":s,"og":s,"reference":s}))),"output":s})
            }
            "cook" => {
                json!({"event":s,"root":s,"n":i,"changed":strings,"assets":records,"errors":strings,"ms":n,"budgetMs":n,"withinBudget":b,"detectMs":n,"walkMs":n,"reportMs":n,"stages":array_schema(json!({"type":"array"})),"cooker":s,"budgets":record,"totals":object_schema(json!({"assets":i,"sourceBytes":i,"cookedBytes":i,"triangles":i,"gpuBytes":i,"flagged":i,"warned":i})),"flags":records,"conform":records})
            }
            "cache gc" => json!({"path":s,"max_bytes":i,"before":i,"after":i,"removed":i}),
            path if path.starts_with("session ") => {
                json!({"port":i,"warmed":b,"prepared":b,"running":b,"stopped":b,"session":nullable_schema(object_schema(json!({"pid":i,"port":i,"running":b,"ready":b,"stopping":b,"code":nullable_schema(i.clone())}))),"stderr":s,"hello":record,"log":s})
            }
            "world-server load" => {
                json!({"bots":i,"joined":i,"refused":i,"transport":s,"shaping":object_schema(json!({"latencyMs":n,"lossPercent":n})),"delivery":record,"area":n,"areas":i,"speed":n,"seconds":n,"downBytesPerSecond":record,"upBytesPerSecond":record,"inSight":record,"othersMax":i,"updatesPerSecond":n,"corrections":i,"errors":i,"early":i,"stale":i,"moved":i,"server":nullable_schema(record.clone()),"gate":nullable_schema(object_schema(json!({"pass":b,"failures":strings})))})
            }
            "world-server token" => json!({"aud":s,"sub":s,"iat":i,"exp":i,"name":s,"world":s}),
            // These commands are transports, long-running services or repository
            // maintenance, with no additional terminal result payload today.
            "mcp" | "relay" | "world-server" | "world-server cert" | "api gen" | "api check" => {
                json!({})
            }
            path => panic!("missing output schema for {path}"),
        };
        let mut schema = object_schema(properties);
        schema["properties"]["ok"] = b;
        schema["properties"]["error"] = object_schema(json!({
            "code": s,
            "message": s,
            "location": nullable_schema(object_schema(json!({
                "file": s,
                "line": nullable_schema(i.clone()),
                "col": nullable_schema(i)
            }))),
            "fix": nullable_schema(s.clone()),
            "context": {}
        }));
        schema["required"] = json!(["ok"]);
        schema
    }

    /// Structured positional argument descriptors with mandatory documentation.
    pub fn arg_specs(&self) -> Vec<ArgSpec> {
        self.positional
            .split_whitespace()
            .map(|p| {
                let name = p.trim_end_matches(['?', '*', '+']);
                let variadic = p.ends_with(['*', '+']);
                let required = !p.ends_with(['?', '*']);
                ArgSpec {
                    name,
                    ty: ValueType::String,
                    required,
                    variadic,
                    doc: docs::positional_doc(self.path, name),
                    example: None,
                }
            })
            .collect()
    }

    /// Structured option/flag descriptors with mandatory documentation.
    pub fn option_specs(&self) -> Vec<OptionSpec> {
        let mut out = Vec::new();
        for raw in self.options.split_whitespace() {
            let (name, raw_ty) = raw.split_once('=').unwrap_or((raw, "boolean"));
            let required = raw_ty.ends_with('!');
            let ty_clean = raw_ty.trim_end_matches('!');
            let repeated = ty_clean.ends_with("...");
            let base = ty_clean.trim_end_matches("...");
            let ty = parse_value_type(base, repeated);
            out.push(OptionSpec {
                name,
                ty,
                required,
                doc: docs::option_doc(self.path, name),
                example: None,
            });
        }
        if self.path != "bake textures" {
            out.push(OptionSpec {
                name: "project",
                ty: ValueType::String,
                required: false,
                doc: docs::option_doc(self.path, "project"),
                example: None,
            });
        }
        out.push(OptionSpec {
            name: "json",
            ty: ValueType::Flag,
            required: false,
            doc: docs::option_doc(self.path, "json"),
            example: None,
        });
        out
    }
    pub(super) fn fields(&self) -> Vec<(&str, &str, bool)> {
        self.options
            .split_whitespace()
            .map(|field| {
                let (name, ty) = field.split_once('=').unwrap_or((field, "boolean"));
                let ty = ty.trim_end_matches('!');
                (name, ty.trim_end_matches("..."), ty.ends_with("..."))
            })
            .chain((self.path != "bake textures").then_some(("project", "string", false)))
            .chain([("json", "boolean", false)])
            .collect()
    }
    pub(super) fn positional_enum(&self, name: &str) -> Option<Vec<&'static str>> {
        if matches!(self.path, "add sfx" | "export sfx") && name == "preset" {
            let mut presets = og_cook::cook::sfx::PRESETS
                .iter()
                .map(|p| p.0)
                .collect::<Vec<_>>();
            if self.path == "add sfx" {
                presets.push("library");
            }
            return Some(presets);
        }
        if self.path != "add content" || name != "kind" {
            return None;
        }
        let mut kinds = og_cook::cook::source_schemas::all()
            .map(|kind| kind.name)
            .chain(["scene", "prefab", "table"])
            .collect::<Vec<_>>();
        kinds.sort_unstable();
        kinds.dedup();
        Some(kinds)
    }
    pub fn schema(&self) -> Value {
        let mut properties = Map::new();
        let mut required = Vec::new();
        for p in self.positional.split_whitespace() {
            let name = p.trim_end_matches(['?', '*', '+']);
            let array = p.ends_with(['*', '+']);
            let mut prop = if array {
                json!({"type":"array","items":{"type":"string"},"minItems":usize::from(p.ends_with('+'))})
            } else {
                json!({"type":"string"})
            };
            prop["description"] = json!(docs::positional_doc(self.path, name));
            properties.insert(name.into(), prop);
            if let Some(choices) = self.positional_enum(name) {
                properties[name]["enum"] = json!(choices);
            }
            if !p.ends_with(['?', '*']) {
                required.push(name.to_string());
            }
        }
        for (name, ty, repeated) in self.fields() {
            if name == "json" {
                continue;
            }
            let (base_ty, optional_value) = ty
                .strip_suffix('?')
                .map_or((ty, false), |base| (base, true));
            let value = if base_ty.contains('|') {
                json!({"type":"string","enum":base_ty.split('|').collect::<Vec<_>>()})
            } else if base_ty == "json" {
                json!({})
            } else if matches!(base_ty, "string" | "boolean" | "integer" | "number") {
                json!({"type":base_ty})
            } else {
                json!({"type":"string","const":base_ty})
            };
            let value = if optional_value {
                json!({"oneOf":[{"type":"boolean"},value]})
            } else {
                value
            };
            let mut prop = if repeated {
                json!({"type":"array","items":value,"minItems":1})
            } else {
                value
            };
            prop["description"] = json!(docs::option_doc(self.path, name));
            properties.insert(name.replace('-', "_"), prop);
        }
        for field in self.options.split_whitespace().filter(|f| f.ends_with('!')) {
            required.push(
                field
                    .split_once('=')
                    .expect("required valued option")
                    .0
                    .replace('-', "_"),
            );
        }
        let mut schema = json!({"type":"object","properties":properties,"required":required,"additionalProperties":false});
        match self.path {
            "process script" => {
                schema["properties"]["params"] = json!({"type":"object"});
            }
            "add content" => {
                schema["anyOf"] = json!([{"required":["value"]},{"required":["from"]}]);
                schema["properties"]["value"] = json!({
                    "type": "object",
                    "description": "Content payload matching the schema returned by api_show(entry='file:<kind>')."
                });
            }
            "replay record" => {
                schema["anyOf"] = json!([{"required":["commands"]},{"required":["commands_file"]}]);
            }
            "run" => {
                let device_only = ["seconds", "headed", "chrome", "cert", "key", "host"];
                let shared = [
                    "device",
                    "port",
                    "out",
                    "size",
                    "require-checked",
                    "project",
                    "json",
                ];
                let mut native = Vec::new();
                let mut device = Vec::new();
                for (name, ty, _) in self.fields() {
                    if shared.contains(&name) {
                        continue;
                    }
                    let key = name.replace('-', "_");
                    let present = if ty == "boolean" {
                        json!({"properties":{(key.clone()):{"const":true}},"required":[key]})
                    } else {
                        json!({"required":[key]})
                    };
                    if device_only.contains(&name) {
                        device.push(present);
                    } else {
                        native.push(present);
                    }
                }
                schema["allOf"] = json!([{
                    "if":{"required":["device"]},
                    "then":{"not":{"anyOf":native}},
                    "else":{"not":{"anyOf":device}}
                }]);
            }
            "inspect model" => {
                schema["allOf"] = json!([{
                    "if":{"properties":{"compare":{"minItems":1}},"required":["compare"]},
                    "then":{"not":{"anyOf":[
                        {"properties":{"posed":{"const":true}},"required":["posed"]},
                        {"properties":{"axes":{"const":true}},"required":["axes"]},
                        {"properties":{"intersections":{"const":true}},"required":["intersections"]}
                    ]}},
                    "else":{"not":{"required":["view"]}}
                }]);
            }
            "preview ui" => {
                let live_only = ["list", "builtin", "port", "host"];
                let shared = ["live", "project", "json"];
                let mut sheet = Vec::new();
                let mut live = Vec::new();
                for (name, ty, repeated) in self.fields() {
                    if shared.contains(&name) {
                        continue;
                    }
                    let key = name.replace('-', "_");
                    let present = if ty == "boolean" {
                        json!({"properties":{(key.clone()):{"const":true}},"required":[key]})
                    } else if repeated {
                        json!({"properties":{(key.clone()):{"minItems":1}},"required":[key]})
                    } else {
                        json!({"required":[key]})
                    };
                    if live_only.contains(&name) {
                        live.push(present);
                    } else {
                        sheet.push(present);
                    }
                }
                schema["allOf"] = json!([{
                    "if":{"properties":{"live":{"const":true}},"required":["live"]},
                    "then":{"not":{"anyOf":sheet}},
                    "else":{"not":{"anyOf":live}}
                }]);
            }
            "test" => {
                schema["properties"]["jobs"] = json!({
                    "oneOf": [
                        {"type": "string"},
                        {"type": "integer", "minimum": 1}
                    ],
                    "description": docs::option_doc("test", "jobs")
                });
                // Native playtests and web replay use different harnesses, not
                // one permissive union of options accepted by neither host.
                schema["allOf"] = json!([{
                    "if":{"required":["host"]},
                    "then":{"not":{"anyOf":[
                        {"required":["filter"]},{"required":["skip"]},
                        {"required":["affected"]},{"required":["jobs"]},
                        {"properties":{"require_checked":{"const":true}},"required":["require_checked"]}
                    ]}},
                    "else":{"not":{"anyOf":[
                        {"required":["ticks"]},{"required":["seed"]},{"required":["inputs"]},
                        {"required":["capture"]},{"required":["size"]},{"required":["frames"]},
                        {"properties":{"setup":{"minItems":1}},"required":["setup"]}
                    ]}}
                }]);
            }
            _ => {}
        }
        schema
    }
}

fn parse_value_type(base: &str, repeated: bool) -> ValueType {
    static STR_TY: ValueType = ValueType::String;
    static INT_TY: ValueType = ValueType::Integer;
    static NUM_TY: ValueType = ValueType::Number;
    static JSON_TY: ValueType = ValueType::JsonObject;
    let inner = match base {
        "boolean" => ValueType::Flag,
        "integer" => ValueType::Integer,
        "number" => ValueType::Number,
        "json" => ValueType::JsonObject,
        "string?" => ValueType::OptionalString,
        _ => ValueType::String,
    };
    if !repeated {
        return inner;
    }
    match inner {
        ValueType::Integer => ValueType::Repeated(&INT_TY),
        ValueType::Number => ValueType::Repeated(&NUM_TY),
        ValueType::JsonObject => ValueType::Repeated(&JSON_TY),
        _ => ValueType::Repeated(&STR_TY),
    }
}
