# Progreso: Compilación en tandas

Estación actual: construir (puertas 1 y 2 aprobadas por Jonnathan el 18/12)
Siguiente paso: integrar la tanda 1 de «Respaldo visual» en `lote/1`; luego el ticket 03 (un binario de pruebas por crate) · lanza: agente · puerta pendiente: ninguna hasta revisar
Rama: `cambio/respaldo-visual`

| # | Estado | Commit |
|---|---|---|
| 01 | construido | 01401e61 |
| 02 | construido | f230d53c |
| 03 | listo | — |
| 04 | listo | — |
| 05 | descartado (sin Dev Drive) | — |

## Bitácora
- 18/12: Jonnathan pide acelerar el desarrollo: «compilar en tandas es lo principal». Se abre este cambio con el plan aceptado (consolidar binarios de prueba, nextest, rust-lld, menos depuración, cola de compilación, guía de Dev Drive). Compilar en la nube queda fuera hasta que lo autorice expresamente.
- 18/12: ticket 05 escrito (`evidencia/05-guia-dev-drive.md`): Dev Drive en VHDX con solo `target/` por sesión y worktree, Defender primero con el modo de rendimiento. Hallazgo: `scripts/check.ps1`, `scripts/empaquetar.ps1` y `scripts/hornear-cadena.ps1` usan la ruta fija `target/release`; pasa al ticket 04, que debe leer `CARGO_TARGET_DIR` antes de mudar `target/`. Tickets 01 y 02 lanzados juntos.
- 18/12, Jonnathan: seguimos aquí (sin Amp ni nube) y sin Dev Drive; la guía del 05 queda como referencia. Pide quitar lo que no se usa: los tres worktrees viejos de `.claude/worktrees/` (sus commits ya estaban en `main`) se quitaron con sus ramas, tras respaldar sus cambios sin commit en `out/respaldo-worktrees-2026-12-18/` (parches, estado y archivos sin seguimiento). `target/` ocupa 88 GB (sin verificar, medido con `du`): se limpia cuando termine la medición del 01/02, que lo está usando.
- Tickets 01 y 02, commits `01401e61` y `f230d53c` (cifras en `evidencia/01-antes.md` y `evidencia/02-despues.md`): rust-lld, depuración de solo líneas y nextest; el `check` rápido tibio bajó a la mitad y la memoria pico de compilación a menos de un tercio; misma lista de 2098 pruebas. La prueba de banco de GPU sale del check rápido y corre en `-Completo` (decisión del orquestador); las pruebas de tiempos corren solas en nextest, sin cambiarlas (a confirmar en la revisión frente a CA-02). Después se borró el perfil de depuración de `target/` con `cargo clean --profile dev` (104 735 archivos); `release` se conserva.
