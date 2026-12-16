# Progreso: Vista de cerca (VR-01, VR-02, VR-03, VR-08)

Rama de integración: `cambio/vista-de-cerca` (sale de `fabrica/retro-2026-12-16`; se entregan juntas)
Estación actual: construir (puerta 2 aprobada el 16/12: desglose tal cual, dudas 1–6 sí)
Siguiente paso: ticket 01 · lanza: agente · puerta pendiente: ninguna hasta revisar
Ronda de revisión: —

Estas cuatro líneas son la única fuente del estado del cambio. Se actualizan al cerrar cada estación.

## Estado de tickets
Única fuente del estado de cada ticket: listo · en curso · construido · revisado.

| # | Estado | Rama | Commit |
|---|---|---|---|
| 01 | construido (cadena horneada con Blender 5.1; tiempo y tamaño en `evidencia/01-tamano-y-horneado.md`) | cambio/vista-de-cerca | 39743f39 |
| 02 | listo | — | — |
| 03 | listo | — | — |
| 04 | listo | — | — |
| 05 | listo | — | — |
| 06 | listo | — | — |
| 07 | listo | — | — |
| 08 | listo | — | — |
| 09 | listo | — | — |

## Notas
- Diagnóstico de partida: `out/inv-vista-2026-12-16/LEEME.md` (síntomas 1, 2 y 6).
- Ningún proyecto versionado trae un tramo DN 110: CA-08 necesita un proyecto de prueba propio.
- La capa oficial del repo solo tiene `valvulas/valvula-bridada@1.0`; docs/18 VR-01 dice «`@1.1`»:
  la spec usa `@1.0`, la que existe.
- Hornear la cadena (VR-03) necesita Blender 5.1: instalado en
  `C:\Program Files\Blender Foundation\Blender 5.1` (según el encargo del plan; sin comprobar que
  hornee). No hay `out/paquete/cache` en esta máquina: el 01 hornea todas las recetas desde cero.
- Plan (16/12): hoy `asignar_piezas_horneadas` hace `commit` siempre (`session/presentation.rs:36`);
  CA-13 exige que rehornear sin cambios no toque el `.redes` (plan, Dudas 1).
- 01 (16/12): `asignar_piezas_horneadas` ya no anota nada si ningún objeto cambia de pieza y la
  biblioteca es la misma. `scripts/hornear-cadena.ps1` hornea en `out/hornear-cadena/` y solo toca
  `demo/` si todo sale bien y algo cambió (ignora la hora del journal). El journal cita las recetas
  relativas al repo (`biblioteca-oficial\…`), sin carpetas de esta máquina. Mediciones «antes» y
  «después» de abrir y del primer cuadro: `evidencia/01-rendimiento-cadena.md`.
- Orden recomendado en serie: 01 → 02 → 03 → 04 → 05 → 06 → 07 → 08 → 09. El 01 no puede correr a la
  vez que una compilación.
- 16/12, orquestador: duda 1 del ticket 01 pasa al 02 (CA-16): comprobar si los tubos se dibujan con su segmento horneado o con el de respaldo; si es el respaldo, diagnosticar por qué y arreglarlo aquí solo si cabe en CA-16, si no parar y preguntar (VR-04 está fuera de alcance).
