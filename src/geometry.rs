use serde_json::{Value as V, json};
use std::fmt::Write;
fn num(v: &V) -> Option<f64> {
    v.as_f64().filter(|x| x.abs() < 1e9)
}
pub fn glb(a: &V, name: &str) -> Option<Vec<u8>> {
    let b = &a["body"];
    let mut verts = Vec::new();
    let mut indices = Vec::new();
    if b["type"] == "box" {
        let [x, y, z, w, d, h] = ["x", "y", "z", "w", "d", "h"].map(|k| num(&b[k]));
        let (x, y, z, w, d, h) = (x?, y?, z?, w?, d?, h?);
        if w.min(d).min(h) <= 0. {
            return None;
        }
        for t in [z, z + h] {
            for (r, s) in [(x, y), (x + w, y), (x + w, y + d), (x, y + d)] {
                verts.push([r, s, t])
            }
        }
        indices.extend([
            0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5, 2, 3, 7, 2, 7,
            6, 3, 0, 4, 3, 4, 7,
        ]);
    } else {
        let p = b["positions"].as_array()?;
        let i = b["indices"].as_array()?;
        if p.is_empty()
            || i.is_empty()
            || p.len() % 3 != 0
            || i.len() % 3 != 0
            || i.len() > 600000
            || p.len() > 1400000
        {
            return None;
        }
        for t in p.chunks_exact(3) {
            verts.push([num(&t[0])?, num(&t[1])?, num(&t[2])?]);
        }
        for j in i {
            let k = j.as_u64()?;
            if k >= verts.len() as u64 {
                return None;
            }
            indices.push(k as u32)
        }
    }
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    let mut bin = Vec::with_capacity(verts.len() * 12 + indices.len() * 4);
    for &[x, y, z] in &verts {
        for (k, n) in [x, z, -y].iter().enumerate() {
            let v = (*n / 1000.) as f32;
            lo[k] = lo[k].min(v);
            hi[k] = hi[k].max(v);
            bin.extend(v.to_le_bytes())
        }
    }
    let off = bin.len();
    for i in &indices {
        bin.extend(i.to_le_bytes())
    }
    let doc = json!({"asset":{"version":"2.0","generator":"CraftShelf","copyright":a["license"].to_string()},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0,"name":name}],"meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":1}]}],"buffers":[{"byteLength":bin.len()}],"bufferViews":[{"buffer":0,"byteOffset":0,"byteLength":off},{"buffer":0,"byteOffset":off,"byteLength":bin.len()-off}],"accessors":[{"bufferView":0,"componentType":5126,"count":verts.len(),"type":"VEC3","min":lo,"max":hi},{"bufferView":1,"componentType":5125,"count":indices.len(),"type":"SCALAR"}]});
    let mut j = serde_json::to_vec(&doc).ok()?;
    while j.len() % 4 != 0 {
        j.push(32)
    }
    let len = 28 + j.len() + bin.len();
    if len > 8388608 {
        return None;
    }
    let mut out = Vec::with_capacity(len);
    for v in [0x46546c67, 2, len as u32, j.len() as u32, 0x4e4f534a] {
        out.extend(v.to_le_bytes())
    }
    out.extend(j);
    out.extend((bin.len() as u32).to_le_bytes());
    out.extend(*b"BIN\0");
    out.extend(bin);
    Some(out)
}
pub fn dxf(a: &V, name: &str) -> Option<Vec<u8>> {
    let mut s = format!(
        "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1015\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n8\n0\n2\n{name}\n70\n0\n10\n0\n20\n0\n30\n0\n3\n{name}\n"
    );
    let start = s.len();
    for e in a["plan"]["entities"].as_array()? {
        if s.len() > 8000000 {
            return None;
        }
        match e["type"].as_str()? {
            "line" => writeln!(
                s,
                "0\nLINE\n8\n0\n10\n{}\n20\n{}\n11\n{}\n21\n{}",
                num(&e["x1"])?,
                num(&e["y1"])?,
                num(&e["x2"])?,
                num(&e["y2"])?
            )
            .ok()?,
            "arc" | "circle" => {
                let arc = e["type"] == "arc";
                writeln!(
                    s,
                    "0\n{}\n8\n0\n10\n{}\n20\n{}\n40\n{}",
                    if arc { "ARC" } else { "CIRCLE" },
                    num(&e["x"])?,
                    num(&e["y"])?,
                    num(&e["r"])?
                )
                .ok()?;
                if arc {
                    writeln!(s, "50\n{}\n51\n{}", num(&e["a0"])?, num(&e["a1"])?).ok()?
                }
            }
            "poly" => {
                let pts = e["pts"].as_array()?;
                if pts.len() > 100000 {
                    return None;
                }
                writeln!(
                    s,
                    "0\nLWPOLYLINE\n100\nAcDbEntity\n8\n0\n100\nAcDbPolyline\n90\n{}\n70\n{}",
                    pts.len(),
                    (e["closed"] == true) as u8
                )
                .ok()?;
                for p in pts {
                    writeln!(
                        s,
                        "10\n{}\n20\n{}\n42\n{}",
                        num(&p[0])?,
                        num(&p[1])?,
                        num(&p[2]).unwrap_or(0.)
                    )
                    .ok()?
                }
            }
            _ => (),
        }
    }
    if s.len() == start || s.len() > 8000000 {
        return None;
    }
    writeln!(s,"0\nENDBLK\n8\n0\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nINSERT\n8\n0\n2\n{name}\n10\n0\n20\n0\n30\n0\n0\nENDSEC\n0\nEOF").ok()?;
    Some(s.replace('\n', "\r\n").into_bytes())
}
