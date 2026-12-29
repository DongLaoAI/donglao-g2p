//! The neural pronunciation model for English words CMUdict does not cover: a port of `en/oov.py` (greedy decoding, one word at a time).

use std::collections::HashMap;

const SOURCE: &str = "abcdefghijklmnopqrstuvwxyz";
pub const MAX_LETTERS: usize = 40;
const BOS: usize = 1;
const EOS: usize = 2;
const BIN: &[u8] = include_bytes!("../../data/en/oov.bin");

struct Tensor {
    shape: Vec<usize>,
    data: Vec<f32>,
}

pub struct Model {
    w: HashMap<String, Tensor>,
    heads: usize,
    enc_layers: usize,
    dec_layers: usize,
    target: Vec<String>,
    out_bias: Vec<f32>,
    scale: f32,
    emb_t: Vec<f32>, // (d, vocab)
}

fn f16_to_f32(h: u16) -> f32 {
    let sign = ((h >> 15) & 1) as u32;
    let exp = ((h >> 10) & 0x1f) as u32;
    let frac = (h & 0x3ff) as u32;
    let bits = if exp == 0 {
        if frac == 0 {
            sign << 31
        } else {
            // subnormal: normalise
            let mut e = 127 - 15 + 1;
            let mut f = frac;
            while f & 0x400 == 0 {
                f <<= 1;
                e -= 1;
            }
            (sign << 31) | ((e as u32) << 23) | ((f & 0x3ff) << 13)
        }
    } else if exp == 31 {
        (sign << 31) | (0xff << 23) | (frac << 13)
    } else {
        (sign << 31) | ((exp + 127 - 15) << 23) | (frac << 13)
    };
    f32::from_bits(bits)
}

fn layer_norm(x: &[f32], weight: &[f32], bias: &[f32], out: &mut [f32]) {
    let n = x.len() as f32;
    let mean = x.iter().sum::<f32>() / n;
    let mut var = 0.0f32;
    for v in x {
        let c = v - mean;
        var += c * c;
    }
    var /= n;
    let denom = (var + 1e-5f32).sqrt();
    for i in 0..x.len() {
        out[i] = (x[i] - mean) / denom * weight[i] + bias[i];
    }
}

/// y = x @ w + b, with w stored (in, out).
fn linear(x: &[f32], w: &Tensor, b: &Tensor, out: &mut [f32]) {
    let (inp, outp) = (w.shape[0], w.shape[1]);
    out[..outp].copy_from_slice(&b.data[..outp]);
    // numpy computes x @ w first and adds the bias after: keep that order
    let mut acc = vec![0.0f32; outp];
    for (j, &xv) in x.iter().enumerate().take(inp) {
        let row = &w.data[j * outp..(j + 1) * outp];
        for k in 0..outp {
            acc[k] += xv * row[k];
        }
    }
    for k in 0..outp {
        out[k] = acc[k] + b.data[k];
    }
}

impl Model {
    pub fn load() -> Option<Model> {
        let data = BIN;
        if data.len() < 8 || &data[..4] != b"OOV1" {
            return None;
        }
        let hlen = u32::from_le_bytes(data[4..8].try_into().ok()?) as usize;
        let header: serde_json::Value = serde_json::from_slice(&data[8..8 + hlen]).ok()?;
        let body = &data[8 + hlen..];
        let config = &header["config"];
        let mut w = HashMap::new();
        for t in header["tensors"].as_array()? {
            let name = t[0].as_str()?.to_string();
            let shape: Vec<usize> = t[1]
                .as_array()?
                .iter()
                .map(|v| v.as_u64().unwrap() as usize)
                .collect();
            let offset = t[2].as_u64()? as usize;
            let count = t[3].as_u64()? as usize;
            let raw = &body[offset..offset + count * 2];
            let data = raw
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| f16_to_f32(u16::from_le_bytes([c[0], c[1]])))
                .collect();
            w.insert(name, Tensor { shape, data });
        }
        let heads = config["heads"].as_u64()? as usize;
        let target: Vec<String> = config["target"]
            .as_array()?
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        let mut out_bias = w.get("out_bias")?.data.clone();
        out_bias[0] = -1e9;
        out_bias[BOS] = -1e9;
        let q = w.get("enc.0.att.q.weight")?;
        let scale = (1.0f64 / ((q.shape[1] / heads) as f64).sqrt()) as f32;
        let emb = w.get("tgt_emb.weight")?;
        let (vocab, d) = (emb.shape[0], emb.shape[1]);
        let mut emb_t = vec![0.0f32; d * vocab];
        for v in 0..vocab {
            for k in 0..d {
                emb_t[k * vocab + v] = emb.data[v * d + k];
            }
        }
        Some(Model {
            heads,
            enc_layers: config["enc_layers"].as_u64()? as usize,
            dec_layers: config["dec_layers"].as_u64()? as usize,
            target,
            out_bias,
            scale,
            emb_t,
            w,
        })
    }

    fn t(&self, name: &str) -> &Tensor {
        &self.w[name]
    }

    fn lin(&self, x: &[f32], name: &str, out: &mut [f32]) {
        linear(
            x,
            self.t(&format!("{name}.weight")),
            self.t(&format!("{name}.bias")),
            out,
        );
    }

    fn ln(&self, x: &[f32], name: &str, out: &mut [f32]) {
        layer_norm(
            x,
            &self.t(&format!("{name}.weight")).data,
            &self.t(&format!("{name}.bias")).data,
            out,
        );
    }

    fn ffn(&self, x: &[f32], name: &str) -> Vec<f32> {
        let hidden = self.t(&format!("{name}.fc1.weight")).shape[1];
        let mut h = vec![0.0f32; hidden];
        self.lin(x, &format!("{name}.fc1"), &mut h);
        for v in h.iter_mut() {
            *v = v.max(0.0);
        }
        let mut out = vec![0.0f32; x.len()];
        self.lin(&h, &format!("{name}.fc2"), &mut out);
        out
    }

    /// Multi-head attention for rows of q against `n` keys/values (each `d` wide): returns (m, d).
    fn attend(&self, q: &[f32], k: &[f32], v: &[f32], m: usize, n: usize, d: usize) -> Vec<f32> {
        let h = self.heads;
        let dh = d / h;
        let mut out = vec![0.0f32; m * d];
        for head in 0..h {
            for i in 0..m {
                let qi = &q[i * d + head * dh..i * d + (head + 1) * dh];
                let mut scores = vec![0.0f32; n];
                for (j, s) in scores.iter_mut().enumerate() {
                    let kj = &k[j * d + head * dh..j * d + (head + 1) * dh];
                    let mut acc = 0.0f32;
                    for t in 0..dh {
                        acc += qi[t] * kj[t];
                    }
                    *s = acc * self.scale;
                }
                let max = scores.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
                let mut sum = 0.0f32;
                for s in scores.iter_mut() {
                    *s = (*s - max).exp();
                    sum += *s;
                }
                for s in scores.iter_mut() {
                    *s /= sum;
                }
                let o = &mut out[i * d + head * dh..i * d + (head + 1) * dh];
                for (j, p) in scores.iter().enumerate() {
                    let vj = &v[j * d + head * dh..j * d + (head + 1) * dh];
                    for t in 0..dh {
                        o[t] += p * vj[t];
                    }
                }
            }
        }
        out
    }

    fn encode(&self, ids: &[usize]) -> (Vec<f32>, usize) {
        let n = ids.len();
        let emb = self.t("src_emb.weight");
        let pos = self.t("src_pos.weight");
        let d = emb.shape[1];
        let mut x = vec![0.0f32; n * d];
        for (i, id) in ids.iter().enumerate() {
            for k in 0..d {
                x[i * d + k] = emb.data[id * d + k] + pos.data[i * d + k];
            }
        }
        for layer in 0..self.enc_layers {
            let p = format!("enc.{layer}.");
            let mut normed = vec![0.0f32; n * d];
            for i in 0..n {
                self.ln(
                    &x[i * d..(i + 1) * d],
                    &format!("{p}ln1"),
                    &mut normed[i * d..(i + 1) * d],
                );
            }
            let (mut q, mut k, mut v) = (
                vec![0.0f32; n * d],
                vec![0.0f32; n * d],
                vec![0.0f32; n * d],
            );
            for i in 0..n {
                let row = &normed[i * d..(i + 1) * d];
                self.lin(row, &format!("{p}att.q"), &mut q[i * d..(i + 1) * d]);
                self.lin(row, &format!("{p}att.k"), &mut k[i * d..(i + 1) * d]);
                self.lin(row, &format!("{p}att.v"), &mut v[i * d..(i + 1) * d]);
            }
            let att = self.attend(&q, &k, &v, n, n, d);
            for i in 0..n {
                let mut o = vec![0.0f32; d];
                self.lin(&att[i * d..(i + 1) * d], &format!("{p}att.o"), &mut o);
                for t in 0..d {
                    x[i * d + t] += o[t];
                }
                let mut nm = vec![0.0f32; d];
                self.ln(&x[i * d..(i + 1) * d], &format!("{p}ln2"), &mut nm);
                let f = self.ffn(&nm, &format!("{p}ffn"));
                for t in 0..d {
                    x[i * d + t] += f[t];
                }
            }
        }
        let mut out = vec![0.0f32; n * d];
        for i in 0..n {
            self.ln(
                &x[i * d..(i + 1) * d],
                "enc_ln",
                &mut out[i * d..(i + 1) * d],
            );
        }
        (out, d)
    }

    /// ARPAbet symbols with stress digits for a lower-case a-z word, or None when the word is empty, too long or not a-z.
    pub fn predict(&self, word: &str) -> Option<Vec<String>> {
        if word.is_empty() || word.chars().count() > MAX_LETTERS {
            return None;
        }
        let mut ids = Vec::new();
        for c in word.chars() {
            ids.push(SOURCE.find(c)? + 1);
        }
        let n = ids.len();
        let (memory, d) = self.encode(&ids);
        let mut cross: Vec<(Vec<f32>, Vec<f32>)> = Vec::new();
        for layer in 0..self.dec_layers {
            let (mut k, mut v) = (vec![0.0f32; n * d], vec![0.0f32; n * d]);
            for i in 0..n {
                self.lin(
                    &memory[i * d..(i + 1) * d],
                    &format!("dec.{layer}.cross.k"),
                    &mut k[i * d..(i + 1) * d],
                );
                self.lin(
                    &memory[i * d..(i + 1) * d],
                    &format!("dec.{layer}.cross.v"),
                    &mut v[i * d..(i + 1) * d],
                );
            }
            cross.push((k, v));
        }
        let steps = 2 * n + 4;
        let mut keys: Vec<Vec<f32>> = (0..self.dec_layers)
            .map(|_| vec![0.0f32; steps * d])
            .collect();
        let mut values: Vec<Vec<f32>> = (0..self.dec_layers)
            .map(|_| vec![0.0f32; steps * d])
            .collect();
        let emb = self.t("tgt_emb.weight");
        let pos = self.t("tgt_pos.weight");
        let vocab = emb.shape[0];
        let mut token = BOS;
        let mut out: Vec<String> = Vec::new();
        for t in 0..steps {
            let mut x: Vec<f32> = (0..d)
                .map(|k| emb.data[token * d + k] + pos.data[t * d + k])
                .collect();
            for layer in 0..self.dec_layers {
                let p = format!("dec.{layer}.");
                let mut nm = vec![0.0f32; d];
                self.ln(&x, &format!("{p}ln1"), &mut nm);
                let (mut q, mut k, mut v) = (vec![0.0f32; d], vec![0.0f32; d], vec![0.0f32; d]);
                self.lin(&nm, &format!("{p}self.q"), &mut q);
                self.lin(&nm, &format!("{p}self.k"), &mut k);
                self.lin(&nm, &format!("{p}self.v"), &mut v);
                keys[layer][t * d..(t + 1) * d].copy_from_slice(&k);
                values[layer][t * d..(t + 1) * d].copy_from_slice(&v);
                let att = self.attend(&q, &keys[layer], &values[layer], 1, t + 1, d);
                let mut o = vec![0.0f32; d];
                self.lin(&att, &format!("{p}self.o"), &mut o);
                for k in 0..d {
                    x[k] += o[k];
                }
                self.ln(&x, &format!("{p}ln2"), &mut nm);
                let mut cq = vec![0.0f32; d];
                self.lin(&nm, &format!("{p}cross.q"), &mut cq);
                let att = self.attend(&cq, &cross[layer].0, &cross[layer].1, 1, n, d);
                self.lin(&att, &format!("{p}cross.o"), &mut o);
                for k in 0..d {
                    x[k] += o[k];
                }
                self.ln(&x, &format!("{p}ln3"), &mut nm);
                let f = self.ffn(&nm, &format!("{p}ffn"));
                for k in 0..d {
                    x[k] += f[k];
                }
            }
            let mut fin = vec![0.0f32; d];
            self.ln(&x, "dec_ln", &mut fin);
            let mut best = 0usize;
            let mut best_v = f32::NEG_INFINITY;
            for v in 0..vocab {
                let mut acc = 0.0f32;
                for (k, &f) in fin.iter().enumerate().take(d) {
                    acc += f * self.emb_t[k * vocab + v];
                }
                let logit = acc + self.out_bias[v];
                if logit > best_v {
                    best_v = logit;
                    best = v;
                }
            }
            token = best;
            if token == EOS {
                break;
            }
            out.push(self.target[token].clone());
        }
        if out.is_empty() { None } else { Some(out) }
    }
}
