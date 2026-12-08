use std::fs;
use glam::{Vec2, Vec3};
use crate::material::Material;
use crate::mesh::{PolyMesh, Triangle};

/// Everything read from an OBJ file: shared corner data plus the triangles of each named part.
pub struct ObjData {
    pub vertices: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    /// (part name, triangles). A part starts at an `o` or `g` line; a file with neither
    /// uses its `usemtl` name, and failing that the name "default".
    pub parts: Vec<(String, Vec<Triangle>)>,
    /// Texture coordinates (`vt` lines).
    pub texcoords: Vec<Vec2>,
    /// For each part (same order as `parts`), the texcoord indices of every triangle's corners.
    /// `usize::MAX` means the corner has no texture coordinate.
    pub part_uvs: Vec<Vec<[usize; 3]>>,
}

impl ObjData {
    /// One mesh per part. `material_for` picks each part's material from its name.
    pub fn into_meshes(self, material_for: impl Fn(&str) -> Material) -> Vec<PolyMesh> {
        let ObjData { vertices, normals, parts, texcoords, part_uvs } = self;
        parts
            .into_iter()
            .zip(part_uvs)
            .map(|((name, triangles), uv_idx)| {
                let mut mesh = PolyMesh::new(vertices.clone(), normals.clone(), triangles, material_for(&name));
                if !texcoords.is_empty() {
                    mesh.uvs = uv_idx
                        .iter()
                        .map(|ix| {
                            let uv = |k: usize| if ix[k] == usize::MAX { Vec2::ZERO } else { texcoords[ix[k]] };
                            [uv(0), uv(1), uv(2)]
                        })
                        .collect();
                }
                mesh
            })
            .collect()
    }

    #[cfg(test)]
    pub fn triangle_count(&self) -> usize {
        self.parts.iter().map(|(_, t)| t.len()).sum()
    }
}

/// Reads only `v`, `vn`, `vt`, `o`, `g`, `usemtl` and triangular `f` lines. Everything else is ignored.
pub fn parse_obj(text: &str) -> Result<ObjData, String> {
    let mut vertices: Vec<Vec3> = Vec::new();
    let mut normals: Vec<Vec3> = Vec::new();
    let mut parts: Vec<(String, Vec<Triangle>)> = Vec::new();
    let mut texcoords: Vec<Vec2> = Vec::new();
    let mut part_uvs: Vec<Vec<[usize; 3]>> = Vec::new();
    let mut group: Option<String> = None; // latest o / g name
    let mut material: Option<String> = None; // latest usemtl name

    for (line_no, line) in text.lines().enumerate() {
        let mut parts_iter = line.split_whitespace();
        match parts_iter.next() {
            Some("v") => vertices.push(parse_vec3(&mut parts_iter, line_no)?),
            Some("vn") => normals.push(parse_vec3(&mut parts_iter, line_no)?.normalize()),
            Some("vt") => {
                let mut c = [0.0f32; 2];
                for k in 0..2 {
                    let s = parts_iter.next().ok_or_else(|| format!("line {}: missing number", line_no + 1))?;
                    c[k] = s.parse().map_err(|_| format!("line {}: bad number '{}'", line_no + 1, s))?;
                }
                texcoords.push(Vec2::new(c[0], c[1]));
            }
            Some("o") | Some("g") => group = parts_iter.next().map(String::from),
            Some("usemtl") => material = parts_iter.next().map(String::from),
            Some("f") => {
                let tokens: Vec<&str> = parts_iter.collect();
                if tokens.len() != 3 {
                    return Err(format!(
                        "line {}: only triangles are supported (in Blender, export with 'Triangulated Mesh' ticked)",
                        line_no + 1
                    ));
                }

                let mut v = [0usize; 3];
                let mut n = [usize::MAX; 3];
                let mut t = [usize::MAX; 3];
                for (k, tok) in tokens.iter().enumerate() {
                    // Formats: "v", "v/vt", "v//vn", "v/vt/vn"
                    let fields: Vec<&str> = tok.split('/').collect();
                    v[k] = obj_index(fields[0], vertices.len(), line_no)?;
                    if fields.len() >= 2 && !fields[1].is_empty() {
                        t[k] = obj_index(fields[1], texcoords.len(), line_no)?;
                    }
                    if fields.len() == 3 && !fields[2].is_empty() {
                        n[k] = obj_index(fields[2], normals.len(), line_no)?;
                    }
                }

                // No normals in this face: compute a face normal and use it for all 3 corners.
                if n.contains(&usize::MAX) {
                    let a = vertices[v[0]];
                    let b = vertices[v[1]];
                    let c = vertices[v[2]];
                    let face_normal = (b - a).cross(c - a);
                    // A degenerate face has no direction; give it a harmless placeholder.
                    let face_normal = if face_normal.length_squared() > 0.0 { face_normal.normalize() } else { Vec3::Y };
                    normals.push(face_normal);
                    let i = normals.len() - 1;
                    n = [i, i, i];
                }

                let name = group.clone().or_else(|| material.clone()).unwrap_or_else(|| "default".to_string());
                let slot = match parts.iter().position(|(existing, _)| *existing == name) {
                    Some(i) => i,
                    None => {
                        parts.push((name, Vec::new()));
                        part_uvs.push(Vec::new());
                        parts.len() - 1
                    }
                };
                parts[slot].1.push(Triangle { v, n });
                part_uvs[slot].push(t);
            }
            _ => {} // comments, texture coordinates, smoothing groups, etc.
        }
    }

    Ok(ObjData { vertices, normals, parts, texcoords, part_uvs })
}

pub fn read_obj_file(path: &str) -> Result<ObjData, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("can't read {path}: {e}"))?;
    parse_obj(&text)
}

/// The whole file as one mesh with one material (parts are merged).
#[cfg(test)]
pub fn load_obj(path: &str, material: Material) -> Result<PolyMesh, String> {
    let data = read_obj_file(path)?;
    let triangles = data.parts.into_iter().flat_map(|(_, t)| t).collect();
    Ok(PolyMesh::new(data.vertices, data.normals, triangles, material))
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

#[cfg(test)]
mod tests {
    use super::*;

    const TWO_PARTS: &str = "\
# a square split into two named parts
v 0 0 0
v 1 0 0
v 1 1 0
v 0 1 0
o shell
f 1 2 3
o visor
f 1 3 4
o shell
f 1 2 4
";

    #[test]
    fn parts_are_named_and_triangles_grouped_even_when_a_name_returns() {
        let data = parse_obj(TWO_PARTS).unwrap();
        let names: Vec<&str> = data.parts.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["shell", "visor"]);
        assert_eq!(data.parts[0].1.len(), 2); // two shell triangles
        assert_eq!(data.parts[1].1.len(), 1);
        assert_eq!(data.vertices.len(), 4);
        assert_eq!(data.triangle_count(), 3);
    }

    #[test]
    fn missing_normals_become_face_normals() {
        let data = parse_obj("v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
        let tri = data.parts[0].1[0];
        assert!((data.normals[tri.n[0]] - Vec3::Z).length() < 1e-6);
    }

    #[test]
    fn given_normals_are_used_and_negative_indices_work() {
        let text = "v 0 0 0\nv 1 0 0\nv 0 1 0\nvn 0 0 5\nf 1//1 2//1 3//1\nf -3//-1 -2//-1 -1//-1\n";
        let data = parse_obj(text).unwrap();
        assert_eq!(data.normals.len(), 1);
        assert!((data.normals[0] - Vec3::Z).length() < 1e-6); // normalized
        assert_eq!(data.parts[0].1[1].v, [0, 1, 2]);
    }

    #[test]
    fn part_name_falls_back_to_the_material_then_to_default() {
        let a = parse_obj("v 0 0 0\nv 1 0 0\nv 0 1 0\nusemtl glassy\nf 1 2 3\n").unwrap();
        assert_eq!(a.parts[0].0, "glassy");
        let b = parse_obj("v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
        assert_eq!(b.parts[0].0, "default");
        // A group name wins over a material name.
        let c = parse_obj("v 0 0 0\nv 1 0 0\nv 0 1 0\no visor\nusemtl Material\nf 1 2 3\n").unwrap();
        assert_eq!(c.parts[0].0, "visor");
    }

    #[test]
    fn quads_are_rejected_with_a_helpful_message() {
        let err = parse_obj("v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf 1 2 3 4\n").err().unwrap();
        assert!(err.contains("line 5") && err.contains("triangles") && err.contains("Blender"), "{err}");
    }

    #[test]
    fn bad_numbers_and_indices_name_the_line() {
        assert!(parse_obj("v 0 x 0\n").err().unwrap().contains("line 1"));
        assert!(parse_obj("v 0 0 0\nf 1 2 3\n").err().unwrap().contains("out of range"));
        assert!(parse_obj("v 0 0\n").err().unwrap().contains("missing number"));
    }

    #[test]
    fn meshes_get_a_material_chosen_by_part_name() {
        let data = parse_obj(TWO_PARTS).unwrap();
        let meshes = data.into_meshes(|name| if name == "visor" { Material::glass(1.5, Vec3::ONE) } else { Material::chrome() });
        assert_eq!(meshes.len(), 2);
        assert!(!meshes[0].material.transparent); // shell
        assert!(meshes[1].material.transparent); // visor
    }

    #[test]
    fn loads_from_a_file_and_reports_a_missing_file() {
        let path = std::env::temp_dir().join(format!("chrome_hero_obj_{}.obj", std::process::id()));
        std::fs::write(&path, TWO_PARTS).unwrap();
        let mesh = load_obj(path.to_str().unwrap(), Material::chrome()).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(mesh.triangles.len(), 3);
        let err = load_obj("assets/not_here.obj", Material::chrome()).err().unwrap();
        assert!(err.contains("not_here.obj"), "{err}");
    }

    #[test]
    fn texture_coordinates_are_read_per_part() {
        let text = "v 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0 0\nvt 1 0\nvt 0 1\nvn 0 0 1\no a\nf 1/1/1 2/2/1 3/3/1\n";
        let data = parse_obj(text).unwrap();
        assert_eq!(data.texcoords.len(), 3);
        assert_eq!(data.part_uvs[0][0], [0, 1, 2]);
        let meshes = data.into_meshes(|_| Material::chrome());
        assert_eq!(meshes[0].uvs.len(), 1);
        assert_eq!(meshes[0].uvs[0][1], glam::Vec2::new(1.0, 0.0));
    }

    #[test]
    fn faces_without_uvs_still_load() {
        let data = parse_obj("v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
        assert_eq!(data.part_uvs[0][0], [usize::MAX; 3]);
        assert!(data.into_meshes(|_| Material::chrome())[0].uvs.is_empty());
    }
}
