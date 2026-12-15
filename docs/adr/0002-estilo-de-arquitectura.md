# 0002: Estilo de arquitectura: puertos y adaptadores con un núcleo sin E/S

- Fecha: 2026-12-14
- Estado: **aceptada** (Jonnathan, 14/12, en la adopción a la fábrica)
- Es el ADR de estilo que la fábrica llama «ADR 0001». Lleva el número 0002 porque el 0001 ya era
  la [biblioteca jerárquica](0001-biblioteca-jerarquica.md) y no se renumera.

Redes adopta **puertos y adaptadores (hexagonal)**. `redes-core` es el interior: modelo, revisión,
validación, cantidades y canal de cambios. Habla con el exterior solo por la fachada `api` (entrada) y
por los puertos `Fuentes`, `Storage` y `Clock` (salida). La CLI `redes` y la app Rune son adaptadores de
entrada; el disco y el reloj son adaptadores de salida. Es lo que F15 ya construyó (D46–D61): el ADR lo
fija como norma y nombra lo que falta.

## Opciones consideradas
- **Núcleo funcional y bordes**: más laxo, porque permite dejar los adaptadores de formato (DXF, glTF,
  IFC, LAS) mezclados con el modelo. Se descartó porque el producto vive de muchos formatos y de dos
  entradas (CLI y app), justo el caso de la hexagonal.
- **Capas estrictas dentro de `redes-core`**: se descartó como estilo, pero se usa dentro del núcleo,
  que sigue organizado en capas sin ciclos (D47, D60).
- **Monolito modular por feature o pipeline**: no encajan con un núcleo único que comparten la CLI y la app.

## Reglas de dependencia
1. `fachada-unica`: la CLI y la app solo importan de `redes_core::api`, y ningún módulo del núcleo
   nombra `api` (`crates/redes-core/tests/facade_only.rs`, D48).
2. `capas-sin-ciclos`: dentro del núcleo las dependencias van hacia abajo y no hay ciclos
   (`crates/redes-core/tests/module_layers.rs`, D47, D60).
3. `io-por-puertos`: el núcleo no toca el disco ni el reloj ni lee el entorno fuera de `sources`,
   `storage` y `atomic_file`; la hora la inyecta quien llama (`crates/redes-core/tests/io_ports.rs`, D55, D61).
4. `canal-unico-de-cambios`: todo cambio del proyecto es un `Comando` de la lista cerrada que entra por
   `api::aplicar`/`aplicar_con`; la CLI guarda en un solo sitio (`crates/redes-cli/tests/canal.rs`, D49, D50, D53).
5. `claves-de-familia-en-tabla`: las claves de familia se escriben solo en `family_key`
   (`crates/redes-core/tests/family_keys.rs`, D52, D56).

## Dónde va cada tipo de código
- Dominio (modelo, revisión, validación, cantidades, sesión): `crates/redes-core/src/`.
- Lo que el núcleo ofrece: reexportado elemento a elemento en `crates/redes-core/src/api.rs`.
- Adaptadores de entrada: `crates/redes-cli/src/` (órdenes) y `crates/redes-app/src/` (ventana, GPU).
- Adaptadores de salida: implementaciones de `Fuentes` y `Storage` (`FuentesDisco`, `DiskStorage`).
- Formatos ajenos: `skills/redes-ingesta/references/`, sin código (D5).
- Detalle y desviaciones: [ARCHITECTURE.md](../architecture/ARCHITECTURE.md).

## Consecuencias
- La CLI y la app no pueden crecer lógica de dominio: lo que les falte se reexporta en `api`.
- El núcleo se prueba en memoria (`FuentesMemoria`, `MemoryStorage`, `Clock::Fixed`).
- Queda trabajo para acercarse al estilo, con su línea base en ARCHITECTURE.md: cerrar la visibilidad
  de los módulos (F15-13d) y separar los adaptadores de formato y render que hoy conviven con el modelo.
- Cambiar el estilo o una de estas reglas exige un ADR nuevo aceptado por Jonnathan.
