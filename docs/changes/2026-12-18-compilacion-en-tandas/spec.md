# Spec: Compilación en tandas — menos binarios de prueba, enlace más barato y una cola de compilación

Estado: aprobada (puerta 1 y 2, 18/12: «acepto, hay que hacerlo… compilar en tandas es lo principal»)
Ruta: cambio pequeño de la fábrica (herramientas), no del producto. Viaja en la rama
`cambio/respaldo-visual` y se construye entre su ticket 09 y su ticket 05.

## Problema
Desarrollar es lento y la máquina se queda sin memoria (OOM del 18/12). Causas vistas en el repo el 18/12:
- 104 binarios de prueba de integración (56 en `redes-cli/tests`, 48 en `redes-core/tests`): Cargo
  enlaza cada uno con toda la librería y `cargo test` los corre uno tras otro.
- Sin enlazador rápido, sin `cargo-nextest`, con información de depuración completa en `dev`.
- Una compilación a la vez (AGENTS.md, Trampas), así que los tickets van en serie aunque se escriban
  en paralelo.
Cuánto tarda `check` rápido hoy y dónde se va el tiempo está sin verificar hasta el ticket 01.

## Solución
1. Medir antes y después con el mismo método.
2. Configuración: `rust-lld` como enlazador del destino MSVC y menos información de depuración en
   `dev`; `cargo-nextest` para correr las pruebas de todos los binarios en paralelo, con las doc-tests
   aparte.
3. Un binario de pruebas de integración por crate: los archivos de `tests/` pasan a módulos de
   `tests/<crate>/main.rs` (o el nombre que fije el plan) sin cambiar ninguna prueba.
4. Compilar en tandas: una cola (cerrojo de sistema) para todo lo que compila o corre pruebas, que
   usan `check`, `mutar` y los agentes; los implementadores escriben en paralelo en sus worktrees con
   `cargo check` y las compilaciones pesadas pasan por la cola; `check` completo una vez por tanda de
   tickets integrados.
5. Dev Drive y exclusiones de Defender: guía para que Jonnathan lo haga (pide administrador).

## Criterios de aceptación
- CA-01 DADO `main` del cambio CUANDO se mide `check` rápido en frío y en tibio, `cargo build
  --timings` y la memoria pico ENTONCES las cifras quedan en `evidencia/01-antes.md` con el método.
- CA-02 DADO la configuración nueva CUANDO corre `check` ENTONCES pasa en verde y corre exactamente
  las mismas pruebas que antes (lista de nombres antes y después, sin ninguna perdida ni ignorada de
  más), con las doc-tests incluidas.
- CA-03 DADO los binarios de integración unidos CUANDO se listan las pruebas ENTONCES hay un binario
  de integración por crate con pruebas, la lista de nombres de pruebas es la misma salvo el prefijo
  del módulo, las guardias de arquitectura de `check` y de `docs/fabrica/determinismo.md` siguen
  corriendo por nombre, y `scripts/mutar.ps1` sigue aplicando y detectando todas sus mutaciones (las
  que ya no aplicaban, PRU-02 y `celda-cercana-armada-al-cargar`, quedan como estaban o se arreglan).
- CA-04 DADO dos procesos que piden compilar a la vez (dos `check`, o `check` y `mutar`) CUANDO
  corren ENTONCES el segundo espera al primero con un mensaje, y ninguno compila ni corre pruebas
  mientras el otro tiene el cerrojo; si el dueño muere, el cerrojo se libera.
- CA-05 DADO la configuración y los binarios unidos CUANDO se mide igual que en CA-01 ENTONCES
  `check` rápido tibio, el enlace y la memoria pico bajan, con las cifras en `evidencia/` (sin tope
  fijado: lo que se gane se anota; si algo empeora, se dice y se revierte esa parte).
- CA-06 DADO AGENTS.md y la bitácora CUANDO se cierra el cambio ENTONCES «Trampas» dice cómo se
  compila en tandas (cola, `cargo check` mientras se escribe, `check` por tanda, worktrees y `target/`)
  y `docs/fabrica/determinismo.md` nombra la cola y nextest.

## Fuera de alcance
- Compilar en la nube (sin autorización de Jonnathan para sacar el código de la máquina).
- sccache, Cranelift y cambios de la cadena de herramientas nightly.
- Cambiar pruebas, relajarlas o borrarlas: solo se mueven.

## Tests existentes que cambian
- Todos los archivos de `crates/redes-cli/tests/` y `crates/redes-core/tests/` cambian de sitio (a
  módulos de un binario por crate), sin cambiar su contenido salvo rutas de `include_str!`, `mod`
  compartidos y ayudantes comunes.
- `scripts/check.ps1` (`--test <guardia>` pasa a filtro por nombre) y `scripts/mutar.ps1` (rutas de
  pruebas en sus patrones, si las hay).

## Calidad
- ARQ: sin reglas tocadas; las guardias de arquitectura (`facade_only`, `module_layers`, `io_ports`,
  `canal`, `family_keys` y las demás de `check`) solo cambian de binario y siguen corriendo por nombre
  (CA-03). Nada cambia en el código de producción.
- PRU: ninguna prueba perdida, ignorada ni relajada; lista de nombres antes y después (CA-02, CA-03);
  mutaciones de `mutar.ps1` siguen aplicando (CA-03).
- REN: medido antes y después con el mismo método (CA-01, CA-05).
- FIA: el cerrojo de compilación se libera si su dueño muere (CA-04).
- SEG, DAT, ING, UX: no aplican al producto (herramientas de desarrollo); sin datos ni salidas nuevas.

## Pruebas
- La lista de nombres de pruebas antes y después (01, 02, 03), comparada por un script.
- Prueba del cerrojo con dos procesos (04), vista en rojo antes del código.
- `check` rápido en verde en cada ticket y `check -Completo` al cerrar.

## Demo
- `scripts/check.ps1` antes y después con sus tiempos, y dos `check` lanzados a la vez donde el
  segundo espera al primero (CA-04).

