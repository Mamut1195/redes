# 01: Medir el antes

**Qué construir:** Medir con método repetible: `scripts/check.ps1` rápido en frío (target limpio) y en tibio (tras tocar un archivo de `redes-core`), tiempo por paso de `check`, `cargo build --timings` de las pruebas, memoria pico, número de binarios y de pruebas, y la lista de nombres de pruebas (para CA-02/CA-03). Script reusable en `tools/fabrica/` o `scripts/` y cifras en `evidencia/01-antes.md`.

**Cubre:** CA-01

**Modo:** AFK

**Criterios:** ver spec; TDD donde haya código (cerrojo); `check` en verde.
