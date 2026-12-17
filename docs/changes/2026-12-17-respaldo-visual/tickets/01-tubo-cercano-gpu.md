# 01: Tubo de respaldo de primer plano en las celdas GPU

**Qué construir:** de cerca, la vista GPU dibuja el tubo de respaldo como el pintor en su nivel
completo: 12 caras y la junta a la separación de su material (6 m PVC, PEAD y hierro dúctil, 2,5 m
hormigón, 12 m acero; F12-10). Cada celda de la geometría estática gana un tercer nivel, el
cercano, que la vista elige con la misma regla de tamaño en pantalla, la misma histéresis y el mismo
presupuesto de triángulos con peso del pivote que ya usan piezas y celdas (F21-12); a media distancia
sigue el prisma de seis caras y lejos el de tres. Es presentación (D21): ninguna salida de datos lo
lee. Antes de tocar código, el ticket siembra las huellas de las salidas sobre `main` y mide el
«antes» del banco.

**Bloqueado por:** Ninguno

**Modo:** AFK

**Tamaño:** L

**Cubre:** CA-01, CA-04, CA-05

**Dimensiones:** REN, DAT, PRU, ARQ, UX

**Zona sensible:** escena GPU → adversario corto al terminar (sonda: banco en release, plan con
presupuesto bajo, cámara a 2,5 m y a 200 m, huellas).

**Toca:** núcleo `gltf` (malla cercana de los tubos estáticos), `scene3d` (celda con tres mallas,
elección por nivel, conteo de celdas cercanas en el plan) y sus pruebas; la app `gpu3d` solo si el
pase necesita subir la malla nueva, y la línea «Rendimiento» (`detail`) si cuenta celdas cercanas
(entonces reexport en `api` usado por la app). Pruebas existentes que cambian (listadas en la spec):
`far_pipe_cells_draw_coarse_and_near_ones_fine` y `a_coarser_detail_draws_less_but_everything`, solo
sus conteos por nivel.

## Criterios de aceptación
- [ ] Primer paso, sobre `main` y antes de cambiar código: prueba nueva del núcleo con la huella de
      `cantidades`, despiece, DXF, GeoJSON, `perfil`, `validar`, `proyecto info`, journal y `.glb` de
      la cadena sin hornear; y medida en release del banco de 20 000 tramos (tiempo de armar la
      escena, MB, bytes por objeto) y del primer cuadro de `--snap --scene iso` con esa red, con la
      orden para reproducirla, en `evidencia/01-antes.md`.
- [ ] CA-01: con la cámara de `--scene validar --objeto VL-110 --distancia 2.5` sobre la cadena sin
      hornear, las celdas de TB-110 y TB-111 se dibujan en el nivel cercano; sus tubos tienen 12 caras
      y la junta a la separación de su material, con los mismos triángulos que el pintor da a esos
      segmentos en su nivel completo; a 200 m las mismas celdas usan seis caras y en `--scene iso`
      tres. Con el presupuesto bajado, el nivel cercano cede primero lejos del pivote; la histéresis
      se respeta (una cámara que oscila en el umbral no cambia de nivel cada cuadro).
- [ ] CA-04 (REN): después del cambio, en release, el banco sigue < 1 000 ms y < 4 000 B por objeto,
      la escena cabe en el presupuesto de GPU sin aviso, y el primer cuadro no sube más de un 20 %;
      cifras en `evidencia/01-despues.md`. Si un tope se pasa, se detiene y pregunta (plan, Dudas 5);
      ningún umbral del banco se toca.
- [ ] CA-05 (DAT): las huellas de las salidas son idénticas antes y después (incluido el `.glb`: la
      exportación no lee el nivel).
- [ ] ARQ: `Scene::build`/`build_with_pipes` sin cambio de firma; ningún módulo nuevo; lo que la app
      lea de nuevo sale por `api` y lo usa la app (`reexportacion-con-uso`); guardias en verde.
- [ ] UX: captura `--snap --scene validar --objeto VL-110 --sin-terreno --distancia 2.5` (GPU) sobre la
      cadena sin hornear, con su `.commit`, en `out/respaldo-visual/` (la de aprobación con normales es
      del 02).

## Pruebas (TDD)
Primero las huellas y la medida «antes» (en verde sobre `main`). Luego CA-01 en la escena del núcleo
(falla: hoy la celda solo tiene dos mallas), luego el presupuesto y la histéresis, luego el banco.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- `LOD_FULL` vuelve a dar la malla de seis caras (no se elige el nivel cercano).
- La malla cercana se arma a nivel 1 (sin juntas).
- La celda no cuenta los triángulos de la malla cercana en el presupuesto.
Cero sobrevivientes; el archivo conserva su BOM UTF-8.

## Captura
Sí: VL-110 de cerca (GPU), cadena sin hornear, con `.commit`.

## Documentos
docs/21 recibe las cifras en el 08 (aquí quedan en `evidencia/`).
