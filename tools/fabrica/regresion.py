"""Impide esconder regresiones: tests borrados, apagados o cambiados sin estar en la spec.

Uso:
  python regresion.py diff --base main [--head HEAD] [--spec docs/changes/<slug>/spec.md] [--repo .]
  python regresion.py comparar <tests_principal.txt> <tests_rama.txt> [--spec <spec.md>]

`diff` lee `git diff <base>...<head>` y falla si la rama:
  - borra o renombra un archivo de test,
  - modifica un archivo de test existente,
  - borra una función `#[test]` de Rust de un archivo que no es de test (`src/**/*.rs`, con sus
    `#[cfg(test)] mod`), salvo que el mismo nombre reaparezca en otro archivo del diff,
  - añade un marcador que apaga tests (skip, xfail, only, ignore) en cualquier archivo (los de
    JS/TS, solo en archivos JS/TS),
salvo que la ruta esté listada en la sección "## Tests existentes que cambian" de la spec.

`comparar` recibe dos listas de ids de test (una por línea, la salida de listar tests en la rama
principal y en la rama de integración) y falla si desaparece un test que la spec no lista. Un id de
cargo (`paquete/tipo:objetivo::modulo::test`) se traduce a los archivos que pueden contenerlo
(`crates/<paquete>/src/modulo.rs`, `.../modulo/mod.rs`, `tests/<objetivo>.rs`...) antes de cotejarlo.

Salida: 0 sin regresión, 1 regresión, 2 uso o entrada inválida.
Solo lee texto: no ejecuta nada que venga del diff.
"""
from __future__ import annotations

import argparse
import bisect
import fnmatch
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path

SECCION = "tests existentes que cambian"

PATRONES_TEST = [
    "test_*.py", "*_test.py", "tests.py", "conftest.py", "*/tests/*", "tests/*", "*/test/*", "test/*",
    "*/__tests__/*", "__tests__/*",
    "*.test.ts", "*.test.tsx", "*.test.js", "*.test.jsx", "*.test.mts", "*.test.cts",
    "*.spec.ts", "*.spec.tsx", "*.spec.js", "*.spec.jsx",
    "*_test.rs", "tests.rs", "*_test.go", "*Tests.cs", "*Test.cs",
]

# Sin "@": también atrapa `pytestmark = pytest.mark.skip` y `item.add_marker(pytest.mark.skip(...))`.
MARCADORES = [
    (re.compile(r"\bpytest\.mark\.(skip|skipif|xfail)\b"), "pytest skip/xfail"),
    (re.compile(r"\bpytest\.(skip|xfail)\s*\("), "pytest.skip()/xfail()"),
    (re.compile(r"@unittest\.(skip|skipIf|skipUnless|expectedFailure)\b"), "unittest skip"),
    (re.compile(r"\b(it|test|describe|context|suite)\.(skip|only|todo|fixme)\s*\("), "JS/TS skip/only"),
    # Una llamada a método (`cam.fit(`) no es la función global de Jasmine/Jest.
    (re.compile(r"(?<![.$\w])(xit|xtest|xdescribe|fit|fdescribe)\s*\("), "JS/TS xit/fit"),
    (re.compile(r"#\[\s*ignore\b"), "Rust #[ignore]"),
    (re.compile(r"\bt\.Skip(Now|f)?\s*\("), "Go t.Skip"),
    (re.compile(r"\[\s*(Fact|Theory|Test|TestMethod)\s*\(\s*Skip\s*="), "C# Skip="),
    (re.compile(r"\[\s*Ignore\b"), "C# [Ignore]"),
]
# En un archivo nuevo un skip puede ser legítimo; un "solo este test" nunca lo es.
SOLO = {"JS/TS skip/only", "JS/TS xit/fit"}
RE_SOLO = re.compile(r"\b(it|test|describe|context|suite)\.only\s*\(|(?<![.$\w])(fit|fdescribe)\s*\(")
# Los marcadores JS/TS solo cuentan en archivos JS/TS: en Rust o Python `fit(` es otra cosa.
JS_TS = {"JS/TS skip/only", "JS/TS xit/fit"}
EXT_JS_TS = (".js", ".jsx", ".mjs", ".cjs", ".ts", ".tsx", ".mts", ".cts", ".vue", ".svelte")
NO_CODIGO = (".md", ".txt", ".rst")


def es_test(ruta: str) -> bool:
    r = ruta.replace("\\", "/")
    nombre = r.rsplit("/", 1)[-1]
    return any(fnmatch.fnmatch(r, p) or fnmatch.fnmatch(nombre, p) for p in PATRONES_TEST)


# --- Rust: pruebas dentro de archivos que no son de test -------------------------------------------
# `#[test]`, `#[tokio::test]`, `#[test(...)]`; no `#[test_case]` ni `#[testing]`.
RE_ATRIB_TEST_RS = re.compile(r"#\[\s*(?:\w+\s*::\s*)*test\s*[\](]")
RE_CFG_TEST_RS = re.compile(r"#\[\s*cfg\s*\(\s*test\s*\)\s*\]")
RE_FN_RS = re.compile(r"\bfn\s+(\w+)")


def _rust_sin_literales(texto: str) -> str:
    """El texto con comentarios, cadenas y caracteres cambiados por espacios (saltos de línea
    intactos): así una llave dentro de `"{"` o de un comentario no cuenta al emparejar."""
    out, i, n = list(texto), 0, len(texto)

    def borrar(a: int, b: int) -> None:
        for k in range(a, min(b, n)):
            if out[k] != "\n":
                out[k] = " "

    while i < n:
        c = texto[i]
        if texto.startswith("//", i):
            fin = texto.find("\n", i)
            fin = n if fin < 0 else fin
            borrar(i, fin)
            i = fin
        elif texto.startswith("/*", i):
            prof, j = 1, i + 2
            while j < n and prof:
                if texto.startswith("/*", j):
                    prof, j = prof + 1, j + 2
                elif texto.startswith("*/", j):
                    prof, j = prof - 1, j + 2
                else:
                    j += 1
            borrar(i, j)
            i = j
        elif (c in "br" and (i == 0 or not (texto[i - 1].isalnum() or texto[i - 1] == "_"))
              and (m := re.match(r"b?r(#*)\"", texto[i:i + 300]))):
            cierre = '"' + m.group(1)
            fin = texto.find(cierre, i + m.end())
            fin = n if fin < 0 else fin + len(cierre)
            borrar(i, fin)
            i = fin
        elif c == '"':
            j = i + 1
            while j < n and texto[j] != '"':
                j += 2 if texto[j] == "\\" else 1
            borrar(i, j + 1)
            i = j + 1
        elif c == "'" and (m := re.match(r"'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F]+\}|.)|[^\\'\n])'", texto[i:i + 12])):
            borrar(i, i + m.end())
            i += m.end()
        else:
            i += 1
    return "".join(out)


def _bloque(limpio: str, desde: int) -> tuple[int, int] | None:
    """(inicio de la llave, fin) del bloque que abre el primer `{` tras `desde`; None si antes
    llega un `;` (un `mod x;` o un `use` con atributo)."""
    j, anidado = desde, 0  # un `;` dentro de () o [] (`-> [u8; 4]`) no cierra la firma
    while j < len(limpio) and not (limpio[j] == "{" or (limpio[j] == ";" and not anidado)):
        anidado += {"(": 1, "[": 1, ")": -1, "]": -1}.get(limpio[j], 0)
        j += 1
    if j >= len(limpio) or limpio[j] == ";":
        return None
    inicio, prof = j, 0
    while j < len(limpio):
        if limpio[j] == "{":
            prof += 1
        elif limpio[j] == "}":
            prof -= 1
            if not prof:
                return inicio, j
        j += 1
    return inicio, len(limpio) - 1


def regiones_de_prueba_rust(texto: str) -> list[tuple[int, int]]:
    """Líneas (1-based, inclusivas) de cada función `#[test]` y de cada bloque `#[cfg(test)]`,
    con los comentarios y atributos que las preceden."""
    limpio = _rust_sin_literales(texto)
    inicios = [0] + [k + 1 for k, ch in enumerate(texto) if ch == "\n"]
    lineas = texto.splitlines()
    salida = []
    for patron in (RE_ATRIB_TEST_RS, RE_CFG_TEST_RS):
        for m in patron.finditer(limpio):
            b = _bloque(limpio, m.end())
            if b is None:
                continue
            ini = bisect.bisect_right(inicios, m.start())
            fin = bisect.bisect_right(inicios, b[1])
            while ini > 1 and lineas[ini - 2].lstrip().startswith(("//", "#[")):
                ini -= 1
            salida.append((ini, fin))
    return sorted(salida)


def tests_rust(texto: str) -> Counter:
    """Nombres de las funciones `#[test]` del archivo (un Counter: el mismo nombre puede estar en
    dos módulos)."""
    limpio = _rust_sin_literales(texto)
    nombres: Counter = Counter()
    for m in RE_ATRIB_TEST_RS.finditer(limpio):
        f = RE_FN_RS.search(limpio, m.end())
        llave = limpio.find("{", m.end())
        if f and (llave < 0 or f.start() < llave):
            nombres[f.group(1)] += 1
    return nombres


def analizar_tests_rust(name_status: str, leer_base, leer_head, permitidos: list[str]) -> list[str]:
    """Funciones `#[test]` borradas de archivos `.rs` que no son de test (los de test ya los mira
    `analizar_nombres` por archivo). Un nombre que baja en un archivo y sube en otro del mismo diff
    se movió, no se borró. `leer_base`/`leer_head`: ruta -> texto."""
    antes: dict[str, Counter] = {}
    despues: dict[str, Counter] = {}
    for linea in name_status.splitlines():
        partes = linea.split("\t")
        if len(partes) < 2 or not partes[0]:
            continue
        estado, vieja = partes[0][0], partes[1]
        nueva = partes[2] if estado in ("R", "C") and len(partes) > 2 else vieja
        if estado != "A" and vieja.endswith(".rs"):
            antes[vieja] = tests_rust(leer_base(vieja))
        if estado != "D" and nueva.endswith(".rs"):
            despues[nueva] = tests_rust(leer_head(nueva))
    total_antes = sum(antes.values(), Counter())
    total_despues = sum(despues.values(), Counter())
    problemas = []
    for ruta, nombres in sorted(antes.items()):
        if es_test(ruta):
            continue
        quedan = despues.get(ruta, Counter())
        for nombre in sorted(nombres):
            if (quedan[nombre] < nombres[nombre] and total_despues[nombre] < total_antes[nombre]
                    and not permitido(f"{ruta}::{nombre}", permitidos)):
                problemas.append(f"test Rust borrado sin estar en la spec: {ruta}::{nombre}")
    return problemas


# --- ids de cargo -> archivos --------------------------------------------------------------------
RE_ID_CARGO = re.compile(r"^(?P<paq>[\w.-]+)/(?P<tipo>lib|bin|test|bench|example|doc):(?P<resto>.+)$")


def rutas_de_id_cargo(id_: str) -> tuple[str, list[str]] | None:
    """(paquete, archivos relativos al crate que pueden contener el test) de un id
    `paquete/tipo:objetivo::modulo::test` (el de `scripts/demo.ps1 -ListarTests`). Un doctest
    (`paquete/doc::ruta - (line N)`) da su ruta tal cual, relativa al repo. None si no es un id."""
    m = RE_ID_CARGO.match(id_.strip())
    if not m:
        return None
    paq, tipo, resto = m.group("paq"), m.group("tipo"), m.group("resto")
    if tipo == "doc":
        return "", [resto.lstrip(":").split(" - ")[0].strip().replace("\\", "/")]
    objetivo, *mods = resto.split("::")
    mods = mods[:-1]  # el último es el nombre del test
    if tipo == "lib":
        dirs, raices = ["src"], ["src/lib.rs"]
    elif tipo == "bin":
        dirs = ["src", f"src/bin/{objetivo}"]
        raices = ["src/main.rs", f"src/bin/{objetivo}.rs", f"src/bin/{objetivo}/main.rs"]
    else:
        carpeta = {"test": "tests", "bench": "benches", "example": "examples"}[tipo]
        dirs = [f"{carpeta}/{objetivo}"]
        raices = [f"{carpeta}/{objetivo}.rs", f"{carpeta}/{objetivo}/main.rs"]
    rutas = list(raices)
    for k in range(1, len(mods) + 1):
        sub = "/".join(mods[:k])
        rutas += [f"{d}/{sub}.rs" for d in dirs] + [f"{d}/{sub}/mod.rs" for d in dirs]
    return paq, rutas


def _id_cargo_permitido(id_: str, permitidos: list[str]) -> bool:
    traducido = rutas_de_id_cargo(id_)
    if traducido is None:
        return False
    paq, rutas = traducido
    nombre = id_.rsplit("::", 1)[-1]
    if not paq:  # doctest: la ruta ya es del repo
        return any(permitido(r, permitidos) for r in rutas)
    variantes = {paq, paq.replace("_", "-"), paq.replace("-", "_")}
    prefijos = {""}
    for p in permitidos:
        for v in variantes:
            k = p.find(v + "/")
            if k >= 0:
                prefijos.add(p[:k])
    completas = [f"{pre}{v}/{r}" for pre in prefijos for v in variantes for r in rutas] + rutas
    return any(permitido(f"{c}::{nombre}", permitidos) for c in completas)


def seccion(texto: str) -> str:
    """Texto de la sección '## Tests existentes que cambian'."""
    lineas, dentro = [], False
    for linea in texto.splitlines():
        if linea.startswith("#"):
            dentro = linea.lstrip("#").strip().lower().startswith(SECCION)
            continue
        if dentro:
            lineas.append(linea.rstrip())
    return "\n".join(l for l in lineas if l.strip())


def permitidos_de_spec(texto: str) -> list[str]:
    """Rutas o patrones de la sección, solo los escritos entre `backticks`."""
    return [c.strip().replace("\\", "/") for c in re.findall(r"`([^`]+)`", seccion(texto)) if c.strip()]


def permitido(ruta_o_id: str, permitidos: list[str]) -> bool:
    r = ruta_o_id.replace("\\", "/")
    return any(r == p or r.startswith(p.rstrip("/") + "/") or r.startswith(p + "::")
               or r.startswith(p + " > ") or fnmatch.fnmatch(r, p) for p in permitidos)


def _archivos_del_parche(parche: str):
    """Por archivo de destino: (es_nuevo, líneas añadidas, ¿quitó líneas?)."""
    salida: dict[str, list] = {}
    actual, nuevo = "", False
    for linea in parche.splitlines():
        if linea.startswith("diff --git"):
            actual, nuevo = "", False
        elif linea.startswith("--- "):
            nuevo = linea[4:].strip() == "/dev/null"
        elif linea.startswith("+++ "):
            destino = linea[4:].strip()
            actual = destino[2:] if destino.startswith("b/") else destino
            salida.setdefault(actual, [nuevo, [], False])
        elif actual and linea.startswith("+"):
            salida[actual][1].append(linea[1:])
        elif actual and linea.startswith("-"):
            salida[actual][2] = True
    return salida


def analizar_nombres(name_status: str, permitidos: list[str], parche: str = "") -> list[str]:
    """Salida de `git diff --name-status`. Un test modificado solo cuenta si quitó líneas:
    añadir tests a un archivo existente es libre; vaciar, cambiar o renombrar uno, no."""
    quito = {f for f, (_, _, q) in _archivos_del_parche(parche).items() if q} if parche else None
    problemas = []
    for linea in name_status.splitlines():
        partes = linea.split("\t")
        if len(partes) < 2 or not partes[0]:
            continue
        estado, ruta = partes[0][0], partes[1]
        if estado in ("A", "C") or not es_test(ruta) or permitido(ruta, permitidos):
            continue
        if estado == "M" and quito is not None and ruta.replace("\\", "/") not in quito:
            continue
        accion = {"D": "borrado", "R": "renombrado o movido", "M": "modificado"}.get(estado)
        if accion:
            problemas.append(f"test {accion} sin estar en la spec: {ruta}")
    return problemas


def analizar_parche(parche: str, permitidos: list[str]) -> list[str]:
    """Salida de `git diff -U0`: marcadores que apagan tests en líneas añadidas.
    En archivos nuevos solo cuenta "solo este test" (only, fit); en texto (.md) nada."""
    problemas = []
    for archivo, (nuevo, añadidas, _) in _archivos_del_parche(parche).items():
        if archivo.lower().endswith(NO_CODIGO) or permitido(archivo, permitidos):
            continue
        if archivo.rsplit("/", 1)[-1] == "conftest.py":
            nuevo = False  # un conftest nuevo apaga tests ajenos sin tocarlos
        es_nuevo = nuevo
        for linea in añadidas:
            for patron, nombre in MARCADORES:
                if nombre in JS_TS and not archivo.lower().endswith(EXT_JS_TS):
                    continue
                if not patron.search(linea):
                    continue
                if es_nuevo and not (nombre in SOLO and RE_SOLO.search(linea)):
                    break
                problemas.append(f"marcador que apaga tests ({nombre}) en {archivo}: {linea.strip()}")
                break
    return problemas


def spec_aprobada(repo: str, base: str, ruta_spec: str, head: str = "HEAD") -> tuple[str, list[str]]:
    """La spec contra la que se juzga es la aprobada, no la del árbol de trabajo: la de la rama
    principal si existe ahí, o la del primer commit de la rama que la añadió. Si la sección
    'Tests existentes que cambian' cambió después en la rama, es un problema."""
    rel = _git(repo, "ls-files", "--full-name", "--", ruta_spec).strip() or ruta_spec.replace("\\", "/")
    try:
        aprobada = _git(repo, "show", f"{base}:{rel}")
    except RuntimeError:
        commits = _git(repo, "log", "--diff-filter=A", "--format=%H", f"{base}..{head}", "--", rel).split()
        if not commits:
            raise RuntimeError(f"la spec {rel} no está en git: haz commit de la spec aprobada antes")
        aprobada = _git(repo, "show", f"{commits[-1]}:{rel}")
    actual = _git(repo, "show", f"{head}:{rel}")
    problemas = []
    if seccion(actual) != seccion(aprobada):
        problemas.append(f"la sección 'Tests existentes que cambian' de {rel} cambió después de "
                         "aprobarse: un cambio a esa lista vuelve a la puerta 1")
    return aprobada, problemas


def comparar_listas(principal: str, rama: str, permitidos: list[str]) -> list[str]:
    antes = {l.strip() for l in principal.splitlines() if l.strip()}
    despues = {l.strip() for l in rama.splitlines() if l.strip()}
    return [f"test desaparecido sin estar en la spec: {t}" for t in sorted(antes - despues)
            if not permitido(t, permitidos) and not _id_cargo_permitido(t, permitidos)]


def _git(repo: str, *args: str) -> str:
    r = subprocess.run(["git", "-C", repo, *args], capture_output=True, text=True,
                       encoding="utf-8", errors="replace")
    if r.returncode != 0:
        raise RuntimeError(r.stderr.strip() or f"git {' '.join(args)} falló")
    return r.stdout


def _leer(ruta: str | None) -> str:
    if not ruta:
        return ""
    return Path(ruta).read_text(encoding="utf-8")


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="Protección contra regresiones escondidas.")
    sub = ap.add_subparsers(dest="cmd", required=True)
    d = sub.add_parser("diff")
    d.add_argument("--base", required=True)
    d.add_argument("--head", default="HEAD", help="fin del rango (por omisión HEAD)")
    d.add_argument("--spec")
    d.add_argument("--repo", default=".")
    c = sub.add_parser("comparar")
    c.add_argument("principal")
    c.add_argument("rama")
    c.add_argument("--spec")
    c.add_argument("--base", help="con --spec: lee la spec aprobada desde git, como diff")
    c.add_argument("--repo", default=".")
    try:
        a = ap.parse_args(argv)
    except SystemExit as e:
        return 2 if e.code else 0
    try:
        problemas: list[str] = []
        texto_spec = ""
        head = getattr(a, "head", "HEAD")
        if a.spec and (a.cmd == "diff" or a.base):
            texto_spec, problemas = spec_aprobada(a.repo, a.base, a.spec, head)
        elif a.spec:
            texto_spec = _leer(a.spec)
        permitidos = permitidos_de_spec(texto_spec)
        if a.cmd == "diff":
            rango = f"{a.base}...{head}"
            parche = _git(a.repo, "diff", "-U0", "-M", rango)
            nombres = _git(a.repo, "diff", "--name-status", "-M", rango)
            fusion = _git(a.repo, "merge-base", a.base, head).strip()
            problemas += (analizar_nombres(nombres, permitidos, parche)
                          + analizar_tests_rust(nombres, lambda r: _git(a.repo, "show", f"{fusion}:{r}"),
                                                lambda r: _git(a.repo, "show", f"{head}:{r}"), permitidos)
                          + analizar_parche(parche, permitidos))
        else:
            problemas += comparar_listas(_leer(a.principal), _leer(a.rama), permitidos)
    except (OSError, UnicodeDecodeError, RuntimeError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 2
    for p in problemas:
        print(p)
    if problemas:
        print(f"REGRESIÓN: {len(problemas)} problema(s). Arréglalo o lístalo con motivo en la spec, "
              "sección 'Tests existentes que cambian'.")
        return 1
    print("sin regresión escondida")
    return 0


if __name__ == "__main__":
    sys.exit(main())
