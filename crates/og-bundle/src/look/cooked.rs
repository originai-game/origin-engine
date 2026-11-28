//! Cooked look values encoded with `og_core::bytes`, independent of OGT text
//! and bincode.
use super::{LookBlock, LookFile, LookValue};
use og_core::bytes::{ByteReader, ByteWriter};

const LOOK_MAGIC: &[u8; 4] = b"OGLK";
const LOOK_VERSION: u32 = 1;

fn write_opt_str(w: &mut ByteWriter<'_>, s: Option<&str>) {
    match s {
        None => w.u8(0),
        Some(v) => {
            w.u8(1);
            w.str(v);
        }
    }
}

fn read_opt_str(r: &mut ByteReader<'_>) -> Result<Option<String>, String> {
    match r.u8().map_err(|e| e.to_string())? {
        0 => Ok(None),
        1 => Ok(Some(r.str().map_err(|e| e.to_string())?.to_owned())),
        t => Err(format!("native look: invalid option tag {t}")),
    }
}

impl LookFile {
    /// Native values only; source locations belong to checked author inputs.
    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        let mut w = ByteWriter::new(&mut out);
        w.bytes(LOOK_MAGIC);
        w.u32(LOOK_VERSION);
        write_opt_str(&mut w, self.name.as_deref());
        w.length(self.extends.len());
        for e in &self.extends {
            w.str(e);
        }
        write_opt_str(&mut w, self.mood.as_deref());
        write_opt_str(&mut w, self.variant.as_deref());
        write_opt_str(&mut w, self.ui.as_deref());
        w.length(self.ui_seeds.len());
        for (k, v) in &self.ui_seeds {
            w.str(k);
            w.str(v);
        }
        write_opt_str(&mut w, self.antialias.as_deref());
        w.length(self.blocks.len());
        for b in &self.blocks {
            w.str(&b.resource);
            w.length(b.fields.len());
            for (name, values, _) in &b.fields {
                w.str(name);
                w.length(values.len());
                for v in values {
                    match v {
                        LookValue::Number(n) => {
                            if !n.is_finite() {
                                return Err("native look: non-finite number".into());
                            }
                            w.u8(0);
                            w.f64(*n);
                        }
                        LookValue::Word(s) => {
                            w.u8(1);
                            w.str(s);
                        }
                        LookValue::String(s) => {
                            w.u8(2);
                            w.str(s);
                        }
                    }
                }
            }
        }
        Ok(out)
    }

    /// Bounded by the enclosing section, with no text or legacy fallback.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let mut r = ByteReader::new(bytes, "native look");
        let magic = r.array::<4>().map_err(|e| e.to_string())?;
        if &magic != LOOK_MAGIC {
            return Err("native look: invalid magic".into());
        }
        let version = r.u32().map_err(|e| e.to_string())?;
        if version != LOOK_VERSION {
            return Err(format!("native look: unsupported version {version}"));
        }
        let name = read_opt_str(&mut r)?;
        let ext_count = r.count(4).map_err(|e| e.to_string())?;
        let mut extends = Vec::with_capacity(ext_count);
        for _ in 0..ext_count {
            extends.push(r.str().map_err(|e| e.to_string())?.to_owned());
        }
        let mood = read_opt_str(&mut r)?;
        let variant = read_opt_str(&mut r)?;
        let ui = read_opt_str(&mut r)?;
        let seed_count = r.count(8).map_err(|e| e.to_string())?;
        let mut ui_seeds = Vec::with_capacity(seed_count);
        for _ in 0..seed_count {
            let k = r.str().map_err(|e| e.to_string())?.to_owned();
            let v = r.str().map_err(|e| e.to_string())?.to_owned();
            ui_seeds.push((k, v));
        }
        let antialias = read_opt_str(&mut r)?;
        let block_count = r.count(8).map_err(|e| e.to_string())?;
        let mut blocks = Vec::with_capacity(block_count);
        for _ in 0..block_count {
            let resource = r.str().map_err(|e| e.to_string())?.to_owned();
            let field_count = r.count(8).map_err(|e| e.to_string())?;
            let mut fields = Vec::with_capacity(field_count);
            for _ in 0..field_count {
                let fname = r.str().map_err(|e| e.to_string())?.to_owned();
                let val_count = r.count(1).map_err(|e| e.to_string())?;
                let mut values = Vec::with_capacity(val_count);
                for _ in 0..val_count {
                    let v = match r.u8().map_err(|e| e.to_string())? {
                        0 => {
                            let n = r.f64().map_err(|e| e.to_string())?;
                            if !n.is_finite() {
                                return Err("native look: non-finite number".into());
                            }
                            LookValue::Number(n)
                        }
                        1 => LookValue::Word(r.str().map_err(|e| e.to_string())?.to_owned()),
                        2 => LookValue::String(r.str().map_err(|e| e.to_string())?.to_owned()),
                        t => return Err(format!("native look: invalid value tag {t}")),
                    };
                    values.push(v);
                }
                fields.push((fname, values, 0));
            }
            blocks.push(LookBlock { resource, fields });
        }
        r.finish().map_err(|e| e.to_string())?;
        let out = Self {
            name,
            extends,
            mood,
            variant,
            ui,
            ui_seeds,
            antialias,
            blocks,
        };
        out.validate()?;
        Ok(out)
    }

    fn validate(&self) -> Result<(), String> {
        if self.extends.len() > super::MAX_EXTENDS {
            return Err("native look extends chain exceeds limit".into());
        }
        if let Some(mood) = &self.mood
            && !super::MOODS.contains(&mood.as_str())
        {
            return Err(format!("native look has unknown mood '{mood}'"));
        }
        if let Some(aa) = &self.antialias
            && !super::ANTIALIAS.contains(&aa.as_str())
        {
            return Err(format!("native look has unknown antialias '{aa}'"));
        }
        for (name, _) in &self.ui_seeds {
            if !super::UI_SEEDS.contains(&name.as_str()) {
                return Err(format!("native look has unknown ui seed '{name}'"));
            }
        }
        for block in &self.blocks {
            if !super::LOOK_RESOURCES.contains(&block.resource.as_str()) {
                return Err(format!(
                    "native look has unknown resource '{}'",
                    block.resource
                ));
            }
        }
        Ok(())
    }
}
