# Leer fichas técnicas de tubería

## 1. Dónde está cada dato

Una ficha de tubería tiene casi siempre las mismas piezas, aunque cambien los nombres:

| Dato del contrato | Dónde buscarlo | Nombres habituales de la columna o el apartado |
|---|---|---|
| `diametro_exterior_mm` | tabla de dimensiones | «Diámetro exterior», «DE», «OD», «Ø ext.», «Diámetro externo»; a veces «Diámetro nominal» (§3.1) |
| `diametro_interior_mm` | tabla de dimensiones | «Diámetro interior», «DI», «ID», «Ø int.» (muchas fichas de PEAD no lo dan) |
| `espesor_mm` | tabla de dimensiones | «Espesor», «e», «e mín.», «Espesor de pared», «Wall» |
| `sdr`, `serie_s` | cabecera de columnas de la tabla | «SDR 11», «S 5», «Serie», «RDE» (relación diámetro-espesor, igual al SDR) |
| `pn_bar` | tabla de presiones o cabecera | «PN 10», «Presión de trabajo», «MPa», «kgf/cm²», «psi», «Clase» |
| `longitud_m` | texto de la ficha | «Longitud de fabricación», «Largo útil», «tubos de 6 m», «rollos de 100 m» |
| `juntas` | apartado de unión o instalación | «Espiga-campana», «unión Z/U» (anillo de caucho), «cementado solvente», «termofusión», «electrofusión», «brida», «stub end» |
| `deflexion_junta_grados` | manual de instalación | «Deflexión admisible», «Desviación angular por junta», «Allowable joint deflection» |
| `radio_curvatura_min` | apartado de instalación o tabla aparte | «Radio de curvatura», «Radio mínimo de curvado», «Bending radius», «n veces el DE» |
| accesorios | páginas de accesorios | nombre, ángulo (11,25°, 22,5°, 45°, 90°) y DN de cada boca; «cota de inserción», «profundidad de campana», «L», «Z» en el dibujo acotado |
| `insercion`, `campana`, `anillo` (opcionales, contrato §2.1) | dibujo acotado de la junta o del tubo, manual de instalación | «Profundidad de inserción», «marca de inserción», «Ø exterior de campana», «D campana», «sección del anillo», «cordón», «junta EPDM» |
| `bridas` (opcional, contrato §3.1) | tabla de bridas o de taladrado de la ficha (hierro dúctil, válvulas, adaptadores) o la norma de bridas que trae el usuario | «Taladrado», «Drilling», «PN 10/16», «Nº de pernos», «Pernos M20», «Ø círculo de pernos», «K», «Ø agujeros», «L», «D» (Ø brida), «Cara a cara», «FTF», «Junta plana», «Empaque» |

## 2. Cómo leer cada formato

- **PDF con texto:** extrae el texto de las tablas página por página y compáralo con la imagen de la
  página: las columnas se desordenan al extraer (los números salen por columnas, no por filas).
  Rehaz cada fila con la imagen delante; cuenta que el número de valores de cada columna coincida
  con el de filas.
- **PDF escaneado o imagen:** lee la imagen; si un dígito no se distingue (3/8, 1/7, coma o
  punto), no lo adivines: márcalo y pregunta.
- **Página web:** copia la tabla HTML y anota la URL y la fecha de consulta en `fuente.edicion`
  si la página no tiene edición. Si la página enlaza un PDF, usa el PDF: suele ser la fuente
  oficial y tiene revisión.
- **Excel o CSV del fabricante:** lee la fila de unidades; las celdas combinadas de cabecera
  (p. ej. «SDR 17 / S 8 / PN 10») aplican a todas las columnas que cubren.

Anota siempre la página y el nombre de la tabla: van en `referencia`.

## 3. Trampas

### 3.1 DN no es siempre el diámetro exterior

- **PVC y PEAD métricos (ISO 1452, ISO 4427, NTE INEN 1373, NTP ISO 4427):** el DN es el diámetro
  exterior nominal: DN 110 → DE 110 mm. Si la columna se llama «Diámetro nominal», compruébalo con
  la propia tabla (interior + 2 × espesor = nominal) y escribe en `referencia` que lo leíste así.
- **PVC en pulgadas (ASTM D2241, AWWA C900):** el DN en pulgadas no es ninguna medida: 4" tiene
  DE 4,500" = 114,3 mm. El DE sale de la columna de DE, nunca del DN.
- **Hierro dúctil (ISO 2531):** DN 100 tiene DE 118 mm. **Hormigón** y algunos **PRFV**: el DN es
  el diámetro interior. Copia el DE de la tabla; si la tabla no lo da, pregunta (el DE es el único
  campo de medida que no admite `no_publicado`).

### 3.2 Clase, serie, SDR y PN

- **Serie S** (ISO 4065) y **SDR** son números distintos de la misma pared: SDR = 2S + 1, pero
  **no los conviertas**: copia el que la ficha publique y el otro queda `"no_publicado"`.
- El **PN** depende del material y del coeficiente de diseño: el mismo SDR 17 es PN 8 en PE 80 y
  PN 10 en PE 100. Copia el PN de la columna del material de la ficha.
- Presiones en **MPa** → bar multiplicando por 10 (1,25 MPa = 12,5 bar). En **kgf/cm²** o **psi**
  no conviertas si la ficha también da MPa o bar: usa ese. Si solo da psi, pregunta antes de
  convertir (1 psi = 0,0689476 bar, el resultado no es redondo).
- La **clase** es el texto con el que la ficha llama a la columna; guárdalo tal cual en `clase`
  para que el ingeniero la reconozca.

### 3.3 Unidades

- Medidas en **mm** (diámetros, espesor, inserción) y **m** (longitud, radio en metros); ángulos
  en grados sexagesimales.
- Pulgadas → mm por 25,4 exacto. Una ficha en pulgadas puede llevar `unidad_dn: "pulgadas"` y
  `dn: 4`, con el DE convertido a mm.
- Coma decimal en la ficha → punto en el JSON (`5,3` → `5.3`). Cuidado con el punto de miles
  (`1.000` mm es mil).

### 3.4 Espesor mínimo y medio

Las tablas de PE suelen dar `e mín.`; otras dan espesor medio o nominal. Copia el que esté y dilo
en `referencia` («e mín.»). Si hay los dos, el mínimo.

### 3.5 Radio de curvatura

Las fichas de PE lo publican como **múltiplo del DE** y por temperatura («SDR 17, 20 °C: 27 veces
el DN»). Va como `{"veces_de": 27}` y la temperatura en `referencia`; si hay varias temperaturas,
pregunta cuál vale para la obra. Un radio en metros por DN va como número. En PVC rígido rara vez se
publica: `"no_publicado"`.

### 3.6 Deflexión por junta

Es de la junta, no del tubo: una espiga-campana con anillo de caucho suele publicarla (en grados o
como desplazamiento por tubo; si viene en cm por tubo, pregunta antes de convertir). Una junta
termofundida o electrofundida no tiene deflexión: `"no_aplica"`. Una cementada: si la ficha no da
un valor, `"no_publicado"` (frases como «permiten deflexiones» no son un valor).

### 3.6 bis Trazado flexible o rígido

`trazado` (obligatorio) dice cómo cambia de dirección la línea: `"flexible"` si el tubo se curva
con su radio mínimo y no necesita codos (PEAD, que publica el radio de curvatura); `"rigido"` si
solo gira con los accesorios de la ficha o con la deflexión de la junta (PVC, hierro dúctil,
hormigón, PRFV). Sale de la ficha (un radio de curvatura publicado, «se curva en obra») o del
ingeniero; si la ficha no lo deja claro, **pregunta**: no lo deduzcas del material. `redes
validar` lo usa en `cambio_direccion` (F20-00d).

### 3.7 Filas con llamadas

Asteriscos y notas («*Tubería baja presión, bajo pedido», «(*) Sello de calidad») cambian el
significado de la fila. Busca la nota en la misma página; si no la hay, pregunta antes de copiarla.

## 4. Antes de escribir

Comprueba con la propia ficha (no con otra): DE y espesor de dos filas al azar contra la imagen;
número de filas = DN × clases; las columnas de presión van con su clase. Todo lo que hayas leído
con alguna duda va a «Preguntar» y al informe.
