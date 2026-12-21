//! A policy exported as ONNX (mjlab's export), read and run as it is: its
//! graph of float tensors, evaluated on the CPU node by node, and its
//! `metadata_props` (joint names, default pose, action scale, observation
//! order, rates), which are the policy's own description: nothing restates
//! them.
//!
//! The nodes a policy's network is made of are run: `Gemm` (through
//! [`linear`], the same bits as og-embodied's policies), `MatMul`, the
//! elementwise `Add`, `Sub`, `Mul`, `Div` (a constant broadcast over the
//! batch), `Elu`, `Relu`, `Tanh` and `Identity`. Any other node, or a tensor
//! that is not 32-bit float, is refused when the file is read. Deterministic:
//! the same bits on every host.

use std::collections::BTreeMap;

use og_core::math::exp;

use crate::motion::cpu::linear;

/// An ONNX policy: its graph and metadata.
#[derive(Clone, Debug)]
pub struct Onnx {
    /// `metadata_props`, by key.
    pub metadata: BTreeMap<String, String>,
    /// The graph's input and output, and their widths (one batch row).
    pub input: String,
    pub inputs: usize,
    pub output: String,
    pub outputs: usize,
    nodes: Vec<Node>,
    constants: BTreeMap<String, Constant>,
}

#[derive(Clone, Debug)]
struct Constant {
    dims: Vec<usize>,
    data: Vec<f32>,
}

#[derive(Clone, Debug)]
enum Op {
    /// Weights `[out, in]` (transposed at reading when the file has
    /// `[in, out]`), bias `[out]`.
    Linear {
        w: Vec<f32>,
        b: Vec<f32>,
    },
    Elementwise(fn(f32, f32) -> f32),
    Elu(f32),
    Relu,
    Tanh,
    Identity,
}

#[derive(Clone, Debug)]
struct Node {
    op: Op,
    inputs: Vec<String>,
    output: String,
}

/// A protobuf message's fields, in order: number, then a varint or bytes.
enum Field<'a> {
    Int(u64),
    Bytes(&'a [u8]),
}

fn fields(mut b: &[u8]) -> Result<Vec<(u32, Field<'_>)>, String> {
    fn varint(b: &mut &[u8]) -> Result<u64, String> {
        let mut v = 0u64;
        for shift in (0..64).step_by(7) {
            let (&byte, rest) = b.split_first().ok_or("the ONNX file is truncated")?;
            *b = rest;
            v |= u64::from(byte & 0x7f) << shift;
            if byte < 0x80 {
                return Ok(v);
            }
        }
        Err("an ONNX varint is too long".into())
    }
    let mut out = Vec::new();
    while !b.is_empty() {
        let key = varint(&mut b)?;
        let number = (key >> 3) as u32;
        let field = match key & 7 {
            0 => Field::Int(varint(&mut b)?),
            1 | 5 => {
                let n = if key & 7 == 1 { 8 } else { 4 };
                let (v, rest) = b.split_at_checked(n).ok_or("the ONNX file is truncated")?;
                b = rest;
                let mut x = [0u8; 8];
                x[..n].copy_from_slice(v);
                Field::Int(u64::from_le_bytes(x))
            }
            2 => {
                let n = usize::try_from(varint(&mut b)?).map_err(|e| e.to_string())?;
                let (v, rest) = b.split_at_checked(n).ok_or("the ONNX file is truncated")?;
                b = rest;
                Field::Bytes(v)
            }
            w => return Err(format!("ONNX wire type {w} is not read")),
        };
        out.push((number, field));
    }
    Ok(out)
}

fn text(b: &[u8]) -> Result<String, String> {
    String::from_utf8(b.to_vec()).map_err(|_| "an ONNX string is not UTF-8".to_string())
}

/// A TensorProto of 32-bit floats: its name, dims and data.
fn tensor(b: &[u8]) -> Result<(String, Constant), String> {
    let (mut name, mut dims, mut kind, mut data) = (String::new(), Vec::new(), 0, Vec::new());
    for (n, f) in fields(b)? {
        match (n, f) {
            (1, Field::Int(d)) => dims.push(d as usize),
            (1, Field::Bytes(packed)) => {
                let mut p = packed;
                while !p.is_empty() {
                    let mut v = 0u64;
                    let mut shift = 0;
                    loop {
                        let (&byte, rest) = p.split_first().ok_or("a tensor's dims are cut")?;
                        p = rest;
                        v |= u64::from(byte & 0x7f) << shift;
                        shift += 7;
                        if byte < 0x80 {
                            break;
                        }
                    }
                    dims.push(v as usize);
                }
            }
            (2, Field::Int(k)) => kind = k,
            (4, Field::Bytes(raw)) | (9, Field::Bytes(raw)) => {
                data = raw
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|c| f32::from_le_bytes(*c))
                    .collect();
            }
            (8, Field::Bytes(s)) => name = text(s)?,
            _ => {}
        }
    }
    if kind != 1 {
        return Err(format!(
            "tensor {name} is not 32-bit float (ONNX type {kind})"
        ));
    }
    if data.len() != dims.iter().product::<usize>() {
        return Err(format!(
            "tensor {name} has {} numbers for dims {dims:?}",
            data.len()
        ));
    }
    Ok((name, Constant { dims, data }))
}

/// A ValueInfoProto's name and its last dimension.
fn value_info(b: &[u8]) -> Result<(String, usize), String> {
    let (mut name, mut width) = (String::new(), 0);
    for (n, f) in fields(b)? {
        match (n, f) {
            (1, Field::Bytes(s)) => name = text(s)?,
            // type (TypeProto) > tensor_type (1) > shape (2) > dim (1) > dim_value (1)
            (2, Field::Bytes(t)) => {
                for (n, f) in fields(t)? {
                    let (1, Field::Bytes(tt)) = (n, f) else {
                        continue;
                    };
                    for (n, f) in fields(tt)? {
                        let (2, Field::Bytes(shape)) = (n, f) else {
                            continue;
                        };
                        for (n, f) in fields(shape)? {
                            let (1, Field::Bytes(dim)) = (n, f) else {
                                continue;
                            };
                            for (n, f) in fields(dim)? {
                                if let (1, Field::Int(v)) = (n, f) {
                                    width = v as usize;
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    Ok((name, width))
}

/// An AttributeProto: its name, its float and its int.
fn attribute(b: &[u8]) -> Result<(String, Option<f32>, Option<i64>), String> {
    let (mut name, mut f, mut i) = (String::new(), None, None);
    for (n, v) in fields(b)? {
        match (n, v) {
            (1, Field::Bytes(s)) => name = text(s)?,
            (2, Field::Int(x)) => f = Some(f32::from_bits(x as u32)),
            (3, Field::Int(x)) => i = Some(x as i64),
            _ => {}
        }
    }
    Ok((name, f, i))
}

impl Onnx {
    /// The policy in an ONNX file's bytes.
    pub fn parse(bytes: &[u8]) -> Result<Onnx, String> {
        let mut metadata = BTreeMap::new();
        let mut graph = None;
        for (n, f) in fields(bytes)? {
            match (n, f) {
                (7, Field::Bytes(g)) => graph = Some(g),
                (14, Field::Bytes(kv)) => {
                    let (mut k, mut v) = (String::new(), String::new());
                    for (n, f) in fields(kv)? {
                        match (n, f) {
                            (1, Field::Bytes(s)) => k = text(s)?,
                            (2, Field::Bytes(s)) => v = text(s)?,
                            _ => {}
                        }
                    }
                    metadata.insert(k, v);
                }
                _ => {}
            }
        }
        let graph = graph.ok_or("the ONNX file has no graph")?;
        let (mut raw_nodes, mut constants, mut ins, mut outs) =
            (Vec::new(), BTreeMap::new(), Vec::new(), Vec::new());
        for (n, f) in fields(graph)? {
            match (n, f) {
                (1, Field::Bytes(node)) => raw_nodes.push(node),
                (5, Field::Bytes(t)) => {
                    let (name, c) = tensor(t)?;
                    constants.insert(name, c);
                }
                (11, Field::Bytes(v)) => ins.push(value_info(v)?),
                (12, Field::Bytes(v)) => outs.push(value_info(v)?),
                _ => {}
            }
        }
        // Graph inputs that are also initializers are constants.
        ins.retain(|(name, _)| !constants.contains_key(name));
        let ([(input, inputs)], [(output, outputs)]) = (ins.as_slice(), outs.as_slice()) else {
            return Err(format!(
                "the policy has {} inputs and {} outputs, not one each",
                ins.len(),
                outs.len()
            ));
        };
        let mut nodes = Vec::new();
        for raw in raw_nodes {
            let (mut inputs, mut out, mut op, mut attrs) =
                (Vec::new(), Vec::new(), String::new(), Vec::new());
            for (n, f) in fields(raw)? {
                match (n, f) {
                    (1, Field::Bytes(s)) => inputs.push(text(s)?),
                    (2, Field::Bytes(s)) => out.push(text(s)?),
                    (4, Field::Bytes(s)) => op = text(s)?,
                    (5, Field::Bytes(a)) => attrs.push(attribute(a)?),
                    _ => {}
                }
            }
            let [output] = out.as_slice() else {
                return Err(format!("{op} has {} outputs", out.len()));
            };
            let attr = |name: &str| attrs.iter().find(|a| a.0 == name);
            let float = |name: &str, d: f32| attr(name).and_then(|a| a.1).unwrap_or(d);
            let int = |name: &str, d: i64| attr(name).and_then(|a| a.2).unwrap_or(d);
            let constant = |i: usize| {
                inputs
                    .get(i)
                    .and_then(|n| constants.get(n))
                    .ok_or_else(|| format!("{op}'s input {i} is not a constant"))
            };
            let op = match op.as_str() {
                "Gemm" | "MatMul" => {
                    let w = constant(1)?;
                    let [a, b] = w.dims[..] else {
                        return Err(format!("{op}'s weights are not a matrix"));
                    };
                    let trans = op == "Gemm" && int("transB", 0) == 1;
                    if op == "Gemm"
                        && (float("alpha", 1.0) != 1.0
                            || float("beta", 1.0) != 1.0
                            || int("transA", 0) != 0)
                    {
                        return Err("a Gemm other than x·Wᵀ + b is not run".into());
                    }
                    // `[out, in]`.
                    let (o, k) = if trans { (a, b) } else { (b, a) };
                    let w = if trans {
                        w.data.clone()
                    } else {
                        (0..o)
                            .flat_map(|j| (0..k).map(move |i| (i, j)))
                            .map(|(i, j)| w.data[i * o + j])
                            .collect()
                    };
                    let b = match (op.as_str(), inputs.get(2)) {
                        ("Gemm", Some(_)) => constant(2)?.data.clone(),
                        _ => vec![0.0; o],
                    };
                    if b.len() != o {
                        return Err(format!(
                            "{op}'s bias has {} numbers for {o} outputs",
                            b.len()
                        ));
                    }
                    inputs.truncate(1);
                    Op::Linear { w, b }
                }
                "Add" => Op::Elementwise(|a, b| a + b),
                "Sub" => Op::Elementwise(|a, b| a - b),
                "Mul" => Op::Elementwise(|a, b| a * b),
                "Div" => Op::Elementwise(|a, b| a / b),
                "Elu" => Op::Elu(float("alpha", 1.0)),
                "Relu" => Op::Relu,
                "Tanh" => Op::Tanh,
                "Identity" => Op::Identity,
                other => return Err(format!("the ONNX node {other} is not run")),
            };
            nodes.push(Node {
                op,
                inputs,
                output: output.clone(),
            });
        }
        let onnx = Onnx {
            metadata,
            input: input.clone(),
            inputs: *inputs,
            output: output.clone(),
            outputs: *outputs,
            nodes,
            constants,
        };
        // A dry run: every node finds its inputs and the output its width.
        let y = onnx.run(&vec![0.0; onnx.inputs])?;
        if y.len() != onnx.outputs {
            return Err(format!(
                "the policy gives {} numbers, not {}",
                y.len(),
                onnx.outputs
            ));
        }
        Ok(onnx)
    }

    /// The metadata value at `key`, or why there is none.
    pub fn meta(&self, key: &str) -> Result<&str, String> {
        self.metadata
            .get(key)
            .map(String::as_str)
            .ok_or_else(|| format!("the policy's metadata has no {key}"))
    }

    /// The comma-separated numbers at `key`.
    pub fn numbers(&self, key: &str) -> Result<Vec<f64>, String> {
        self.meta(key)?
            .split(',')
            .map(|s| {
                s.trim()
                    .parse::<f64>()
                    .map_err(|e| format!("{key}: {s}: {e}"))
            })
            .collect()
    }

    /// The output for one input row.
    pub fn run(&self, x: &[f32]) -> Result<Vec<f32>, String> {
        if x.len() != self.inputs {
            return Err(format!(
                "the policy takes {} numbers, not {}",
                self.inputs,
                x.len()
            ));
        }
        let mut values: BTreeMap<&str, Vec<f32>> = BTreeMap::new();
        values.insert(&self.input, x.to_vec());
        for n in &self.nodes {
            let get = |i: usize| -> Result<&[f32], String> {
                let name = &n.inputs[i];
                values
                    .get(name.as_str())
                    .map(Vec::as_slice)
                    .or_else(|| self.constants.get(name).map(|c| c.data.as_slice()))
                    .ok_or_else(|| format!("{name} is used before it is made"))
            };
            let a = get(0)?;
            let y = match &n.op {
                Op::Linear { w, b } => {
                    if a.len() * b.len() != w.len() {
                        return Err(format!(
                            "{} numbers into a {}-wide layer",
                            a.len(),
                            w.len() / b.len()
                        ));
                    }
                    linear(a, 1, w, b)
                }
                Op::Elementwise(f) => {
                    let b = get(1)?;
                    match (a.len(), b.len()) {
                        (x, y) if x == y => a.iter().zip(b).map(|(p, q)| f(*p, *q)).collect(),
                        (_, 1) => a.iter().map(|p| f(*p, b[0])).collect(),
                        (1, _) => b.iter().map(|q| f(a[0], *q)).collect(),
                        (x, y) => return Err(format!("{x} numbers against {y}")),
                    }
                }
                Op::Elu(alpha) => a
                    .iter()
                    .map(|&v| if v > 0.0 { v } else { alpha * (exp(v) - 1.0) })
                    .collect(),
                Op::Relu => a.iter().map(|&v| v.max(0.0)).collect(),
                Op::Tanh => a
                    .iter()
                    .map(|&v| 1.0 - 2.0 / (exp(2.0 * v) + 1.0))
                    .collect(),
                Op::Identity => a.to_vec(),
            };
            values.insert(&n.output, y);
        }
        values
            .remove(self.output.as_str())
            .ok_or_else(|| format!("no node makes {}", self.output))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn varint(mut v: u64, out: &mut Vec<u8>) {
        while v >= 0x80 {
            out.push(v as u8 | 0x80);
            v >>= 7;
        }
        out.push(v as u8);
    }
    fn bytes(n: u64, b: &[u8], out: &mut Vec<u8>) {
        varint(n << 3 | 2, out);
        varint(b.len() as u64, out);
        out.extend_from_slice(b);
    }
    fn int(n: u64, v: u64, out: &mut Vec<u8>) {
        varint(n << 3, out);
        varint(v, out);
    }
    fn tensor(name: &str, dims: &[u64], data: &[f32]) -> Vec<u8> {
        let mut t = Vec::new();
        dims.iter().for_each(|d| int(1, *d, &mut t));
        int(2, 1, &mut t);
        bytes(8, name.as_bytes(), &mut t);
        let raw: Vec<u8> = data.iter().flat_map(|x| x.to_le_bytes()).collect();
        bytes(9, &raw, &mut t);
        t
    }
    fn node(op: &str, inputs: &[&str], output: &str, attrs: &[Vec<u8>]) -> Vec<u8> {
        let mut n = Vec::new();
        inputs.iter().for_each(|i| bytes(1, i.as_bytes(), &mut n));
        bytes(2, output.as_bytes(), &mut n);
        bytes(4, op.as_bytes(), &mut n);
        attrs.iter().for_each(|a| bytes(5, a, &mut n));
        n
    }
    fn value(name: &str, width: u64) -> Vec<u8> {
        let (mut dim, mut shape, mut tt, mut ty, mut v) = (vec![], vec![], vec![], vec![], vec![]);
        int(1, width, &mut dim);
        bytes(1, &dim, &mut shape);
        bytes(2, &shape, &mut tt);
        bytes(1, &tt, &mut ty);
        bytes(1, name.as_bytes(), &mut v);
        bytes(2, &ty, &mut v);
        v
    }

    /// MatMul with `[in, out]` weights, Elu with its alpha, Gemm with
    /// `transB`, and the metadata, as an exporter writes them.
    #[test]
    fn reads_and_runs_an_exported_network() {
        let mut alpha = Vec::new();
        bytes(1, b"alpha", &mut alpha);
        varint(2 << 3 | 5, &mut alpha);
        alpha.extend_from_slice(&0.5f32.to_le_bytes());
        let mut trans = Vec::new();
        bytes(1, b"transB", &mut trans);
        int(3, 1, &mut trans);
        let mut g = Vec::new();
        bytes(1, &node("MatMul", &["obs", "w"], "h", &[]), &mut g);
        bytes(1, &node("Elu", &["h"], "e", &[alpha]), &mut g);
        bytes(
            1,
            &node("Gemm", &["e", "w2", "b2"], "actions", &[trans]),
            &mut g,
        );
        bytes(
            5,
            &tensor("w", &[2, 3], &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]),
            &mut g,
        );
        bytes(5, &tensor("w2", &[1, 3], &[1.0, 2.0, 3.0]), &mut g);
        bytes(5, &tensor("b2", &[1], &[0.25]), &mut g);
        bytes(11, &value("obs", 2), &mut g);
        bytes(12, &value("actions", 1), &mut g);
        let (mut m, mut kv) = (Vec::new(), Vec::new());
        bytes(1, b"control_hz", &mut kv);
        bytes(2, b"60.0", &mut kv);
        bytes(7, &g, &mut m);
        bytes(14, &kv, &mut m);
        let p = Onnx::parse(&m).expect("the network");
        assert_eq!((p.inputs, p.outputs), (2, 1));
        assert_eq!(p.numbers("control_hz"), Ok(vec![60.0]));
        // [2, -1]·w = [-2, -1, 0]; Elu 0.5 gives 0.5·(e⁻² − 1), 0.5·(e⁻¹ − 1), 0;
        // then 1, 2, 3 and 0.25.
        let want = 0.5 * (0.135_335_28 - 1.0) + 2.0 * 0.5 * (0.367_879_44 - 1.0) + 0.25;
        let y = p.run(&[2.0, -1.0]).expect("a row");
        assert!((y[0] - want).abs() < 1e-6, "{} != {want}", y[0]);
        let mut bad = Vec::new();
        bytes(
            7,
            &{
                let mut g = Vec::new();
                bytes(1, &node("Softmax", &["obs"], "actions", &[]), &mut g);
                bytes(11, &value("obs", 2), &mut g);
                bytes(12, &value("actions", 2), &mut g);
                g
            },
            &mut bad,
        );
        assert!(Onnx::parse(&bad).is_err_and(|e| e.contains("Softmax")));
    }
}
