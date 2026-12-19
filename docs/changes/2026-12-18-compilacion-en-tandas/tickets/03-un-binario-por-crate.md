# 03: Un binario de integración por crate

**Qué construir:** Mover los archivos de `tests/` de `redes-core` y `redes-cli` a módulos de un binario por crate, sin cambiar las pruebas; ajustar `check.ps1` (guardias por filtro de nombre), `mutar.ps1`, `docs/fabrica/determinismo.md` y cada doc que nombra `--test <archivo>`; misma lista de pruebas (salvo prefijo); todas las mutaciones aplican; medir y dejar cifras en `evidencia/03-despues.md`.

**Cubre:** CA-03, CA-05

**Modo:** AFK

**Criterios:** ver spec; TDD donde haya código (cerrojo); `check` en verde.
