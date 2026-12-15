# 05b · Guardar no borra las copias que el historial de deshacer todavía cita

Depende de: 05 · CA: CA-02, CA-12 · Dimensiones: DAT, FIA · Tamaño: S · Tipo: AFK
Origen: hallazgo `2026-12-15-fijar-elemento-r0-DAT-01` (lo encontró el implementador del 05).

## Problema
En la app: elegir `@1.1`, guardar, `Ctrl Z` y guardar deja un `.redes` que cita `@1.0` sin su copia en
`biblioteca/elementos/`. El primer guardado borró la copia de `@1.0` porque el proyecto ya no la citaba,
y el árbol que devuelve deshacer no trae los bytes para reescribirla (`store_element_copies`, rama
`_ => continue`). Lo mismo con `Ctrl Y` tras un guardado intermedio.

## Qué se pide
- Guardar desde una sesión con historial conserva, además de lo que ya conserva (proyecto, rescate, otros
  `.redes` de la carpeta), las copias que cita cualquier paso de deshacer o de rehacer de esa sesión.
  Los guardados sin historial (CLI) no cambian.
- Pruebas que fallan antes del arreglo, por la interfaz pública: elegir 1.1 → guardar → `Ctrl Z` →
  guardar: la copia de 1.0 está, el `.redes` abre y dibuja con ella; y `Ctrl Y` → guardar: la de 1.1
  está. La prueba de CA-02 de `cli_equals_app.rs` gana la variante con guardado en medio.
- Mutación que quite el historial del conjunto que se conserva, detectada.
- `check` en verde; cierre del hallazgo en `docs/fabrica/hallazgos.jsonl` con la prueba como `regla`.
