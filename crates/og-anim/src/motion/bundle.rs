//! The weight bundle: one safetensors file with every number the model reads.
//!
//! Tensor names are those of og-motion-train's `scripts/export.py`:
//! `student.*` and `decoder.*` (PyTorch state-dict names), `codebook`
//! `[5,16,32]`, `stats.mean` and `stats.std` `[370]`, `capture_offsets` and
//! `standard_offsets` `[30,3,3]`. The metadata entry `config` is the JSON of
//! both architectures. Tensors are F32 or F16 on disk and F32 in memory.

use std::collections::HashMap;

use safetensors::{Dtype, SafeTensorError, SafeTensors};
use serde::Deserialize;

/// Architecture of the student pose model.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct StudentConfig {
    pub width: usize,
    pub layers: usize,
    pub heads: usize,
    pub ff: usize,
}

/// Architecture of the decoder (NVIDIA's `DoubleCondDecoder`).
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct DecoderConfig {
    pub input_emb_width: usize,
    pub output_emb_width: usize,
    pub down_t: usize,
    pub width: usize,
    pub depth: usize,
    pub dilation_growth_rate: usize,
    pub target_cond_dim: usize,
    pub external_cond_dim: usize,
    #[serde(default)]
    pub cond_fusion_last_layer: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub format: Option<String>,
    pub student: StudentConfig,
    pub decoder: DecoderConfig,
}

#[derive(Clone, Debug)]
pub struct Tensor {
    pub shape: Vec<usize>,
    pub data: Vec<f32>,
}

#[derive(Clone, Debug)]
pub struct Bundle {
    pub config: Config,
    pub tensors: HashMap<String, Tensor>,
    /// The bundle's `attribution` metadata, carried with any redistribution.
    pub attribution: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BundleError {
    Truncated,
    Header(String),
    Dtype {
        name: String,
        dtype: String,
    },
    Missing(String),
    Shape {
        name: String,
        expected: Vec<usize>,
        found: Vec<usize>,
    },
}

impl std::fmt::Display for BundleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BundleError::Truncated => write!(f, "the bundle is shorter than its header says"),
            BundleError::Header(e) => write!(f, "bad safetensors header: {e}"),
            BundleError::Dtype { name, dtype } => {
                write!(f, "{name}: dtype {dtype} (F32 or F16 expected)")
            }
            BundleError::Missing(name) => write!(f, "missing tensor {name}"),
            BundleError::Shape {
                name,
                expected,
                found,
            } => {
                write!(f, "{name}: shape {found:?}, expected {expected:?}")
            }
        }
    }
}

impl std::error::Error for BundleError {}

pub use og_core::half::f16_to_f32;

impl Bundle {
    /// Parses a safetensors file (F32 or F16 tensors) and its `config` metadata.
    pub fn from_safetensors(bytes: &[u8]) -> Result<Bundle, BundleError> {
        let (tensors, metadata) = read_safetensors(bytes)?;
        let config: Config = serde_json::from_str(
            metadata
                .get("config")
                .ok_or_else(|| BundleError::Header("no config metadata".into()))?,
        )
        .map_err(|e| BundleError::Header(format!("config: {e}")))?;
        Ok(Bundle {
            config,
            tensors,
            attribution: metadata.get("attribution").cloned(),
        })
    }

    /// The tensor `name`, checked against `shape`.
    pub fn get(&self, name: &str, shape: &[usize]) -> Result<&[f32], BundleError> {
        let tensor = self
            .tensors
            .get(name)
            .ok_or_else(|| BundleError::Missing(name.into()))?;
        if tensor.shape != shape {
            return Err(BundleError::Shape {
                name: name.into(),
                expected: shape.to_vec(),
                found: tensor.shape.clone(),
            });
        }
        Ok(&tensor.data)
    }

    /// Consumes tensor `name` from the bundle after checking `shape`,
    /// transferring ownership of its backing `Vec<f32>` with zero copying.
    pub fn take(&mut self, name: &str, shape: &[usize]) -> Result<Vec<f32>, BundleError> {
        let tensor = self
            .tensors
            .remove(name)
            .ok_or_else(|| BundleError::Missing(name.into()))?;
        if tensor.shape != shape {
            return Err(BundleError::Shape {
                name: name.into(),
                expected: shape.to_vec(),
                found: tensor.shape,
            });
        }
        Ok(tensor.data)
    }

    /// Parameters of the two networks (buffers such as statistics excluded).
    pub fn parameters(&self) -> usize {
        self.tensors
            .iter()
            .filter(|(k, _)| {
                (k.starts_with("student.") || k.starts_with("decoder."))
                    && !matches!(
                        k.as_str(),
                        "student.mean" | "student.std" | "student.attn_mask"
                    )
            })
            .map(|(_, t)| t.data.len())
            .sum()
    }
}

fn map_safetensor_error(err: SafeTensorError) -> BundleError {
    match err {
        SafeTensorError::HeaderTooSmall
        | SafeTensorError::HeaderTooLarge
        | SafeTensorError::InvalidHeaderLength
        | SafeTensorError::InvalidOffset(_)
        | SafeTensorError::TensorInvalidInfo
        | SafeTensorError::MetadataIncompleteBuffer
        | SafeTensorError::ValidationOverflow
        | SafeTensorError::MisalignedSlice => BundleError::Truncated,
        SafeTensorError::InvalidHeaderDeserialization(e)
            if e.to_string().contains("expected usize") =>
        {
            BundleError::Truncated
        }
        SafeTensorError::InvalidHeader(e) => BundleError::Header(e.to_string()),
        SafeTensorError::InvalidHeaderDeserialization(e) | SafeTensorError::JsonError(e) => {
            BundleError::Header(e.to_string())
        }
        other => BundleError::Header(other.to_string()),
    }
}

/// Every tensor of a safetensors file as f32 (F32, F16 or I32 on disk) and
/// its metadata: what [`Bundle::from_safetensors`] reads, and what tools read
/// case files with.
#[allow(clippy::type_complexity)]
pub fn read_safetensors(
    bytes: &[u8],
) -> Result<(HashMap<String, Tensor>, HashMap<String, String>), BundleError> {
    let (header_len, meta) = SafeTensors::read_metadata(bytes).map_err(map_safetensor_error)?;
    let data_start = 8usize
        .checked_add(header_len)
        .ok_or(BundleError::Truncated)?;
    let data = bytes.get(data_start..).ok_or(BundleError::Truncated)?;
    let metadata: HashMap<String, String> = meta
        .metadata()
        .as_ref()
        .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default();
    let infos = meta.tensors();
    let mut tensors = HashMap::with_capacity(infos.len());
    for (name, info) in infos {
        let (start, end) = info.data_offsets;
        let raw = data.get(start..end).ok_or(BundleError::Truncated)?;
        let values: Vec<f32> = match info.dtype {
            Dtype::F32 => raw
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| f32::from_le_bytes(*c))
                .collect(),
            Dtype::F16 => raw
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| f16_to_f32(u16::from_le_bytes(*c)))
                .collect(),
            Dtype::I32 => raw
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| i32::from_le_bytes(*c) as f32)
                .collect(),
            other => {
                return Err(BundleError::Dtype {
                    name,
                    dtype: format!("{other:?}"),
                });
            }
        };
        tensors.insert(
            name,
            Tensor {
                shape: info.shape.clone(),
                data: values,
            },
        );
    }
    Ok((tensors, metadata))
}
