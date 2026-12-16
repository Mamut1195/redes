# 05: Selección por el recorrido dibujado

**Qué construir:** la selección por clic mide cada tramo por su recorrido dibujado: un candidato por
segmento de su polilínea, proyectado con la misma exageración vertical que el dibujo y recortado al
plano cercano como ya hace el dibujo (un tramo cuenta aunque un extremo quede detrás de la cámara).
La tolerancia sigue en puntos de pantalla (14 pt al trazo, 18 pt al nodo). Un nodo gana a un tramo
solo cuando el clic cae sobre lo que se dibuja del nodo; fuera de él gana el tramo. La rejilla por
celdas se conserva y sigue eligiendo exactamente lo mismo que el recorrido lineal de referencia, que
pasa a medir igual.

**Bloqueado por:** Ninguno

**Modo:** AFK

**Tamaño:** M

**Cubre:** CA-07, CA-08, CA-09, CA-10, CA-12

**Dimensiones:** REN, ARQ, FIA, PRU

**Toca:** núcleo `seleccion` (candidatos, regla nodo–tramo, rejilla, recorrido lineal) y el recorte
al plano cercano que hoy usa el dibujo (compartido sin arista hacia arriba); pruebas de `seleccion` y
de `tests/escena.rs`; banco de 20 000 tramos. Pruebas existentes que cambian (listadas en la spec):
las de `seleccion.rs` y `la_rejilla_elige_como_el_recorrido_lineal_mirando_poco`.

## Criterios de aceptación
- [ ] CA-07: un tramo en L cuya esquina se aparta de su cuerda más que la tolerancia se elige con un
      clic sobre la esquina dibujada; en la cadena, un clic sobre un vértice de TB-101 alejado de su
      cuerda lo elige.
- [ ] CA-08: proyecto de prueba propio con un tramo DN 110 visto a 200 m: a ≤ 10 pt del trazo se
      elige, a 20 pt no.
- [ ] CA-09 (núcleo): cadena en la cámara de `--scene iso`: un clic en el medio del trazo de CL-403
      elige CL-403, no PZ-403; un clic sobre la marca dibujada de PZ-403 elige PZ-403; un clic que no
      toca nada no elige.
- [ ] CA-10: con exageración 5, un clic sobre el trazo dibujado de un tramo con desnivel lo elige.
- [ ] CA-12: red sintética de 20 000 tramos: cada clic de la malla de prueba elige lo mismo con la
      rejilla que con el lineal nuevo; encuadrada mira < 10 % de los candidatos y de cerca < 50.
- [ ] REN: el tiempo de armar la rejilla con 20 000 tramos se mide en release **antes** de tocar el
      código y después, con su orden; las cifras quedan en el ticket para docs/21 (09).
- [ ] FIA: un clic fuera del lienzo, con NaN o con la cámara dentro de un tramo no elige nada ni
      entra en pánico; un segmento entero detrás de la cámara no es candidato.
- [ ] ARQ: `seleccion` sigue sin E/S; sin arista nueva hacia arriba (`module_layers` en verde);
      `RejillaSeleccion::nueva` y `elegir_lineal` no cambian de firma.

## Pruebas (TDD)
Primero CA-07 y CA-10 contra el lineal (fallan: hoy la cuerda y sin exageración), luego el caso de un
extremo detrás de la cámara (falla), CA-09 y CA-08; después la igualdad rejilla–lineal y CA-12.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- Volver a la cuerda entre el primer y el último vértice.
- Exigir los dos extremos delante de la cámara.
- Ignorar la exageración.
- El nodo gana siempre a igual distancia.
Las entradas de `mutar.ps1` sobre los candidatos de la selección se reapuntan (listado en la spec);
el archivo conserva su BOM UTF-8. Cero sobrevivientes.

## Captura
No (el clic en la app es del 06).

## Documentos
Ninguno aquí; las cifras van al 09 (docs/21).
