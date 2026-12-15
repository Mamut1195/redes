#!/usr/bin/env python3
"""Registro de hallazgos de la fábrica: valida, mide y avisa de clases repetidas.

Uso:
  hallazgos.py validar   <hallazgos.jsonl> <clases.md>
  hallazgos.py metricas  <hallazgos.jsonl> [--json]
  hallazgos.py repetidas <hallazgos.jsonl> [--umbral N]

Códigos de salida:
  0  todo bien
  1  hay líneas inválidas
  2  hay clases repetidas sin regla (toca retro)
  3  error de uso o de archivo

El registro es de solo añadir y tiene tres tipos de línea (formato en fabrica/plantillas/clases.md):
  hallazgo  {"id": ..., ...}            se escribe una vez
  cierre    {"cierra": "<id>", ...}     cambia el estado de un hallazgo ya escrito
  ronda     {"ronda_cerrada": N, ...}   deja constancia de cada ronda de revisión

Solo biblioteca estándar. No modifica ningún archivo.
"""
from __future__ import annotations

import argparse
import json
import re
import sys
from collections import Counter
from datetime import date
from pathlib import Path

CAMPOS = ("id", "fecha", "cambio", "ronda", "origen", "tipo", "dim", "clase",
          "sev", "detecto", "debio", "estado", "donde", "regla")
TEXTO = tuple(c for c in CAMPOS if c != "ronda")
ORIGEN = {"revision", "auditoria", "bug", "correccion", "ci"}
TIPO = {"comportamiento", "estructura", "forma"}
DIM = {"ARQ", "SEG", "DAT", "REN", "FIA", "PRU", "ING", "UX"}
SEV = {"bloqueante", "observacion", "preexistente"}
DETECTO = {"herramienta", "revisor-llm", "humano"}
DEBIO = {"spec", "plan", "construir", "check", "revisar"}
ESTADO = {"abierto", "cerrado", "descartado"}
ESTADO_CIERRE = {"cerrado", "descartado"}
VEREDICTO = {"APROBADO", "CAMBIOS REQUERIDOS", "ESCALAR"}

_CLASE = re.compile(r"^\s*[-*|]\s*`([a-z]+/[a-z0-9-]+)`")
_COLA_ID = re.compile(r"^(ARQ|SEG|DAT|REN|FIA|PRU|ING|UX|FOR)-\d{2,}$")

Registro = tuple[int, dict]


def leer_clases(texto: str) -> set[str]:
    """Clases declaradas en clases.md: líneas de lista o tabla que empiezan con `grupo/nombre`."""
    return {m.group(1) for linea in texto.splitlines() if (m := _CLASE.match(linea))}


def leer_hallazgos(texto: str) -> tuple[list[Registro], list[str]]:
    """Devuelve (número de línea, objeto) de cada línea y los errores de lectura.

    Ignora líneas vacías y las que empiezan con #."""
    registros: list[Registro] = []
    errores: list[str] = []
    for n, linea in enumerate(texto.splitlines(), start=1):
        linea = linea.strip()
        if not linea or linea.startswith("#"):
            continue
        try:
            dato = json.loads(linea)
        except json.JSONDecodeError as e:
            errores.append(f"línea {n}: JSON inválido ({e.msg})")
            continue
        if not isinstance(dato, dict):
            errores.append(f"línea {n}: se esperaba un objeto JSON")
            continue
        registros.append((n, dato))
    return registros, errores


def _tipo(r: dict) -> str:
    if "cierra" in r:
        return "cierre"
    if "ronda_cerrada" in r:
        return "ronda"
    return "hallazgo"


def _entero(v: object) -> bool:
    return isinstance(v, int) and not isinstance(v, bool)


def _fecha_valida(v: object) -> bool:
    if not isinstance(v, str) or len(v) != 10:
        return False
    try:
        date.fromisoformat(v)
    except ValueError:
        return False
    return True


def validar(registros: list[Registro], clases: set[str]) -> list[str]:
    """Errores de contenido. Lista vacía si todo es válido."""
    errores: list[str] = []
    vistos: set[str] = set()

    def err(n: int, msg: str) -> None:
        errores.append(f"línea {n}: {msg}")

    for n, r in registros:
        tipo = _tipo(r)

        if tipo == "cierre":
            if not isinstance(r["cierra"], str) or r["cierra"] not in vistos:
                err(n, f"cierra '{r['cierra']}' no corresponde a un hallazgo escrito antes")
            if not isinstance(r.get("estado"), str) or r.get("estado") not in ESTADO_CIERRE:
                err(n, f"estado de un cierre debe ser uno de {sorted(ESTADO_CIERRE)}")
            if not _fecha_valida(r.get("fecha")):
                err(n, f"fecha '{r.get('fecha')}' no es una fecha AAAA-MM-DD válida")
            if "regla" in r and not isinstance(r["regla"], str):
                err(n, "regla debe ser texto")
            continue

        if tipo == "ronda":
            if not _entero(r["ronda_cerrada"]) or r["ronda_cerrada"] < 1:
                err(n, "ronda_cerrada debe ser un entero mayor o igual a 1")
            if not isinstance(r.get("cambio"), str) or not r.get("cambio"):
                err(n, "una línea de ronda necesita 'cambio'")
            if not isinstance(r.get("veredicto"), str) or r.get("veredicto") not in VEREDICTO:
                err(n, f"veredicto debe ser uno de {sorted(VEREDICTO)}")
            if not _fecha_valida(r.get("fecha")):
                err(n, f"fecha '{r.get('fecha')}' no es una fecha AAAA-MM-DD válida")
            continue

        faltan = [c for c in CAMPOS if c not in r]
        if faltan:
            err(n, f"faltan campos {faltan}")
            continue
        no_texto = [c for c in TEXTO if not isinstance(r[c], str)]
        if no_texto or not _entero(r["ronda"]) or r["ronda"] < 0:
            if no_texto:
                err(n, f"campos que deben ser texto y no lo son: {no_texto}")
            if not _entero(r["ronda"]) or r["ronda"] < 0:
                err(n, "ronda debe ser un entero mayor o igual a 0")
            continue

        if r["id"] in vistos:
            err(n, f"id repetido '{r['id']}'")
        vistos.add(r["id"])
        prefijo = f"{r['cambio']}-r{r['ronda']}-"
        cola = r["id"][len(prefijo):] if r["id"].startswith(prefijo) else ""
        if not r["cambio"] or not _COLA_ID.match(cola):
            err(n, f"id '{r['id']}' no tiene la forma <cambio>-r<ronda>-<DIM>-<NN> "
                   f"(se esperaba que empezara con '{prefijo}')")
        if not _fecha_valida(r["fecha"]):
            err(n, f"fecha '{r['fecha']}' no es una fecha AAAA-MM-DD válida")
        for campo, validos in (("origen", ORIGEN), ("tipo", TIPO), ("sev", SEV),
                               ("detecto", DETECTO), ("debio", DEBIO), ("estado", ESTADO)):
            if r[campo] not in validos:
                err(n, f"{campo} '{r[campo]}' no es uno de {sorted(validos)}")
        if r["dim"] not in DIM and not (r["dim"] == "" and r["tipo"] == "forma"):
            err(n, f"dim '{r['dim']}' no es una dimensión (vacía solo si tipo es forma)")
        if r["clase"] not in clases:
            err(n, f"clase desconocida '{r['clase']}'; añádela a clases.md antes de usarla")
        if r["tipo"] == "forma" and r["sev"] == "bloqueante":
            err(n, "un hallazgo de forma nunca es bloqueante")
    return errores


def consolidar(registros: list[Registro]) -> tuple[list[dict], dict[str, int]]:
    """Aplica los cierres en orden y devuelve los hallazgos con su estado y regla vigentes,
    más la última ronda cerrada de cada cambio según las líneas de ronda."""
    hallazgos: dict[str, dict] = {}
    sin_id: list[dict] = []
    rondas: dict[str, int] = {}
    for _, r in registros:
        tipo = _tipo(r)
        if tipo == "hallazgo":
            copia = dict(r)
            if isinstance(r.get("id"), str):
                hallazgos[r["id"]] = copia
            else:
                sin_id.append(copia)
        elif tipo == "cierre":
            h = hallazgos.get(r["cierra"]) if isinstance(r["cierra"], str) else None
            if h is not None:
                if isinstance(r.get("estado"), str):
                    h["estado"] = r["estado"]
                if isinstance(r.get("regla"), str) and r["regla"]:
                    h["regla"] = r["regla"]
        elif _entero(r["ronda_cerrada"]) and isinstance(r.get("cambio"), str):
            rondas[r["cambio"]] = max(rondas.get(r["cambio"], 0), r["ronda_cerrada"])
    return list(hallazgos.values()) + sin_id, rondas


def _str(h: dict, campo: str) -> str:
    v = h.get(campo)
    return v if isinstance(v, str) else "?"


def repetidas(registros: list[Registro], umbral: int = 2) -> dict[str, int]:
    """Clases con al menos `umbral` hallazgos no descartados y sin regla que los impida."""
    hs, _ = consolidar(registros)
    cuenta = Counter(_str(h, "clase") for h in hs
                     if h.get("estado") != "descartado" and not h.get("regla"))
    return {c: k for c, k in sorted(cuenta.items()) if k >= umbral}


def metricas(registros: list[Registro]) -> dict:
    """Métricas de loops de revisión y de ruido, con el estado vigente de cada hallazgo."""
    hs, rondas = consolidar(registros)
    rev = [h for h in hs if h.get("origen") == "revision"]
    for h in rev:  # un hallazgo en la ronda N prueba que la ronda N existió
        r = h.get("ronda")
        if _entero(r):
            rondas[_str(h, "cambio")] = max(rondas.get(_str(h, "cambio"), 0), r)
    descartados = sum(1 for h in rev if h.get("estado") == "descartado")
    return {
        "total": len(hs),
        "por_estado": dict(sorted(Counter(_str(h, "estado") for h in hs).items())),
        "rondas_por_cambio": dict(sorted(rondas.items())),
        "cambios_con_mas_de_2_rondas": sorted(c for c, r in rondas.items() if r > 2),
        "nuevos_en_ronda_posterior": sum(1 for h in rev if _entero(h.get("ronda")) and h["ronda"] > 1),
        "pct_descartados_en_revision": round(100 * descartados / len(rev), 1) if rev else 0.0,
        "forma_por_revisor_llm": sum(
            1 for h in hs if h.get("tipo") == "forma" and h.get("detecto") == "revisor-llm"),
        "clases_repetidas_sin_regla": repetidas(registros),
    }


def _leer(ruta: str) -> str:
    return Path(ruta).read_text(encoding="utf-8")


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(prog="hallazgos.py", description="Registro de hallazgos de la fábrica")
    sub = p.add_subparsers(dest="cmd", required=True)
    v = sub.add_parser("validar", help="valida cada línea contra clases.md")
    v.add_argument("jsonl")
    v.add_argument("clases")
    m = sub.add_parser("metricas", help="métricas de loops de revisión")
    m.add_argument("jsonl")
    m.add_argument("--json", action="store_true")
    r = sub.add_parser("repetidas", help="clases repetidas sin regla")
    r.add_argument("jsonl")
    r.add_argument("--umbral", type=int, default=2)
    try:
        args = p.parse_args(argv)
    except SystemExit as e:
        return 0 if e.code == 0 else 3

    try:
        registros, errores = leer_hallazgos(_leer(args.jsonl))
        clases = leer_clases(_leer(args.clases)) if args.cmd == "validar" else set()
    except (OSError, UnicodeDecodeError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 3

    if args.cmd == "validar":
        if not clases:
            print(f"error: {args.clases} no declara ninguna clase", file=sys.stderr)
            return 3
        errores += validar(registros, clases)
        for e in errores:
            print(e)
        print(f"{len(registros)} líneas, {len(errores)} errores")
        return 1 if errores else 0

    if errores:
        for e in errores:
            print(e, file=sys.stderr)
        return 1

    if args.cmd == "metricas":
        datos = metricas(registros)
        if args.json:
            print(json.dumps(datos, ensure_ascii=False, indent=2))
        else:
            for k, val in datos.items():
                print(f"{k}: {val}")
        return 0

    rep = repetidas(registros, args.umbral)
    for clase, k in rep.items():
        print(f"{clase}: {k} veces sin regla -> retro")
    if not rep:
        print("ninguna clase repetida sin regla")
    return 2 if rep else 0


if __name__ == "__main__":
    for flujo in (sys.stdout, sys.stderr):  # salida estable en UTF-8 también en Windows
        flujo.reconfigure(encoding="utf-8")
    sys.exit(main())
