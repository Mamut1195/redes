# Progreso: Vista de cerca (VR-01, VR-02, VR-03, VR-08)

Rama de integración: por crear (tras la puerta 2)
Estación actual: construir (puerta 2 aprobada el 16/12: desglose tal cual, dudas 1–6 sí)
Siguiente paso: ticket 01 · lanza: agente · puerta pendiente: ninguna hasta revisar
Ronda de revisión: —

Estas cuatro líneas son la única fuente del estado del cambio. Se actualizan al cerrar cada estación.

## Estado de tickets
Única fuente del estado de cada ticket: listo · en curso · construido · revisado.

| # | Estado | Rama | Commit |
|---|---|---|---|
| 01 | listo (usa Blender 5.1) | — | — |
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
- Orden recomendado en serie: 01 → 02 → 03 → 04 → 05 → 06 → 07 → 08 → 09. El 01 no puede correr a la
  vez que una compilación.
