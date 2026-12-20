# 02: Enlazador, depuración y nextest

**Qué construir:** `.cargo/config.toml` con `rust-lld` para `x86_64-pc-windows-msvc`, `[profile.dev] debug = "line-tables-only"` (o lo que mida mejor), `cargo-nextest` instalado y usado por `check` y `mutar` (doc-tests con `cargo test --doc` aparte); misma lista de pruebas; medir con el script del 01 y dejar las cifras en `evidencia/02-despues.md`; revertir lo que empeore.

**Cubre:** CA-02, CA-05

**Modo:** AFK

**Criterios:** ver spec; TDD donde haya código (cerrojo); `check` en verde.
