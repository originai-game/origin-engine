use super::*;

impl Recipe {
    /// Refuses what the stages would not run as stated: dimensions, ranges,
    /// a step whose sea or flow is missing, and sample arrays of the wrong
    /// size, instead of clamping one host's copy.
    pub fn check(&self) -> Result<(), String> {
        fn number(name: &str, v: f32, lo: f32, hi: f32) -> Result<(), String> {
            if v.is_finite() && (lo..=hi).contains(&v) {
                Ok(())
            } else {
                Err(format!(
                    "{name}: expected a finite number in {lo}..={hi}, got {v}"
                ))
            }
        }
        fn whole(name: &str, v: u32, lo: u32, hi: u32) -> Result<(), String> {
            if (lo..=hi).contains(&v) {
                Ok(())
            } else {
                Err(format!(
                    "{name}: expected an integer in {lo}..={hi}, got {v}"
                ))
            }
        }
        fn range(name: &str, [a, b]: [f32; 2]) -> Result<(), String> {
            if a.is_finite() && b.is_finite() && a <= b {
                Ok(())
            } else {
                Err(format!("{name}: expected an ascending finite range"))
            }
        }
        whole("columns", self.columns, 2, 4097)?;
        whole("rows", self.rows, 2, 4097)?;
        for (key, v) in [("size.x", self.size[0]), ("size.y", self.size[1])] {
            if !(v.is_finite() && v > 0.0) {
                return Err(format!("{key}: expected a finite number above 0, got {v}"));
            }
        }
        if self.sea.is_some_and(|s| !s.is_finite()) {
            return Err("sea must be finite".into());
        }
        let n = u64::from(self.columns) * u64::from(self.rows);
        match &self.source {
            Source::Noise(s) => {
                range("noise height", s.height)?;
                whole("noise.octaves", s.octaves, 1, 12)?;
                number("noise.frequency", s.frequency, 1e-3, 1e4)?;
                number("noise.lacunarity", s.lacunarity, 1.0, 8.0)?;
                number("noise.gain", s.gain, 0.0, 1.0)?;
                number("noise.warp", s.warp, 0.0, 100.0)?;
                match s.mask {
                    Mask::None => {}
                    Mask::Island(v) if v > 0.0 => number("mask.falloff", v, 0.0, 1.0)?,
                    Mask::Island(_) => return Err("mask.falloff must be above zero".into()),
                    Mask::Ridge(v) => number("mask.strength", v, 0.0, 1.0)?,
                }
            }
            Source::Heights(h) => {
                if h.len() as u64 != n || h.iter().any(|v| !v.is_finite()) {
                    return Err("heights: needs columns × rows finite metres".into());
                }
            }
        }
        let page = n * 4;
        if let Some(c) = &self.control
            && (c.is_empty() || !(c.len() as u64).is_multiple_of(page) || c.len() as u64 / page > 4)
        {
            return Err(format!(
                "control: needs 1 to 4 pages of columns × rows × 4 bytes ({page} each), got {} bytes",
                c.len()
            ));
        }
        let cells = u64::from(self.columns - 1) * u64::from(self.rows - 1);
        if self.holes.as_ref().is_some_and(|h| h.len() as u64 != cells) {
            return Err(format!(
                "holes: needs (columns - 1) × (rows - 1) = {cells} cells"
            ));
        }
        let mut watered = false;
        let mut reached = 0usize;
        let mut slumped = false;
        let mut gullies = false;
        // The latest slopes step.
        let mut weathered: Option<usize> = None;
        // The latest materials step: it reads the final ground, so no
        // later step may move it.
        let mut laid: Option<usize> = None;
        // The latest caves step.
        let mut caved: Option<usize> = None;
        for (i, step) in self.steps.iter().enumerate() {
            let at = |key: &str| format!("stages[{i}].{key}");
            let moves = match step {
                Step::Edit(layer) => layer.moves(),
                Step::Materials(_) | Step::Volumes(_) => false,
                _ => true,
            };
            if let Some(m) = laid.filter(|_| moves) {
                return Err(format!(
                    "stages[{i}]: {} moves the ground the materials of stages[{m}] classify (its slopes, heights and cuts); list the materials after it",
                    step.kind()
                ));
            }
            if let Some(c) = caved.filter(|_| moves && !matches!(step, Step::Caves(_))) {
                return Err(format!(
                    "stages[{i}]: {} moves the ground the caves of stages[{c}] open in; list the caves after it",
                    step.kind()
                ));
            }
            let ground = moves
                && !matches!(
                    step,
                    Step::Water(_)
                        | Step::Roads(_)
                        | Step::Plots { .. }
                        | Step::Streets(_)
                        | Step::Cliffs(..)
                        | Step::Slopes(_)
                        | Step::Caves(_)
                );
            if watered && ground {
                return Err(format!(
                    "stages[{i}]: {} changes the ground under the water; list it before the water stage",
                    step.kind()
                ));
            }
            // The phases run in order: relief, water, corridors (roads,
            // plots, streets), geology (cliffs, built on the ground the
            // corridors left), materials. A corridor is laid on the
            // ground the relief and the water left, so nothing reshapes or
            // re-routes it after; an edit layer may sculpt the relief or
            // dress the corridors, wherever it stands before the materials.
            let phase = match step {
                Step::Water(_) => Some(1),
                Step::Roads(_) | Step::Plots { .. } | Step::Streets(_) => Some(2),
                Step::Cliffs(..) | Step::Slopes(_) | Step::Volumes(_) | Step::Caves(_) => Some(3),
                Step::Materials(_) | Step::Edit(_) => None,
                _ => Some(0),
            };
            if let Some(p) = phase {
                if p < reached {
                    const PHASES: [&str; 4] = ["relief", "water", "corridors", "geology"];
                    return Err(format!(
                        "stages[{i}]: {} is a {} stage after a {} stage; the phases run relief, water, corridors, geology, materials",
                        step.kind(),
                        PHASES[p],
                        PHASES[reached]
                    ));
                }
                reached = p;
            }
            match step {
                Step::Slopes(s) => {
                    weathered = Some(i);
                    for (k, v, lo, hi) in [
                        ("repose", s.repose, 20.0, 60.0),
                        ("gully", s.gully, 1.0, 1e4),
                        ("cut", s.cut, 0.0, 1.0),
                        ("bed", s.bed, 0.1, 1e3),
                        ("ledge", s.ledge, 0.0, 1.0),
                    ] {
                        number(&at(k), v, lo, hi)?;
                    }
                    s.strata.check(0.0)?;
                }
                Step::Cliffs(c, mask) => {
                    if let Some(w) = weathered {
                        return Err(format!(
                            "stages[{i}]: the slopes of stages[{w}] weather round the cliffs; list the cliffs before them"
                        ));
                    }
                    if let Some(m) = mask {
                        m.check().map_err(|e| format!("stages[{i}]: {e}"))?;
                    }
                    c.strata.check(0.0)?;
                    for (k, v, lo, hi) in [
                        ("slope", c.slope, 10.0, 89.0),
                        ("height", c.height, 0.0, 1e6),
                        ("step", c.step, 0.25, 8.0),
                        ("relief", c.relief, 0.0, 4.0),
                        ("bed", c.bed, 0.1, 50.0),
                        ("hard", c.hard, 0.0, 1.0),
                        ("joint", c.joint, 0.2, 100.0),
                        ("batter", c.batter, 0.0, 40.0),
                        ("talus", c.talus, 0.0, 0.6),
                        ("fracture", c.rock.fracture, 0.0, 1.0),
                        ("disorder", c.rock.disorder, 0.0, 1.0),
                        ("wear", c.rock.wear, 0.0, 0.5),
                        ("lamina", c.rock.lamina, 0.1, 10.0),
                        ("etch", c.rock.etch, 0.0, 1.0),
                        ("swell", c.rock.swell, 0.0, 0.5),
                    ] {
                        number(&at(k), v, lo, hi)?;
                    }
                    if let Some(l) = c.layer.or(c.apron).filter(|&l| l >= 16) {
                        return Err(format!(
                            "{}: expected a layer of 0 to 15, got {l}",
                            at("layer")
                        ));
                    }
                }
                Step::Caves(plans) => {
                    caved = Some(i);
                    for (j, p) in plans.iter().enumerate() {
                        for (k, v, lo, hi) in [
                            ("width", p.width, 2.4, 20.0),
                            ("height", p.height, 2.4, 20.0),
                            ("rooms", p.rooms as f32, 1.0, 12.0),
                            ("room", p.room, 3.0, 30.0),
                            ("fall", p.fall, 0.0, 0.3),
                            ("bed", p.bed, 0.1, 10.0),
                            ("relief", p.relief, 0.0, 2.0),
                            ("drip", p.drip, 0.0, 1.0),
                        ] {
                            number(&at(&format!("caves[{j}].{k}")), v, lo, hi)?;
                        }
                        let placed = [p.mouth.map(|m| m.x), p.mouth.map(|m| m.y), p.heading];
                        if placed.iter().flatten().any(|v| !v.is_finite()) {
                            return Err(format!(
                                "stages[{i}].caves[{j}]: its mouth and heading must be finite"
                            ));
                        }
                        if let Some(l) = p.rock.into_iter().chain(p.floor).find(|&l| l > 15) {
                            return Err(format!(
                                "stages[{i}].caves[{j}]: expected layers of 0 to 15, got {l}"
                            ));
                        }
                    }
                }
                Step::Volumes(v) => {
                    whole(&at("subdivide"), v.subdivide, 1, 8)?;
                    if !(v.step.is_finite() && v.step > 0.0) {
                        return Err(format!(
                            "{}: expected a finite positive metre step, got {}",
                            at("step"),
                            v.step
                        ));
                    }
                    for (j, vol) in v.volumes.iter().enumerate() {
                        let (lo, hi) = vol.bounds();
                        if !lo.iter().chain(&hi).all(|x| x.is_finite()) {
                            return Err(format!("stages[{i}].volumes[{j}]: bounds must be finite"));
                        }
                    }
                }
                Step::Erosion(e) => e.check().map_err(|e| format!("stages[{i}]: {e}"))?,
                Step::Gullies(g) => {
                    number(&at("wavelength"), g.wavelength, 0.001, 1e6)?;
                    number(&at("strength"), g.strength, 0.0, 1.0)?;
                    whole(&at("octaves"), g.octaves, 1, 12)?;
                    range(&at("fadeBottom..fadeTop"), g.fade)?;
                    gullies = true;
                }
                Step::Thermal(t) => {
                    t.check().map_err(|e| format!("stages[{i}]: {e}"))?;
                    slumped = true;
                }
                Step::Terraces {
                    base,
                    step,
                    blend,
                    run,
                } => {
                    number(&at("base"), *base, -1e9, 1e9)?;
                    number(&at("step"), *step, 1e-3, 1e6)?;
                    number(&at("blend"), *blend, 0.0, 1.0)?;
                    number(&at("run"), *run, 0.0, 1e6)?;
                }
                Step::Dunes(d) => d.check().map_err(|e| format!("stages[{i}]: {e}"))?,
                Step::Beach(b) => {
                    if self.sea.is_none() {
                        return Err(format!("stages[{i}]: a beach needs the sea level"));
                    }
                    b.check().map_err(|e| format!("stages[{i}]: {e}"))?;
                }
                Step::Shore { width } => {
                    if self.sea.is_none() {
                        return Err(format!("stages[{i}]: shore needs the sea level"));
                    }
                    number(&at("width"), *width, 0.0, 1e6)?;
                }
                Step::Water(w) => {
                    if watered {
                        return Err(format!("stages[{i}]: a terrain has one water stage"));
                    }
                    watered = true;
                    for (key, v, lo, hi) in [
                        ("source", w.source, 1e-3, 1e12),
                        ("width", w.width, 1e-3, 1e4),
                        ("maxWidth", w.max_width, w.width, 1e4),
                        ("depth", w.depth, 1e-3, 1e3),
                        ("maxDepth", w.max_depth, w.depth, 1e3),
                        ("bank", w.bank, 0.0, 1e4),
                        ("freeboard", w.freeboard, 0.0, 1e3),
                        ("roughness", w.roughness, 1e-3, 1.0),
                        ("minLength", w.min_length, 0.0, 1e7),
                        ("lakeDepth", w.lake_depth, 0.0, 1e4),
                        ("lakeArea", w.lake_area, 0.0, 1e12),
                    ] {
                        number(&at(key), v, lo, hi)?;
                    }
                    for (k, f) in w.falls.iter().enumerate() {
                        let at = |key: &str| at(&format!("falls[{k}].{key}"));
                        // As narrow as a river at its source, as wide as one grows.
                        number(&at("width"), f.width, w.width, w.max_width)?;
                        for (key, v) in ["x", "y"].iter().zip(f.at) {
                            number(&at(&format!("at.{key}")), v, -1e6, 1e6)?;
                        }
                    }
                }
                Step::Clamp(r) => range(&at("minHeight..maxHeight"), *r)?,
                Step::Edge(e) => e.check().map_err(|e| format!("stages[{i}]: {e}"))?,
                Step::Channels(c) => {
                    constraints::check_channels(c).map_err(|e| format!("stages[{i}]: {e}"))?
                }
                Step::Preserve { weights, border } => {
                    constraints::check_preserve(weights, *border, self.columns, self.rows)
                        .map_err(|e| format!("stages[{i}]: {e}"))?
                }
                Step::Roads(roads) => {
                    roads.check().map_err(|e| format!("stages[{i}]: {e}"))?;
                }
                Step::Streets(streets) => {
                    streets.check().map_err(|e| format!("stages[{i}]: {e}"))?;
                }
                Step::Plots { plots, layer } => {
                    plots.check().map_err(|e| format!("stages[{i}]: {e}"))?;
                    if !self.steps[..i].iter().any(|s| matches!(s, Step::Roads(_))) {
                        return Err(format!(
                            "stages[{i}]: plots stand along roads; list a roads stage before them"
                        ));
                    }
                    if let Some(l) = layer {
                        whole(&at("layer"), *l, 0, MAX_TERRAIN_LAYERS as u32 - 1)?;
                    }
                }
                Step::Edit(layer) => layer.check().map_err(|e| format!("stages[{i}]: {e}"))?,
                Step::Materials(m) => {
                    laid = Some(i);
                    if self.control.is_some() {
                        return Err(format!(
                            "stages[{i}]: materials make the control map the recipe is given; give one or the other"
                        ));
                    }
                    if m.reads_gullies() && !gullies {
                        return Err(format!(
                            "stages[{i}]: ridge and drainage require a gullies stage before materials"
                        ));
                    }
                    if (m.reads(Input::Rock) || m.reads(Input::Rubble)) && weathered.is_none() {
                        return Err(format!(
                            "stages[{i}]: rock and rubble require a slopes stage before materials"
                        ));
                    }
                    if m.reads(Input::Talus) && !slumped {
                        return Err(format!(
                            "stages[{i}]: a band on talus reads the scree of a thermal stage; list one before the materials"
                        ));
                    }
                    let mo = &m.moisture;
                    for (key, v, lo, hi) in [
                        ("moisture.flow", mo.flow, 0.0, 1e6),
                        ("moisture.scale", mo.scale, 1e-3, 1e9),
                        ("moisture.noise", mo.noise, 0.0, 1e6),
                        ("moisture.frequency", mo.frequency, 1e-3, 1e4),
                        ("moisture.lacunarity", mo.lacunarity, 1.0, 8.0),
                        ("moisture.gain", mo.gain, 0.0, 1.0),
                        ("convexity", m.convexity, 0.0, 1e6),
                        ("breakup.wavelength", m.breakup.wavelength, 1e-3, 1e7),
                    ] {
                        number(&at(key), v, lo, hi)?;
                    }
                    whole(&at("breakup.octaves"), m.breakup.octaves, 1, 12)?;
                    if m.exposure.iter().any(|v| !v.is_finite()) {
                        return Err(format!("{}: must be finite", at("exposure")));
                    }
                    if m.rules.is_empty() {
                        return Err(format!("{}: at least one rule", at("rules")));
                    }
                    for (j, r) in m.rules.iter().enumerate() {
                        let at = |key: &str| format!("stages[{i}].rules[{j}].{key}");
                        whole(&at("layer"), r.layer, 0, MAX_TERRAIN_LAYERS as u32 - 1)?;
                        number(&at("weight"), r.weight, 0.0, 1e6)?;
                        for (
                            k,
                            Band {
                                range: rg,
                                fade,
                                breakup,
                                ..
                            },
                        ) in r.bands.iter().enumerate()
                        {
                            range(&at(&format!("bands[{k}].range")), *rg)?;
                            number(&at(&format!("bands[{k}].fade")), *fade, 0.0, 1e9)?;
                            number(&at(&format!("bands[{k}].breakup")), *breakup, -1e9, 1e9)?;
                        }
                    }
                }
            }
        }
        Ok(())
    }
}
