use std::fs;
use glam::Vec3;
use crate::material::Material;
use crate::mesh::{PolyMesh, Triangle};

/// Reads only `v`, `vn`, and triangular `f` lines. Everything else is ignored.
pub fn load_obj(path: &str, material: Material) -> Result<PolyMesh, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("can't read {path}: {e}"))?;

    let mut vertices: Vec<Vec3> = Vec::new();
    let mut normals: Vec<Vec3> = Vec::new();
    let mut triangles: Vec<Triangle> = Vec::new();

    for (line_no, line) in text.lines().enumerate() {
        let mut parts = line.split_whitespace();
        match parts.next() {
            Some("v") => vertices.push(parse_vec3(&mut parts, line_no)?),
            Some("vn") => normals.push(parse_vec3(&mut parts, line_no)?.normalize()),
            Some("f") => {
                let tokens: Vec<&str> = parts.collect();
                if tokens.len() != 3 {
                    return Err(format!("line {}: only triangles are supported", line_no + 1));
                }

                let mut v = [0usize; 3];
                let mut n = [usize::MAX; 3];
                for (k, tok) in tokens.iter().enumerate() {
                    // Formats: "v", "v/vt", "v//vn", "v/vt/vn"
                    let fields: Vec<&str> = tok.split('/').collect();
                    v[k] = obj_index(fields[0], vertices.len(), line_no)?;
                    if fields.len() == 3 && !fields[2].is_empty() {
                        n[k] = obj_index(fields[2], normals.len(), line_no)?;
                    }
                }

                // No normals in this face: compute a face normal and use it for all 3 corners.
                if n.contains(&usize::MAX) {
                    let a = vertices[v[0]];
                    let b = vertices[v[1]];
                    let c = vertices[v[2]];
                    normals.push((b - a).cross(c - a).normalize());
                    let i = normals.len() - 1;
                    n = [i, i, i];
                }

                triangles.push(Triangle { v, n });
            }
            _ => {} // comments, groups, materials, etc.
        }
    }

    Ok(PolyMesh { vertices, normals, triangles, material })
}

fn parse_vec3(parts: &mut std::str::SplitWhitespace<'_>, line_no: usize) -> Result<Vec3, String> {
    let mut c = [0.0f32; 3];
    for k in 0..3 {
        let s = parts
            .next()
            .ok_or_else(|| format!("line {}: missing number", line_no + 1))?;
        c[k] = s
            .parse()
            .map_err(|_| format!("line {}: bad number '{}'", line_no + 1, s))?;
    }
    Ok(Vec3::new(c[0], c[1], c[2]))
}

/// OBJ indices start at 1. Negative indices count back from the end.
fn obj_index(s: &str, len: usize, line_no: usize) -> Result<usize, String> {
    let i: i64 = s
        .parse()
        .map_err(|_| format!("line {}: bad index '{}'", line_no + 1, s))?;
    let idx = if i > 0 { i - 1 } else { len as i64 + i };
    if idx < 0 || idx as usize >= len {
        return Err(format!("line {}: index {} out of range", line_no + 1, s));
    }
    Ok(idx as usize)
}