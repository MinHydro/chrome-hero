#!/usr/bin/env python3
"""Turn the downloaded helmet OBJ into the file the renderer loads.

The CGTrader model is one object made of quads and a few n-gons, and the renderer reads
only triangles and picks a material by part name. This script:
  1. triangulates every face (quads: shorter diagonal; n-gons: ear clipping),
  2. splits the triangles into three named parts by the height of their center:
        dome         center y > DOME_Y                      -> matte dark   (name has "dome")
        mouth_black  center y < MOUTH_Y and z > MOUTH_Z      -> matte dark   (name has "black")
        shell        everything else                         -> gold mirror  (default branch)
Part names matter: scenes::helmet_material() chooses the material from them.

Usage:  python tools/prepare_helmet.py INPUT.obj OUTPUT.obj
Example: python tools/prepare_helmet.py assets/helmet/wirefamerender.obj assets/helmet/helmet_parts3.obj
Expected result for the CGTrader model: 4324 triangles = shell 1475 + dome 884 + mouth_black 1965.
"""
import sys

DOME_Y = 1.95    # triangles whose center is higher than this are the dome
MOUTH_Y = 1.05   # triangles whose center is lower than this ...
MOUTH_Z = -1.6   # ... and nearer the camera side than this are the mouth plate


def sub(a, b): return (a[0] - b[0], a[1] - b[1], a[2] - b[2])
def dot(a, b): return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
def cross(a, b): return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def triangulate(toks, pos):
    n = len(toks)
    if n == 3:
        return [toks]
    P = [pos(t) for t in toks]
    if n == 4:
        d = lambda a, b: dot(sub(a, b), sub(a, b))
        if d(P[0], P[2]) <= d(P[1], P[3]):
            return [[toks[0], toks[1], toks[2]], [toks[0], toks[2], toks[3]]]
        return [[toks[1], toks[2], toks[3]], [toks[1], toks[3], toks[0]]]
    # n-gon: Newell normal, then ear clipping (falls back to a fan if it gets stuck)
    N = [0.0, 0.0, 0.0]
    for i in range(n):
        a, b = P[i], P[(i + 1) % n]
        N[0] += (a[1] - b[1]) * (a[2] + b[2])
        N[1] += (a[2] - b[2]) * (a[0] + b[0])
        N[2] += (a[0] - b[0]) * (a[1] + b[1])

    def inside(p, a, b, c):
        return all(dot(cross(sub(v, u), sub(p, u)), N) >= 0 for u, v in ((a, b), (b, c), (c, a)))

    idx, out = list(range(n)), []
    while len(idx) > 3:
        for k in range(len(idx)):
            i0, i1, i2 = idx[k - 1], idx[k], idx[(k + 1) % len(idx)]
            a, b, c = P[i0], P[i1], P[i2]
            if dot(cross(sub(b, a), sub(c, b)), N) <= 0:
                continue
            if any(inside(P[j], a, b, c) for j in idx if j not in (i0, i1, i2)):
                continue
            out.append([toks[i0], toks[i1], toks[i2]])
            idx.pop(k)
            break
        else:
            return [[toks[0], toks[i], toks[i + 1]] for i in range(1, n - 1)]
    out.append([toks[i] for i in idx])
    return out


def main(src, dst):
    lines = open(src).read().split("\n")
    V = [tuple(map(float, l.split()[1:4])) for l in lines if l.startswith("v ")]
    pos = lambda tok: V[int(tok.split("/")[0]) - 1]
    header = [l for l in lines if l.startswith(("v ", "vn ", "vt "))]
    parts = {"shell": [], "dome": [], "mouth_black": []}
    for l in lines:
        if not l.startswith("f "):
            continue
        for tri in triangulate(l.split()[1:], pos):
            c = [sum(pos(t)[k] for t in tri) / 3 for k in range(3)]
            if c[1] > DOME_Y:
                name = "dome"
            elif c[1] < MOUTH_Y and c[2] > MOUTH_Z:
                name = "mouth_black"
            else:
                name = "shell"
            parts[name].append("f " + " ".join(tri))
    with open(dst, "w") as f:
        f.write("# helmet: triangulated and split into shell, dome, mouth_black\n")
        f.write("\n".join(header) + "\n")
        for name, faces in parts.items():
            f.write(f"o {name}\n" + "\n".join(faces) + "\n")
    print({k: len(v) for k, v in parts.items()}, "total", sum(len(v) for v in parts.values()))


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(sys.argv[1], sys.argv[2])
