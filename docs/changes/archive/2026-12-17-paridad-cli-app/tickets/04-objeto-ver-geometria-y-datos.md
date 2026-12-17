# 04: `objeto ver`: cabecera, extremos, geometría, atributos y datos del objeto

**Qué construir:** `redes objeto ver --codigo X` devuelve en el sobre la ficha del objeto con la forma
de D-0: cabecera (código, tipo, familia, subtipo, estado, red, y en un tramo `desde` y `hasta`) y
secciones con filas `{clave, etiqueta, texto, valor, unidad, fuente}`, la `clave` igual a la del
inspector. Este ticket da la geometría de nodo y de tramo (Este, Norte, latitud y longitud en el
datum del proyecto si el CRS las da, cotas, medidas con su fuente, diámetro interior; DN, cotas
inicial y final, longitudes con su fuente, referencia de Z, campos del tramo), los datos
importados, el peso, la función del aforador, los atributos «N de M declarados» con los no
declarados en «—», y «sin dato en el origen». La ficha la arma el núcleo con las mismas funciones
que el inspector; la CLI solo despacha y envuelve.

**Bloqueado por:** 03

**Modo:** AFK

**Tamaño:** L

**Cubre:** CA-01, CA-02, CA-03, CA-08, CA-11, CA-26, CA-27

**Dimensiones:** ARQ, ING, SEG, FIA, PRU, UX

**Toca:** núcleo: módulo nuevo de la ficha del objeto (tipos de D-0) y su reexport en `api`. CLI:
suborden `ver` de `objeto` en un módulo propio, su `command_id`, el golden de `redes esquema`.
Prueba nueva de la CLI con el binario real; prueba de la app que compara textos con el inspector.

## Criterios de aceptación
- [ ] CA-01: `objeto ver --codigo TB-112` → `ok:true`, código 0, `command` `objeto.ver`, `tipo`
      `tramo`, familia, subtipo, estado y red; `desde`/`hasta` iguales a «Desde»/«Hasta» del
      inspector de TB-112.
- [ ] CA-02: DN, cotas inicial y final, longitudes 3D, en planta y declarada con fuente, referencia
      de Z con fuente y campos del tramo como filas con `Dato`, `texto` igual al inspector; un tramo
      sin DN → `valor:null`, `texto` «—».
- [ ] CA-03: pozo de inspección con Este, Norte, latitud y longitud (datum nombrado), cotas,
      medidas con su fuente y diámetro interior, iguales al inspector; un proyecto cuyo CRS no da
      latitud y longitud no trae esas filas.
- [ ] CA-08: datos importados con valor, unidad y fuente; peso con densidad y fuente o `null` y por
      qué; atributos «N de M declarados» con su fuente y los no declarados `valor:null` y «—»; «sin
      dato en el origen»; aforador sin `funcion` → «—». Iguales al inspector.
- [ ] CA-11: `--codigo NO-EXISTE` → `ok:false`, `E_STATE_NOT_FOUND`, código 4, pista que nombra
      `objeto lista`; sin `--codigo` → código 2; `.redes` idéntico byte a byte.
- [ ] CA-26 (parte): el golden de `redes esquema` gana `objeto ver` y su opción, en español con
      ayuda, y nada más; `ok:false` ⇔ salida ≠ 0.
- [ ] CA-27 (parte): `objeto ver` deja el `.redes` idéntico (misma revisión y journal) y responde con
      `W_SIN_CERROJO` en una carpeta de solo lectura.
- [ ] ING: ninguna fila numérica sin `unidad` y `fuente` o `valor:null` y «—» (D4); nada calculado
      que el inspector no muestre.
- [ ] ARQ: la CLI usa solo `api`; ningún literal `E_*` nuevo fuera de su tabla; ninguna función
      > 150 líneas; `fs-en-los-bordes` sin archivos nuevos.

## Pruebas (TDD)
Primero las pruebas del binario real (CA-01, CA-02, CA-03, CA-08, CA-11) en rojo; luego la ficha en
el núcleo con sus pruebas en memoria («—», sin CRS); luego la orden; al final la prueba de la app
que compara cada `texto` con el inspector sobre el mismo `.redes`.

## Mutaciones (`scripts/mutar.ps1 -Solo`)
- Desde y Hasta se cambian o se pierden.
- Un «—» se rellena con 0.
- Latitud y longitud salen sin CRS válido.
- El orden «declarados primero» de los atributos se invierte.
Cero sobrevivientes.

## Captura
No (la app no cambia; la comparación es por texto).

## Documentos
docs/04 (`objeto ver`, forma de la ficha D-0, ejemplo de sobre).
