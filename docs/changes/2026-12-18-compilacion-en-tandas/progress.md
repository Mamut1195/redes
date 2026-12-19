# Progreso: Compilación en tandas

Estación actual: construir (puertas 1 y 2 aprobadas por Jonnathan el 18/12)
Siguiente paso: tickets 01 y 02 en curso; luego 03 y 04 · lanza: agente · puerta pendiente: ninguna hasta revisar
Rama: `cambio/respaldo-visual`

| # | Estado | Commit |
|---|---|---|
| 01 | en curso | — |
| 02 | en curso | — |
| 03 | listo | — |
| 04 | listo | — |
| 05 | construido (documento) | — |

## Bitácora
- 18/12: Jonnathan pide acelerar el desarrollo: «compilar en tandas es lo principal». Se abre este cambio con el plan aceptado (consolidar binarios de prueba, nextest, rust-lld, menos depuración, cola de compilación, guía de Dev Drive). Compilar en la nube queda fuera hasta que lo autorice expresamente.
- 18/12: ticket 05 escrito (`evidencia/05-guia-dev-drive.md`): Dev Drive en VHDX con solo `target/` por sesión y worktree, Defender primero con el modo de rendimiento. Hallazgo: `scripts/check.ps1`, `scripts/empaquetar.ps1` y `scripts/hornear-cadena.ps1` usan la ruta fija `target/release`; pasa al ticket 04, que debe leer `CARGO_TARGET_DIR` antes de mudar `target/`. Tickets 01 y 02 lanzados juntos.
