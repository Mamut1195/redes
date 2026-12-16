"""Lint de documentos de la fábrica: lo que hoy solo cumplía el agente porque lo leía.

Uso:
  python documentos.py spec <spec.md> [--tickets <carpeta>]   antes de las puertas 1 y 2
  python documentos.py tests <spec.md> --base <principal> [--repo .]   compuerta de revisar
    (la sección Pruebas puede declarar 'Evidencia: <ruta> [(CA-NN, ...)]' para épicas de sondas;
    en Rust cuenta también una línea añadida dentro de un `#[test]` o un `#[cfg(test)]` de src/)
  python documentos.py agents [--repo .]                       en check
  python documentos.py huerfanos [--repo .]                    en check
  python documentos.py mediciones [--repo .]                   en check
    (cifra con unidad de tiempo, memoria o % en un documento vivo: evidencia, «sin verificar» o límite)

Salida: 0 sin problemas, 1 problemas, 2 uso o entrada inválida. Solo lee texto.
"""
from __future__ import annotations

import argparse
import bisect
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from regresion import _git, es_test, regiones_de_prueba_rust  # noqa: E402

SECCIONES_SPEC = ["Problema", "Solución", "Criterios de aceptación", "Calidad", "Pruebas", "Demo",
                  "Tests existentes que cambian", "Fuera de alcance"]
SECCIONES_AGENTS = ["Antes de dar algo por terminado", "Arquitectura", "Cuándo leer qué", "Avance"]
RE_CA = re.compile(r"\bCA-(\d{2,})\b")
# En un test el CA puede ir como CA-01, ca_01 o CA01 (un nombre de función no admite guion).
RE_CA_TEST = re.compile(r"(?<![A-Za-z])ca[-_ ]?0*(\d+)(?!\d)", re.I)
RE_PLACEHOLDER = re.compile(r"<[A-Za-zÁÉÍÓÚÑáéíóúñ¿][^<>\n]{2,}>")
RE_PRESUPUESTO = re.compile(r"Presupuesto:\s*<?(\d+)>?\s*líneas", re.I)
RE_RUTA = re.compile(r"[\w./-]+")
EXT_RUTA = re.compile(r"\.(md|py|ts|tsx|js|json|toml|yaml|yml|cfg|ini|rs|cs|ps1|sh|txt|jsonl)$")
PLANTILLAS = Path(__file__).resolve().parent.parent / "plantillas"


def marcadores_de_plantilla() -> set[str]:
    """Los `<...>` literales de las plantillas: solo esos cuentan como 'sin llenar'. Así un tipo
    genérico (`Result<A, B>`), una desigualdad o un enlace `<https://...>` no dan falso positivo."""
    salida: set[str] = set()
    for p in PLANTILLAS.glob("*.md"):
        salida |= set(RE_PLACEHOLDER.findall(p.read_text(encoding="utf-8")))
    return salida


DOCS_DE_CAMBIO = {"spec.md", "plan.md", "progress.md", "verify.md"}  # viven en docs/changes/<cambio>/


def sin_llenar(texto: str) -> list[str]:
    """Marcadores literales de las plantillas que siguen en el texto. Uno pegado a una ruta
    (`docs/changes/<carpeta>/progress.md`) es un patrón que se queda, no un hueco."""
    plantilla = marcadores_de_plantilla()
    salida = set()
    for m in RE_PLACEHOLDER.finditer(texto):
        antes = texto[m.start() - 1] if m.start() else " "
        despues = texto[m.end()] if m.end() < len(texto) else " "
        if m.group(0) in plantilla and "/" not in (antes, despues):
            salida.add(m.group(0))
    return sorted(salida)


def _sin_codigo(texto: str) -> str:
    """Quita bloques ``` y `código en línea` para no confundir ejemplos con contenido."""
    texto = re.sub(r"```.*?```", "", texto, flags=re.S)
    return re.sub(r"`[^`\n]*`", "", texto)


def secciones(texto: str) -> dict[str, str]:
    salida: dict[str, list[str]] = {}
    actual = None
    for linea in texto.splitlines():
        m = re.match(r"^##\s+(.*)$", linea)  # ### es contenido de la sección
        if m:
            actual = m.group(1).strip()
            salida.setdefault(actual, [])
        elif actual:
            salida[actual].append(linea)
    return {k: "\n".join(v).strip() for k, v in salida.items()}


def _busca(secs: dict[str, str], nombre: str) -> str | None:
    for k, v in secs.items():
        if k.lower().startswith(nombre.lower()):
            return v
    return None


def ca_definidos(texto: str) -> tuple[list[str], list[str]]:
    """CA-NN definidos al inicio de una viñeta en 'Criterios de aceptación'; y los repetidos."""
    crit = _busca(secciones(texto), "Criterios de aceptación") or ""
    ids = [f"CA-{m.group(1)}" for l in crit.splitlines()
           if (m := re.match(r"^\s*[-*]\s*(?:\[.\]\s*)?\**CA-(\d{2,})\b", l))]
    vistos, repetidos = set(), []
    for i in ids:
        if i in vistos:
            repetidos.append(i)
        vistos.add(i)
    return ids, repetidos


def revisar_spec(texto: str, tickets: str | None = None) -> list[str]:
    problemas = []
    secs = secciones(texto)
    for s in SECCIONES_SPEC:
        v = _busca(secs, s)
        if v is None:
            problemas.append(f"falta la sección '## {s}'")
        elif not v.strip():
            problemas.append(f"la sección '{s}' está vacía")
    if "[POR ACLARAR]" in texto:
        problemas.append("quedan [POR ACLARAR]: una spec con dudas abiertas no se aprueba")
    ids, repetidos = ca_definidos(texto)
    if not ids:
        problemas.append("no hay criterios con id: cada viñeta de 'Criterios de aceptación' empieza por CA-NN")
    problemas += [f"{i} está definido dos veces" for i in sorted(set(repetidos))]
    calidad = _busca(secs, "Calidad") or ""
    arq = next((l for l in calidad.splitlines() if re.match(r"^\s*[-*]\s*\**ARQ\b", l)), None)
    if arq is None:
        problemas.append("Calidad no tiene la línea ARQ")
    elif re.match(r"^\s*[-*]\s*\**ARQ\**\s*[:—-]?\**\s*[\"'«]?(no aplica|n/?a)\b", arq, re.I):
        problemas.append("ARQ nunca es 'no aplica': como mínimo 'sin reglas tocadas' y por qué")
    resto = sin_llenar(texto)
    if resto:
        problemas.append(f"quedan marcadores de plantilla sin llenar: {', '.join(resto[:5])}")
    if tickets is not None:
        cubre = "\n".join(l for l in tickets.splitlines() if "Cubre:" in l)
        faltan = [i for i in dict.fromkeys(ids) if not re.search(rf"\b{i}\b", cubre)]
        problemas += [f"{i} no lo cubre ningún ticket (escríbelo en 'Cubre:' del ticket)" for i in faltan]
    return problemas


def texto_tickets(spec: Path, carpeta: str | None) -> str | None:
    """Tickets de una carpeta, o la sección '## Tickets' de la spec en un cambio pequeño."""
    if carpeta:
        archivos = sorted(Path(carpeta).glob("*.md"))
        if not archivos:
            raise OSError(f"no hay tickets en {carpeta}")
        return "\n".join(a.read_text(encoding="utf-8") for a in archivos)
    return _busca(secciones(spec.read_text(encoding="utf-8")), "Tickets")


RE_EVIDENCIA = re.compile(r"^\s*[-*]?\s*Evidencia:\s*`?([^\s`(]+)`?\s*(?:\(([^)]*)\))?", re.M)


def evidencias_declaradas(texto_spec: str) -> list[tuple[str, list[str]]]:
    """Líneas 'Evidencia: <ruta> [(CA-NN, ...)]' de la sección Pruebas: archivo o carpeta (con /)
    cuya salida guardada prueba los CA. Sin lista, cuenta cada línea 'CA-NN OK' de la evidencia;
    con lista, esos CA cuentan si la ruta cambió en la rama (un documento que es la prueba)."""
    pruebas = _busca(secciones(texto_spec), "Pruebas") or ""
    return [(m.group(1), [f"CA-{n}" for n in RE_CA.findall(m.group(2) or "")])
            for m in RE_EVIDENCIA.finditer(pruebas)]


def _bajo(ruta: str, archivo: str) -> bool:
    return archivo == ruta or (ruta.endswith("/") and archivo.startswith(ruta))


RE_HUNK = re.compile(r"^@@ -\d+(?:,\d+)? \+(\d+)(?:,\d+)? @@")


def revisar_tests(texto_spec: str, parche: str, textos: dict[str, str] | None = None,
                  fuentes: dict[str, str] | None = None) -> list[str]:
    """Cada CA-NN de la spec aparece en una línea añadida de un archivo de test de la rama, o en la
    evidencia que la spec declara (solo archivos cambiados en la rama; `textos`: su contenido).
    Un `.rs` que no es de test (`src/**`) cuenta en las líneas que caen dentro de una función
    `#[test]` o de un bloque `#[cfg(test)]`; `fuentes`: su texto en la rama."""
    en_tests, actual, cambiados, n_linea, regiones = set(), "", set(), 0, []
    for linea in parche.splitlines():
        if linea.startswith("+++ "):
            dst = linea[4:].strip()
            actual = dst[2:] if dst.startswith("b/") else dst
            cambiados.add(actual)
            fuente = (fuentes or {}).get(actual) if actual.endswith(".rs") else None
            regiones = regiones_de_prueba_rust(fuente) if fuente else []
        elif m := RE_HUNK.match(linea):
            n_linea = int(m.group(1))
        elif linea.startswith("+"):
            if es_test(actual) or any(a <= n_linea <= b for a, b in regiones):
                en_tests.update(int(n) for n in RE_CA_TEST.findall(linea))
            n_linea += 1
        elif linea.startswith(" "):
            n_linea += 1
    for ruta, explicitos in evidencias_declaradas(texto_spec):
        tocados = [a for a in cambiados if _bajo(ruta, a)]
        if explicitos and tocados:
            en_tests.update(int(i[3:]) for i in explicitos)
        for a in tocados:
            for l in (textos or {}).get(a, "").splitlines():
                if m := re.match(r"^\s*CA-(\d{2,})\s+OK\b", l):
                    en_tests.add(int(m.group(1)))
    ids, _ = ca_definidos(texto_spec)
    return [f"{i} no lo nombra ningún test añadido en la rama (vale CA-01, ca_01 o CA01)"
            for i in dict.fromkeys(ids) if int(i[3:]) not in en_tests]


def revisar_agents(raiz: Path) -> list[str]:
    archivo = raiz / "AGENTS.md"
    if not archivo.exists():
        return ["no existe AGENTS.md en la raíz"]
    texto = archivo.read_text(encoding="utf-8")
    problemas = []
    m = RE_PRESUPUESTO.search(texto)
    presupuesto = int(m.group(1)) if m else 60
    n = len(texto.splitlines())
    if n > presupuesto:
        problemas.append(f"AGENTS.md tiene {n} líneas; el presupuesto es {presupuesto}. Poda o mueve a un documento enlazado")
    secs = secciones(texto)
    problemas += [f"AGENTS.md no tiene la sección '{s}'" for s in SECCIONES_AGENTS if _busca(secs, s) is None]
    nombres = {p.name for p in raiz.rglob("*") if p.is_file() and ".git" not in p.parts}
    for ruta in sorted(rutas_mencionadas(texto)):
        if "/" in ruta and not (raiz / ruta).exists():
            problemas.append(f"AGENTS.md enlaza {ruta}, que no existe")
        elif "/" not in ruta and ruta not in nombres:
            problemas.append(f"AGENTS.md nombra {ruta}, que no está en el repo")
    resto = sin_llenar(texto)
    if resto:
        problemas.append(f"AGENTS.md tiene marcadores de plantilla sin llenar: {', '.join(resto[:5])}")
    return problemas


def rutas_mencionadas(texto: str) -> set[str]:
    """Archivos que AGENTS.md nombra: tokens con extensión de archivo. Una unidad (`kN/m`) o una
    rama (`origin/main`) no tienen extensión y no cuentan; un nombre suelto (`ROADMAP.md`) se busca
    en todo el repo. `docs/changes/` es estado vivo o archivado y no se comprueba; lo que contiene
    `<...>` es un patrón, no un archivo."""
    salida = set()
    for linea in texto.splitlines():
        for tok in RE_RUTA.findall(re.sub(r"\S*<[^<>\n]*>\S*", " ", linea)):
            r = tok.rstrip(".:/").replace("\\", "/")
            r = r[2:] if r.startswith("./") else r
            if (not EXT_RUTA.search(r) or r.startswith(("http", "fabrica/", "docs/changes"))
                    or r in DOCS_DE_CAMBIO):
                continue
            salida.add(r)
    return salida


def revisar_huerfanos(raiz: Path) -> list[str]:
    """Todo documento de docs/ (salvo cambios y auditorías) y los .md de la raíz se alcanzan
    desde AGENTS.md siguiendo menciones; mencionar una carpeta alcanza todo lo que contiene."""
    candidatos = {p.relative_to(raiz).as_posix() for p in raiz.glob("*.md")}
    candidatos |= {p.relative_to(raiz).as_posix() for p in (raiz / "docs").rglob("*.md")
                   if not p.relative_to(raiz).as_posix().startswith(("docs/changes/", "docs/audits/"))}
    if "AGENTS.md" not in candidatos:
        return ["no existe AGENTS.md en la raíz"]
    alcanzados, pendientes = {"AGENTS.md"}, ["AGENTS.md"]
    for extra in ("CLAUDE.md", "README.md"):
        if extra in candidatos:
            alcanzados.add(extra)
    while pendientes:
        actual = pendientes.pop()
        texto = (raiz / actual).read_text(encoding="utf-8", errors="replace")
        for doc in candidatos - alcanzados:
            nombre = doc.rsplit("/", 1)[-1]
            carpeta = "docs/adr" if doc.startswith("docs/adr/") else None  # nombrar docs/adr alcanza los ADR
            por_carpeta = carpeta and re.search(rf"{re.escape(carpeta)}(/|\b)", texto)
            if doc in texto or nombre in texto or por_carpeta:
                alcanzados.add(doc)
                pendientes.append(doc)
    return [f"documento huérfano (nada lo enlaza desde AGENTS.md): {d}"
            for d in sorted(candidatos - alcanzados)]


# Cifra de medición: un número seguido de una unidad de tiempo, de memoria o de `%`; entre ambos puede
# haber espacios y marcas de negrita o cursiva (`*`, `_`), como «**21.0** s» o «__64__ MiB».
# Tras la unidad no puede seguir una letra ni un dígito, de cualquier alfabeto: «2 símbolos» no es «2 s».
RE_CIFRA = re.compile(r"(?<![^\W_])(?<![.,])\d+(?:[.,]\d+)?[\s*_]*"
                      r"(?:ms|s|min|B|KB|KiB|MB|MiB|GB|GiB|%)(?![^\W_])")
# Fin de frase: punto, cierre de interrogación o exclamación, o punto y coma, seguidos de un espacio o
# del fin del párrafo. Un punto entre dígitos («21.0») no va seguido de espacio y no corta la frase.
# Sin abreviaturas: «aprox. 3 s» son dos frases (spec 2026-12-13-lint-mediciones-por-frase).
RE_FIN_DE_FRASE = re.compile(r"[.?!;](?=\s|$)")
# Lista cerrada de palabras de límite (spec de la retro de la épica 1); ampliarla vuelve a la puerta 1.
# Solo en singular: el plural (plazos, límites) no está en la lista.
PALABRAS_DE_LIMITE = ["límite", "plazo", "máximo", "mínimo", "umbral", "corte", "presupuesto",
                      "timeout", "hasta"]
RE_LIMITE = re.compile(r"(?<!\w)(?:" + "|".join(PALABRAS_DE_LIMITE) + r")(?!\w)", re.I)
RE_SIN_VERIFICAR = re.compile(r"sin verificar", re.I)
RE_INICIO_BLOQUE = re.compile(r"^\s*(?:#|\||>|[-*+]\s|\d+[.)]\s|```)")


def unidades(texto: str) -> list[list[tuple[int, str]]]:
    """Agrupa las líneas en unidades lógicas: una viñeta o párrafo que sigue en la línea siguiente
    es la misma unidad. Una línea en blanco, un título, una fila de tabla, una cita, una viñeta nueva
    o una línea dentro de un bloque ``` empiezan unidad propia."""
    salida: list[list[tuple[int, str]]] = []
    actual: list[tuple[int, str]] | None = None
    en_bloque = False
    for n, linea in enumerate(texto.splitlines(), 1):
        if linea.lstrip().startswith("```"):
            en_bloque = not en_bloque
            salida.append([(n, linea)])
            actual = None
        elif en_bloque or not linea.strip() or linea.lstrip().startswith(("#", "|")):
            if linea.strip():
                salida.append([(n, linea)])
            actual = None
        elif actual is None or RE_INICIO_BLOQUE.match(linea):
            actual = [(n, linea)]
            salida.append(actual)
        else:
            actual.append((n, linea))
    return salida


def _exime(frase: str) -> bool:
    return "evidencia/" in frase or bool(RE_SIN_VERIFICAR.search(frase) or RE_LIMITE.search(frase))


def cifras_sin_respaldo(texto: str) -> list[tuple[int, str]]:
    """(línea, cifra) de cada cifra cuya frase no tiene evidencia, «sin verificar» ni palabra de
    límite. La frase se corta dentro de la unidad lógica (viñeta o párrafo, que puede ocupar varias
    líneas); lo que exime en una frase no exime las cifras de otra."""
    salida = []
    for unidad in unidades(texto):
        junta = " ".join(l for _, l in unidad)  # cada salto de línea cuenta como un espacio
        cortes = [m.end() for m in RE_FIN_DE_FRASE.finditer(junta)]
        limites = [0, *cortes, len(junta)]
        exime = [_exime(junta[a:b]) for a, b in zip(limites, limites[1:])]
        inicio = 0
        for n, linea in unidad:
            for m in RE_CIFRA.finditer(linea):
                if not exime[bisect.bisect_right(cortes, inicio + m.start())]:
                    salida.append((n, m.group(0)))
            inicio += len(linea) + 1
    return salida


def documentos_vivos(raiz: Path) -> list[Path]:
    """ADRs, docs/architecture/, el mapa de determinismo, y progress.md y verify.md de los cambios
    sin archivar."""
    docs = raiz / "docs"
    vivos = sorted((docs / "adr").glob("*.md")) + sorted((docs / "architecture").rglob("*.md"))
    vivos += [p for p in [docs / "fabrica" / "determinismo.md"] if p.is_file()]
    cambios = docs / "changes"
    if cambios.is_dir():
        for carpeta in sorted(c for c in cambios.iterdir() if c.is_dir() and c.name != "archive"):
            vivos += [p for p in (carpeta / "progress.md", carpeta / "verify.md") if p.is_file()]
    return vivos


def revisar_mediciones(raiz: Path) -> list[str]:
    problemas = []
    for doc in documentos_vivos(raiz):
        rel = doc.relative_to(raiz).as_posix()
        for n, cifra in cifras_sin_respaldo(doc.read_text(encoding="utf-8")):
            problemas.append(f"{rel}:{n}: cifra sin evidencia ni «sin verificar»: {cifra}")
    return problemas


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="Lint de documentos de la fábrica.")
    sub = ap.add_subparsers(dest="cmd", required=True)
    s = sub.add_parser("spec")
    s.add_argument("spec")
    s.add_argument("--tickets", help="carpeta de tickets; sin ella usa '## Tickets' de la spec si existe")
    s.add_argument("--cobertura", action="store_true", help="exige que cada CA esté en un ticket")
    t = sub.add_parser("tests")
    t.add_argument("spec")
    t.add_argument("--base", required=True)
    t.add_argument("--repo", default=".")
    for nombre in ("agents", "huerfanos", "mediciones"):
        x = sub.add_parser(nombre)
        x.add_argument("--repo", default=".")
    for flujo in (sys.stdout, sys.stderr):  # hooks y CI en Windows usan cp1252: sin esto, traceback
        if hasattr(flujo, "reconfigure"):
            flujo.reconfigure(encoding="utf-8", errors="replace")
    try:
        a = ap.parse_args(argv)
    except SystemExit as e:
        return 2 if e.code else 0
    try:
        if a.cmd == "spec":
            ruta = Path(a.spec)
            texto = ruta.read_text(encoding="utf-8")
            tickets = texto_tickets(ruta, a.tickets) if (a.tickets or a.cobertura) else None
            if a.cobertura and tickets is None:
                raise OSError("--cobertura sin --tickets y la spec no tiene '## Tickets'")
            problemas = revisar_spec(texto, tickets)
        elif a.cmd == "tests":
            texto = Path(a.spec).read_text(encoding="utf-8")
            parche = _git(a.repo, "diff", "-U0", f"{a.base}...HEAD")
            cambiados = [l[6:].strip() for l in parche.splitlines() if l.startswith("+++ b/")]
            rutas = [r for r, _ in evidencias_declaradas(texto)]
            textos = {c: _git(a.repo, "show", f"HEAD:{c}") for c in cambiados
                      if any(_bajo(r, c) for r in rutas)}
            fuentes = {c: _git(a.repo, "show", f"HEAD:{c}") for c in cambiados
                       if c.endswith(".rs") and not es_test(c)}
            problemas = revisar_tests(texto, parche, textos, fuentes)
        elif a.cmd == "agents":
            problemas = revisar_agents(Path(a.repo))
        elif a.cmd == "mediciones":
            problemas = revisar_mediciones(Path(a.repo))
        else:
            problemas = revisar_huerfanos(Path(a.repo))
    except (OSError, UnicodeDecodeError, RuntimeError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 2
    for p in problemas:
        print(p)
    print(f"{len(problemas)} problema(s)" if problemas else "documentos en orden")
    return 1 if problemas else 0


if __name__ == "__main__":
    sys.exit(main())
