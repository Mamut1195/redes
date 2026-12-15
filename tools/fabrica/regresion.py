"""Impide esconder regresiones: tests borrados, apagados o cambiados sin estar en la spec.

Uso:
  python regresion.py diff --base main [--spec docs/changes/<slug>/spec.md] [--repo .]
  python regresion.py comparar <tests_principal.txt> <tests_rama.txt> [--spec <spec.md>]

`diff` lee `git diff <base>...HEAD` y falla si la rama:
  - borra o renombra un archivo de test,
  - modifica un archivo de test existente,
  - añade un marcador que apaga tests (skip, xfail, only, ignore) en cualquier archivo,
salvo que la ruta esté listada en la sección "## Tests existentes que cambian" de la spec.

`comparar` recibe dos listas de ids de test (una por línea, la salida de listar tests en la rama
principal y en la rama de integración) y falla si desaparece un test que la spec no lista.

Salida: 0 sin regresión, 1 regresión, 2 uso o entrada inválida.
Solo lee texto: no ejecuta nada que venga del diff.
"""
from __future__ import annotations

import argparse
import fnmatch
import re
import subprocess
import sys
from pathlib import Path

SECCION = "tests existentes que cambian"

PATRONES_TEST = [
    "test_*.py", "*_test.py", "tests.py", "conftest.py", "*/tests/*", "tests/*", "*/test/*", "test/*",
    "*/__tests__/*", "__tests__/*",
    "*.test.ts", "*.test.tsx", "*.test.js", "*.test.jsx", "*.test.mts", "*.test.cts",
    "*.spec.ts", "*.spec.tsx", "*.spec.js", "*.spec.jsx",
    "*_test.rs", "*_test.go", "*Tests.cs", "*Test.cs",
]

# Sin "@": también atrapa `pytestmark = pytest.mark.skip` y `item.add_marker(pytest.mark.skip(...))`.
MARCADORES = [
    (re.compile(r"\bpytest\.mark\.(skip|skipif|xfail)\b"), "pytest skip/xfail"),
    (re.compile(r"\bpytest\.(skip|xfail)\s*\("), "pytest.skip()/xfail()"),
    (re.compile(r"@unittest\.(skip|skipIf|skipUnless|expectedFailure)\b"), "unittest skip"),
    (re.compile(r"\b(it|test|describe|context|suite)\.(skip|only|todo|fixme)\s*\("), "JS/TS skip/only"),
    (re.compile(r"\b(xit|xtest|xdescribe|fit|fdescribe)\s*\("), "JS/TS xit/fit"),
    (re.compile(r"#\[\s*ignore\b"), "Rust #[ignore]"),
    (re.compile(r"\bt\.Skip(Now|f)?\s*\("), "Go t.Skip"),
    (re.compile(r"\[\s*(Fact|Theory|Test|TestMethod)\s*\(\s*Skip\s*="), "C# Skip="),
    (re.compile(r"\[\s*Ignore\b"), "C# [Ignore]"),
]
# En un archivo nuevo un skip puede ser legítimo; un "solo este test" nunca lo es.
SOLO = {"JS/TS skip/only", "JS/TS xit/fit"}
RE_SOLO = re.compile(r"\b(it|test|describe|context|suite)\.only\s*\(|\b(fit|fdescribe)\s*\(")
NO_CODIGO = (".md", ".txt", ".rst")


def es_test(ruta: str) -> bool:
    r = ruta.replace("\\", "/")
    nombre = r.rsplit("/", 1)[-1]
    return any(fnmatch.fnmatch(r, p) or fnmatch.fnmatch(nombre, p) for p in PATRONES_TEST)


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
                if not patron.search(linea):
                    continue
                if es_nuevo and not (nombre in SOLO and RE_SOLO.search(linea)):
                    break
                problemas.append(f"marcador que apaga tests ({nombre}) en {archivo}: {linea.strip()}")
                break
    return problemas


def spec_aprobada(repo: str, base: str, ruta_spec: str) -> tuple[str, list[str]]:
    """La spec contra la que se juzga es la aprobada, no la del árbol de trabajo: la de la rama
    principal si existe ahí, o la del primer commit de la rama que la añadió. Si la sección
    'Tests existentes que cambian' cambió después en la rama, es un problema."""
    rel = _git(repo, "ls-files", "--full-name", "--", ruta_spec).strip() or ruta_spec.replace("\\", "/")
    try:
        aprobada = _git(repo, "show", f"{base}:{rel}")
    except RuntimeError:
        commits = _git(repo, "log", "--diff-filter=A", "--format=%H", f"{base}..HEAD", "--", rel).split()
        if not commits:
            raise RuntimeError(f"la spec {rel} no está en git: haz commit de la spec aprobada antes")
        aprobada = _git(repo, "show", f"{commits[-1]}:{rel}")
    actual = _git(repo, "show", f"HEAD:{rel}")
    problemas = []
    if seccion(actual) != seccion(aprobada):
        problemas.append(f"la sección 'Tests existentes que cambian' de {rel} cambió después de "
                         "aprobarse: un cambio a esa lista vuelve a la puerta 1")
    return aprobada, problemas


def comparar_listas(principal: str, rama: str, permitidos: list[str]) -> list[str]:
    antes = {l.strip() for l in principal.splitlines() if l.strip()}
    despues = {l.strip() for l in rama.splitlines() if l.strip()}
    return [f"test desaparecido sin estar en la spec: {t}"
            for t in sorted(antes - despues) if not permitido(t, permitidos)]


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
        if a.spec and (a.cmd == "diff" or a.base):
            texto_spec, problemas = spec_aprobada(a.repo, a.base, a.spec)
        elif a.spec:
            texto_spec = _leer(a.spec)
        permitidos = permitidos_de_spec(texto_spec)
        if a.cmd == "diff":
            rango = f"{a.base}...HEAD"
            parche = _git(a.repo, "diff", "-U0", "-M", rango)
            problemas += (analizar_nombres(_git(a.repo, "diff", "--name-status", "-M", rango),
                                           permitidos, parche)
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
