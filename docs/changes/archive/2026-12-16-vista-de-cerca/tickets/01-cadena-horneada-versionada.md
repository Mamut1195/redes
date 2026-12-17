# 01: Cadena demo horneada y versionada, al día sin Blender

**Qué construir:** la cadena demo versionada se entrega horneada con todas las recetas (tubos con
espiga, campana y junta; codos, tees, válvulas y demás piezas), con sus piezas (`.glb` y despiece,
sin `.blend`) junto a ella, como la del paquete. Un guion del repo la regenera con el mismo bucle
que `empaquetar.ps1` (`redes proyecto cadena` y `redes biblioteca hornear` de cada receta con
`--sin-blend --sin-compartida`). Rehornear desde la caché no cambia nada: el `op`
`asignar_piezas_horneadas` deja de hacer `commit` cuando ningún objeto cambia de pieza y la
biblioteca es la misma (Dudas 1 del plan). Una prueba sin Blender comprueba que la cadena versionada
está al día con las recetas, y otra que abre con cada pieza o con su aviso.

**Bloqueado por:** Ninguno

**Modo:** AFK. Usa Blender 5.1 (`C:\Program Files\Blender Foundation\Blender 5.1`): no corre a la
vez que ninguna compilación, `check` ni otra prueba pesada. Se vuelve HITL si Blender falta, una
receta falla o el tamaño pasa el tope de Dudas 3 del plan: se detiene y lo dice.

**Tamaño:** L

**Cubre:** CA-13, CA-14

**Dimensiones:** DAT, SEG, FIA, REN, PRU, ING

**Toca:** núcleo `session` (rama de presentación de `asignar_piezas_horneadas`) y sus pruebas;
guion nuevo del repo para hornear la cadena; `demo/cadena-completa.redes` (y su terreno y cerrojo) y
la carpeta nueva `demo/biblioteca/horneado/`; prueba nueva de la CLI de la feature
(`vista_de_cerca.rs`, binario real, sin Blender).

## Criterios de aceptación
- [ ] DAT: rehornear una receta desde la caché sobre un proyecto ya horneado no hace `commit`: la
      revisión, el journal y el `.redes` guardado no cambian (prueba de sesión); un horneado que sí
      cambia una pieza sigue haciendo un `commit`. Propiedad `comando-fallido-intacto` en verde.
- [ ] CA-13: con la cadena versionada copiada con sus piezas a una carpeta temporal y
      `REDES_BLENDER` apuntando a un ejecutable que no existe, `redes biblioteca hornear --receta
      <cada receta> --sin-blend --sin-compartida` da `ok:true` en todas, sirviendo de la caché, y el
      `.redes` y cada archivo de piezas quedan idénticos byte a byte.
- [ ] CA-14: `redes proyecto info` sobre la cadena versionada da `ok:true` y salida 0; cada tramo
      tiene su pieza horneada y cada nodo con receta la suya o figura como no horneado con
      `W_PARAMETRO_FALTANTE` y su motivo; ningún dato rellenado. La app la abre sin Blender
      (`--snap --scene iso` sin error).
- [ ] SEG: solo recetas de la oficial (D138), `--sin-compartida`, sin `.blend`; la prueba nunca
      lee ni llena la biblioteca compartida del usuario.
- [ ] FIA: si una receta no puede hornear un objeto por falta de un dato, el objeto queda con su
      respaldo y su aviso (D16); el guion se detiene con mensaje si Blender falta o una receta da
      error, sin dejar la cadena a medias en `demo/`.
- [ ] REN: antes de reemplazar la cadena, se mide en release el tiempo de abrirla y de un cuadro en la
      GPU (`--gpu3d`, `--scene iso` y `--scene validar --objeto VL-110 --distancia 2.5`); después,
      lo mismo con la horneada, y el tamaño en disco de `demo/biblioteca/horneado/`. Las cifras, con
      su orden, quedan en el ticket para el 09.
- [ ] ING: la cadena horneada no cambia ningún vértice, cota ni dato (lo comprueba el 02; aquí, el
      guion parte siempre de `redes proyecto cadena`, nunca de una cadena editada a mano).

## Pruebas (TDD)
Primero la prueba de sesión de rehornear sin cambios (falla: hoy hace `commit`); después la de CLI de
CA-13 (falla: la cadena no está horneada) y la de CA-14. Luego el guion y el horneado con Blender.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- `asignar_piezas_horneadas` hace `commit` siempre.
- No hace `commit` aunque una pieza cambie.
Cero sobrevivientes.

## Captura
Sí: `--snap --scene iso` y `--snap --scene validar --objeto VL-110 --sin-terreno --distancia 2.5`
de la cadena horneada, en `out/vista-de-cerca/`, cada una con su `.commit` (las de aprobación de
CA-16 son del 02).

## Documentos
docs/04 (guía): cómo regenerar la cadena demo horneada y que la guardia falla si una receta cambia
sin rehornear. El tamaño y las cifras van al 09 para docs/21.
