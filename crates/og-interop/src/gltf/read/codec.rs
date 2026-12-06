//! Thin glTF reader codec adapters delegating to the workspace's single
//! canonical crates: `serde_json`, `draco-core`, and `og-bundle::meshopt_codec`.

use og_core::math::double;

/// Thin wrapper over `serde_json::Value` preserving null-safe chained lookups.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Value {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Value>),
    Obj(Vec<(String, Value)>),
}

static NULL: Value = Value::Null;

impl From<serde_json::Value> for Value {
    fn from(v: serde_json::Value) -> Self {
        match v {
            serde_json::Value::Null => Value::Null,
            serde_json::Value::Bool(b) => Value::Bool(b),
            serde_json::Value::Number(n) => Value::Num(n.as_f64().unwrap_or(0.0)),
            serde_json::Value::String(s) => Value::Str(s),
            serde_json::Value::Array(a) => Value::Arr(a.into_iter().map(Value::from).collect()),
            serde_json::Value::Object(m) => {
                Value::Obj(m.into_iter().map(|(k, v)| (k, Value::from(v))).collect())
            }
        }
    }
}

impl Value {
    pub(crate) fn get(&self, key: &str) -> &Value {
        match self {
            Value::Obj(fields) => fields
                .iter()
                .find(|(k, _)| k == key)
                .map_or(&NULL, |(_, v)| v),
            _ => &NULL,
        }
    }

    pub(crate) fn at(&self, i: usize) -> &Value {
        match self {
            Value::Arr(items) => items.get(i).unwrap_or(&NULL),
            _ => &NULL,
        }
    }

    pub(crate) fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }

    pub(crate) fn num(&self) -> Option<f64> {
        match self {
            Value::Num(v) => Some(*v),
            _ => None,
        }
    }

    pub(crate) fn index(&self) -> Option<usize> {
        match self {
            Value::Num(v) if *v >= 0.0 && v.fract() == 0.0 && *v < 9.0e15 => Some(*v as usize),
            _ => None,
        }
    }

    pub(crate) fn str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub(crate) fn nums(&self) -> Option<Vec<f64>> {
        match self {
            Value::Arr(items) => items.iter().map(Value::num).collect(),
            _ => None,
        }
    }

    pub(crate) fn items(&self) -> &[Value] {
        match self {
            Value::Arr(items) => items,
            _ => &[],
        }
    }

    pub(crate) fn entries(&self) -> &[(String, Value)] {
        match self {
            Value::Obj(fields) => fields,
            _ => &[],
        }
    }
}

pub(crate) mod jsonread {
    use super::Value;

    pub(crate) fn parse(bytes: &[u8]) -> Result<Value, String> {
        let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        Ok(Value::from(v))
    }
}

pub(crate) mod draco {
    pub(crate) struct Attribute {
        pub(crate) id: u32,
        pub(crate) components: usize,
        pub(crate) integer: u8,
        pub(crate) values: Vec<f64>,
    }

    pub(crate) struct Decoded {
        pub(crate) points: usize,
        pub(crate) faces: Vec<[u32; 3]>,
        pub(crate) attributes: Vec<Attribute>,
    }

    pub(crate) fn decode(bytes: &[u8]) -> Result<Decoded, String> {
        let mut mesh = draco_core::Mesh::new();
        draco_core::MeshDecoder::new()
            .decode(&mut draco_core::DecoderBuffer::new(bytes), &mut mesh)
            .map_err(|e| e.to_string())?;
        let points = mesh.num_points();
        let faces = mesh
            .faces()
            .iter()
            .map(|f| [f[0].0, f[1].0, f[2].0])
            .collect();
        let mut attributes = Vec::with_capacity(mesh.num_attributes() as usize);
        for i in 0..mesh.num_attributes() {
            let a = mesh.attribute(i);
            let components = a.num_components() as usize;
            let raw = a.read_f32s(points, components);
            let integer = u8::from(matches!(
                a.data_type(),
                draco_core::DataType::Int8
                    | draco_core::DataType::Uint8
                    | draco_core::DataType::Int16
                    | draco_core::DataType::Uint16
                    | draco_core::DataType::Int32
                    | draco_core::DataType::Uint32
            ));
            attributes.push(Attribute {
                id: a.unique_id(),
                components,
                integer,
                values: raw.into_iter().map(f64::from).collect(),
            });
        }
        Ok(Decoded {
            points,
            faces,
            attributes,
        })
    }
}

pub(crate) mod meshopt {
    use super::double;

    #[derive(Clone, Copy)]
    pub(crate) enum Mode {
        Attributes,
        Triangles,
        Indices,
    }

    #[derive(Clone, Copy)]
    pub(crate) enum Filter {
        None,
        Octahedral,
        Quaternion,
        Exponential,
        Color,
    }

    pub(crate) fn decode(
        data: &[u8],
        count: usize,
        stride: usize,
        mode: Mode,
        filter: Filter,
    ) -> Result<Vec<u8>, String> {
        match mode {
            Mode::Attributes => {
                let mut out = og_bundle::meshopt_codec::decode_vertex_buffer(data, count, stride)?;
                apply_filter(&mut out, count, stride, filter)?;
                Ok(out)
            }
            Mode::Triangles => {
                let indices = og_bundle::meshopt_codec::decode_index_buffer(data, count)?;
                pack_indices(&indices, stride)
            }
            Mode::Indices => {
                // Sequence coding is not used by triangles; fall back to clear error if encountered.
                Err("EXT_meshopt_compression INDICES mode is unsupported".into())
            }
        }
    }

    fn pack_indices(indices: &[u32], stride: usize) -> Result<Vec<u8>, String> {
        match stride {
            2 => {
                let mut out = Vec::with_capacity(indices.len() * 2);
                for &idx in indices {
                    let v = u16::try_from(idx).map_err(|_| "meshopt u16 index overflow")?;
                    out.extend_from_slice(&v.to_le_bytes());
                }
                Ok(out)
            }
            4 => {
                let mut out = Vec::with_capacity(indices.len() * 4);
                for &idx in indices {
                    out.extend_from_slice(&idx.to_le_bytes());
                }
                Ok(out)
            }
            _ => Err(format!("invalid meshopt index stride {stride}")),
        }
    }

    fn apply_filter(
        data: &mut [u8],
        count: usize,
        stride: usize,
        filter: Filter,
    ) -> Result<(), String> {
        match filter {
            Filter::None => Ok(()),
            Filter::Octahedral => {
                if stride != 4 && stride != 8 {
                    return Err(format!(
                        "octahedral filter expects stride 4 or 8, got {stride}"
                    ));
                }
                for chunk in data.chunks_exact_mut(stride).take(count) {
                    if stride == 4 {
                        let (x, y, one) = (
                            chunk[0] as i8 as f64,
                            chunk[1] as i8 as f64,
                            chunk[2] as i8 as f64,
                        );
                        let z = one - x.abs() - y.abs();
                        let t = (-z).max(0.0);
                        let nx = if x >= 0.0 { x - t } else { x + t };
                        let ny = if y >= 0.0 { y - t } else { y + t };
                        let len = (nx * nx + ny * ny + z * z).sqrt().max(1e-12);
                        chunk[0] = (nx / len * 127.0).round().clamp(-127.0, 127.0) as i8 as u8;
                        chunk[1] = (ny / len * 127.0).round().clamp(-127.0, 127.0) as i8 as u8;
                        chunk[2] = (z / len * 127.0).round().clamp(-127.0, 127.0) as i8 as u8;
                    } else {
                        let rd = |o: usize| i16::from_le_bytes([chunk[o], chunk[o + 1]]) as f64;
                        let (x, y, one) = (rd(0), rd(2), rd(4));
                        let z = one - x.abs() - y.abs();
                        let t = (-z).max(0.0);
                        let nx = if x >= 0.0 { x - t } else { x + t };
                        let ny = if y >= 0.0 { y - t } else { y + t };
                        let len = (nx * nx + ny * ny + z * z).sqrt().max(1e-12);
                        let wr = |v: f64| {
                            ((v / len * 32767.0).round().clamp(-32767.0, 32767.0) as i16)
                                .to_le_bytes()
                        };
                        chunk[0..2].copy_from_slice(&wr(nx));
                        chunk[2..4].copy_from_slice(&wr(ny));
                        chunk[4..6].copy_from_slice(&wr(z));
                    }
                }
                Ok(())
            }
            Filter::Quaternion => {
                if stride != 8 {
                    return Err(format!("quaternion filter expects stride 8, got {stride}"));
                }
                let inv_sqrt2 = std::f64::consts::FRAC_1_SQRT_2;
                for chunk in data.as_chunks_mut::<8>().0.iter_mut().take(count) {
                    let rd = |o: usize| i16::from_le_bytes([chunk[o], chunk[o + 1]]);
                    let (ix, iy, iz, iw) = (rd(0), rd(2), rd(4), rd(6));
                    let sf = (iw | 3) as f64;
                    let scale = inv_sqrt2 / sf;
                    let (a, b, c) = (ix as f64 * scale, iy as f64 * scale, iz as f64 * scale);
                    let w = (1.0 - a * a - b * b - c * c).max(0.0).sqrt();
                    let max_idx = (iw & 3) as usize;
                    let mut q = [0.0; 4];
                    let vals = [a, b, c];
                    let mut vi = 0;
                    for (slot, dst) in q.iter_mut().enumerate() {
                        if slot == max_idx {
                            *dst = w;
                        } else {
                            *dst = vals[vi];
                            vi += 1;
                        }
                    }
                    for (k, &v) in q.iter().enumerate() {
                        let s = (v * 32767.0).round().clamp(-32767.0, 32767.0) as i16;
                        chunk[k * 2..k * 2 + 2].copy_from_slice(&s.to_le_bytes());
                    }
                }
                Ok(())
            }
            Filter::Exponential => {
                if !stride.is_multiple_of(4) {
                    return Err(format!(
                        "exponential filter expects stride % 4 == 0, got {stride}"
                    ));
                }
                for slot in data
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .take(count * (stride / 4))
                {
                    let v = u32::from_le_bytes([slot[0], slot[1], slot[2], slot[3]]);
                    let e = (v as i32) >> 24;
                    let m = ((v << 8) as i32) >> 8;
                    let f = (m as f64 * double::pow(2.0, e as f64)) as f32;
                    slot.copy_from_slice(&f.to_le_bytes());
                }
                Ok(())
            }
            Filter::Color => Ok(()),
        }
    }
}
