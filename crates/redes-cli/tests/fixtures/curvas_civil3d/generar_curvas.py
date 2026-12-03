"""Test fixture of F21-08, not a product adapter (D5): the contours of a made-up site as Civil 3D
exports them, and the `redes.topografia/1` an agent following
`skills/redes-ingesta/references/curvas.md` writes from them.

    python crates/redes-cli/tests/fixtures/curvas_civil3d/generar_curvas.py

writes, next to this script and byte for byte the same on every run:

- `curvas_civil3d.dxf`: index contours every 5 m as LWPOLYLINE with elevation (group 38) on
  `C-TOPO-MAJR`, their labels as TEXT on `C-TOPO-MAJR-LABL`, intermediate contours every 1 m as 3D
  POLYLINE (vertex Z) on `C-TOPO-MINR`, and the contour 2511 exploded with elevation 0 (the
  doubtful case the skill must ask about). A sharp valley (thalweg at x = 100 m) and a sharp ridge
  (crest at x = 300 m) on a slope that rises to the north: where a naive TIN makes flat terraces.
- `curvas_civil3d.topografia.json`: the translation, applying the skill's rules (part 2 reads the
  DXF it just wrote, it does not reuse the surface): every vertex a `quiebre` point with the
  contour's elevation, segments longer than DENSIFY_M split at the same elevation (a contour is at
  its elevation along its whole length: nothing is invented), each contour a breakline, labels
  checked against the elevation, the contour without elevation left out (the user's answer in the
  worked example) and no boundary (the drawing has none; the user confirmed it).

The site is an example made up for the test (no real survey).
"""

import json
import math
import os

HERE = os.path.dirname(os.path.abspath(__file__))
DXF_NAME = "curvas_civil3d.dxf"
JSON_NAME = "curvas_civil3d.topografia.json"

# Part 1: the drawing. Local metres from a UTM 17S origin (EPSG:32717).
E0, N0 = 761000.0, 9797000.0
WIDTH, DEPTH = 400.0, 300.0
BASE_Z = 2520.0
NORTH_SLOPE = 0.05
SIDE_SLOPE = 0.12
THALWEG_X, CREST_X = 100.0, 300.0
SHARPNESS_M = 8.0
INDEX_EVERY_M = 5
EXPLODED_LEVEL = 2511
SAMPLE_STEP_M = 0.5
SIMPLIFY_TOLERANCE_M = 0.10

# Part 2: the skill's choice for this drawing (see references/curvas.md §3).
DENSIFY_M = 5.0
MAJOR_LAYER, MINOR_LAYER, LABEL_LAYER = "C-TOPO-MAJR", "C-TOPO-MINR", "C-TOPO-MAJR-LABL"


def cross_profile(x):
    """Falls to the thalweg, rises to the crest, falls again: -s x + s S(thalweg) - s S(crest)."""
    s, r = SIDE_SLOPE, SHARPNESS_M
    return s * (-x + math.hypot(x - THALWEG_X, r) - math.hypot(x - CREST_X, r))


def contour_y(level, x):
    return (level - BASE_Z - cross_profile(x)) / NORTH_SLOPE


def crossing_x(level, x_in, x_out, edge):
    """The x between an inside and an outside sample where the contour meets y = edge."""
    for _ in range(80):
        mid = 0.5 * (x_in + x_out)
        inside = (contour_y(level, mid) - edge) * (contour_y(level, x_in) - edge) >= 0
        if inside:
            x_in = mid
        else:
            x_out = mid
    return 0.5 * (x_in + x_out)


def contour_pieces(level):
    """The contour inside the site, as runs of fine samples clipped exactly at y = 0 and y = DEPTH."""
    xs = [i * SAMPLE_STEP_M for i in range(int(WIDTH / SAMPLE_STEP_M) + 1)]
    pieces, run = [], []
    previous = None
    for x in xs:
        y = contour_y(level, x)
        inside = 0.0 <= y <= DEPTH
        if inside and not run and previous is not None:
            edge = 0.0 if contour_y(level, previous) < 0.0 else DEPTH
            xe = crossing_x(level, x, previous, edge)
            run.append((xe, edge))
        if inside:
            run.append((x, y))
        elif run:
            edge = 0.0 if y < 0.0 else DEPTH
            xe = crossing_x(level, previous, x, edge)
            run.append((xe, edge))
            pieces.append(run)
            run = []
        previous = x
    if run:
        pieces.append(run)
    return [simplified(p) for p in pieces if len(p) >= 2]


def simplified(points):
    """Douglas-Peucker: irregular vertices, short in the bends and long on the straights."""
    if len(points) < 3:
        return points
    (ax, ay), (bx, by) = points[0], points[-1]
    length = math.hypot(bx - ax, by - ay) or 1e-12
    far, far_i = -1.0, 0
    for i in range(1, len(points) - 1):
        px, py = points[i]
        d = abs((bx - ax) * (ay - py) - (ax - px) * (by - ay)) / length
        if d > far:
            far, far_i = d, i
    if far <= SIMPLIFY_TOLERANCE_M:
        return [points[0], points[-1]]
    return simplified(points[: far_i + 1])[:-1] + simplified(points[far_i:])


def levels():
    corners = [(x, y) for x in (0.0, WIDTH) for y in (0.0, DEPTH)]
    zs = [BASE_Z + cross_profile(x) + NORTH_SLOPE * y for x, y in corners]
    zs += [BASE_Z + cross_profile(THALWEG_X), BASE_Z + cross_profile(CREST_X) + NORTH_SLOPE * DEPTH]
    return range(math.ceil(min(zs)), math.floor(max(zs)) + 1)


def f(v):
    return f"{v:.3f}"


def write_dxf(path):
    out = ["0", "SECTION", "2", "HEADER", "9", "$ACADVER", "1", "AC1015", "9", "$INSUNITS",
           "70", "6", "0", "ENDSEC", "0", "SECTION", "2", "ENTITIES"]
    for level in levels():
        for piece in contour_pieces(level):
            plan = [(E0 + x, N0 + y) for x, y in piece]
            if level % INDEX_EVERY_M == 0:
                out += ["0", "LWPOLYLINE", "8", MAJOR_LAYER, "90", str(len(plan)), "70", "0",
                        "38", f(level)]
                for e, n in plan:
                    out += ["10", f(e), "20", f(n)]
                e, n = plan[len(plan) // 2]
                out += ["0", "TEXT", "8", LABEL_LAYER, "10", f(e), "20", f(n), "30", "0.000",
                        "40", "1.500", "1", str(level)]
            else:
                z = 0.0 if level == EXPLODED_LEVEL else float(level)
                out += ["0", "POLYLINE", "8", MINOR_LAYER, "66", "1", "70", "8"]
                for e, n in plan:
                    out += ["0", "VERTEX", "8", MINOR_LAYER, "10", f(e), "20", f(n), "30", f(z),
                            "70", "32"]
                out += ["0", "SEQEND", "8", MINOR_LAYER]
    out += ["0", "ENDSEC", "0", "EOF"]
    with open(path, "w", encoding="ascii", newline="\n") as fh:
        fh.write("\n".join(out) + "\n")


# Part 2: what the agent does with the DXF.


def read_entities(path):
    """(layer, elevation, vertices) per polyline, and the labels, from the group codes."""
    with open(path, encoding="ascii") as fh:
        lines = [l.rstrip("\n") for l in fh]
    pairs = [(int(lines[i].strip()), lines[i + 1].strip()) for i in range(0, len(lines) - 1, 2)]
    polylines, labels = [], []
    i = 0
    while i < len(pairs):
        code, value = pairs[i]
        if code == 0 and value == "LWPOLYLINE":
            layer, elevation, vertices = None, 0.0, []
            i += 1
            while pairs[i][0] != 0:
                c, v = pairs[i]
                if c == 8:
                    layer = v
                elif c == 38:
                    elevation = float(v)
                elif c == 10:
                    vertices.append([float(v), None])
                elif c == 20:
                    vertices[-1][1] = float(v)
                i += 1
            polylines.append((layer, [(e, n, elevation) for e, n in vertices]))
        elif code == 0 and value == "POLYLINE":
            layer, vertices = None, []
            i += 1
            while not (pairs[i][0] == 0 and pairs[i][1] == "SEQEND"):
                c, v = pairs[i]
                if c == 8 and layer is None:
                    layer = v
                elif c == 0 and v == "VERTEX":
                    vertices.append([None, None, None])
                elif c == 10:
                    vertices[-1][0] = float(v)
                elif c == 20:
                    vertices[-1][1] = float(v)
                elif c == 30:
                    vertices[-1][2] = float(v)
                i += 1
            polylines.append((layer, [tuple(v) for v in vertices]))
        elif code == 0 and value == "TEXT":
            e = n = None
            text = ""
            i += 1
            while pairs[i][0] != 0:
                c, v = pairs[i]
                if c == 10:
                    e = float(v)
                elif c == 20:
                    n = float(v)
                elif c == 1:
                    text = v
                i += 1
            labels.append((e, n, text))
        else:
            i += 1
    return polylines, labels


def densified(vertices):
    """Splits every segment longer than DENSIFY_M into equal parts, at the contour's elevation."""
    out = [vertices[0]]
    for (ae, an, az), (be, bn, _) in zip(vertices, vertices[1:]):
        parts = max(1, math.ceil(math.hypot(be - ae, bn - an) / DENSIFY_M))
        for k in range(1, parts + 1):
            t = k / parts
            out.append((ae + (be - ae) * t, an + (bn - an) * t, az))
    return out


def translate(dxf_path):
    polylines, labels = read_entities(dxf_path)
    points, breaklines, left_out = [], [], []
    seen = {}
    for layer, vertices in polylines:
        elevations = {round(z, 3) for _, _, z in vertices}
        if len(elevations) != 1:
            raise SystemExit(f"contour with mixed elevations {sorted(elevations)}: ask the user")
        z = elevations.pop()
        if z == 0.0:
            left_out.append(layer)
            continue
        index = layer == MAJOR_LAYER
        level = int(round(z))
        piece = seen.get(level, 0)
        seen[level] = piece + 1
        tag = f"{level}{'abcdefghij'[piece]}"
        kind = "maestra" if index else "intermedia"
        numbers = []
        for k, (e, n, _) in enumerate(densified(vertices), start=1):
            number = f"{tag}-{k:03d}"
            numbers.append(number)
            points.append({"numero": number, "e": round(e, 3), "n": round(n, 3), "z": z,
                           "descripcion": f"CURVA {level} {kind.upper()} ({layer})",
                           "clase": "quiebre"})
        breaklines.append({"descripcion": f"curva {level} {kind} ({layer})", "puntos": numbers})
    check_labels(labels, polylines)
    return {
        "schema": "redes.topografia/1",
        "nombre": "curvas-civil3d",
        "crs": "EPSG:32717",
        "datum_vertical": "no_declarado",
        "fuente": "Civil 3D, curvas de nivel (curvas_civil3d.dxf): maestras cada 5 m e intermedias cada 1 m; curva 2511 sin cota, fuera por decisión del usuario",
        "puntos": points,
        "quiebres": breaklines,
    }


def check_labels(labels, polylines):
    """Every index label names the elevation of the index contour it sits on."""
    majors = [vs for layer, vs in polylines if layer == MAJOR_LAYER]
    for e, n, text in labels:
        nearest = min(majors, key=lambda vs: min(math.hypot(e - a, n - b) for a, b, _ in vs))
        if float(text) != nearest[0][2]:
            raise SystemExit(f"label {text} at ({e}, {n}) does not match its contour: ask the user")


def one_item_per_line(survey):
    """Readable and diffable: the header fields, then one point and one breakline per line."""
    def dumps(v):
        return json.dumps(v, ensure_ascii=False, separators=(", ", ": "))

    head = [f"  {dumps(k)}: {dumps(v)}" for k, v in survey.items() if not isinstance(v, list)]
    lists = [
        f"  {dumps(k)}: [\n" + ",\n".join(f"    {dumps(item)}" for item in v) + "\n  ]"
        for k, v in survey.items()
        if isinstance(v, list)
    ]
    return "{\n" + ",\n".join(head + lists) + "\n}\n"


def main():
    dxf_path = os.path.join(HERE, DXF_NAME)
    write_dxf(dxf_path)
    survey = translate(dxf_path)
    with open(os.path.join(HERE, JSON_NAME), "w", encoding="utf-8", newline="\n") as fh:
        fh.write(one_item_per_line(survey))
    print(f"{len(survey['puntos'])} points, {len(survey['quiebres'])} contours")


if __name__ == "__main__":
    main()
