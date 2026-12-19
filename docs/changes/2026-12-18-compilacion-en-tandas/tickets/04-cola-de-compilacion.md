# 04: Cola de compilación y tandas

**Qué construir:** Cerrojo de sistema (mutex con nombre o archivo con PID) que toman `check.ps1`, `mutar.ps1` y un envoltorio para agentes antes de compilar o correr pruebas, y sueltan al terminar o si el proceso muere; mensaje al esperar; prueba con dos procesos. AGENTS.md «Trampas» y `docs/fabrica/determinismo.md` al día con el flujo en tandas.

**Cubre:** CA-04, CA-06

**Modo:** AFK

**Criterios:** ver spec; TDD donde haya código (cerrojo); `check` en verde.

**Añadido el 18/12 (guía del 05):** `check.ps1`, `empaquetar.ps1` y `hornear-cadena.ps1` dejan de usar la ruta fija `target/release` y respetan `CARGO_TARGET_DIR`; y un worktree con `target/` compartido no corre artefactos viejos (aviso del 09).
