# Ejemplo trabajado: PEAD Pavco Wavin, NTP ISO 4427-2

Ficha: Pavco Wavin Perú (Mexichem Perú S.A.), «Ficha técnica — Tubos de polietileno de alta
densidad (HDPE - PEAD) para abastecimiento de agua», 2 páginas, «Edición Septiembre 2025-PERÚ»,
<https://mediahub.wavin.com/m/45ac2163a1f06861/original/Ficha_Tecnica_de_Polietileno_Pavco_Wavin.pdf>.
Catálogo completo (DE 63, 90, 110 y 160 en SDR 11 y SDR 17, PE 100):
`demo/catalogos/pead-pavco-ntp-iso-4427.catalogo.json`.

## 1. Qué hay en la ficha

- **Página 1, tabla «NTP ISO 4427-2»:** filas por «Diámetro Externo (mm)»; columnas agrupadas por
  SDR, con su serie S y el PN para PE 80 y para PE 100 en la cabecera; en cada grupo, «e mín.
  (mm)» y «Peso (kg/m)». Nota: «(*) Sello Sedapal en color azul».
- **Página 2:** «Presión nominal (PN) corresponde a la presión de operación máxima, POM, expresada
  en bar, del tubo a 20 °C»; tabla «Radio de curvatura Vs temperatura» (SDR 21: 30, 17: 27, 13.6:
  25, 11: 25, 9: 25 a 20 °C; 52 a 10 °C; 75 a 0 °C), con el ejemplo «SDR 21 a 20 °C el radio de
  curvatura es 30 veces el DN»; «Sistemas de Empalme»: termofusión, electrofusión, brida-stub end,
  mecánico.
- No hay diámetro interior, longitud de tubo, deflexión por junta ni accesorios.

Cabecera y filas usadas (PE 100):

| DE (mm) | SDR 11 · S 5 · PN 16: e mín. | SDR 17 · S 8 · PN 10: e mín. |
|---|---|---|
| 63 | (*)5.8 | (*)3.8 |
| 90 | (*)8.2 | (*)5.4 |
| 110 | (*)10.0 | (*)6.6 |
| 160 | (*)14.6 | (*)9.5 |

## 2. Decisiones de lectura

| Campo | Valor | Por qué |
|---|---|---|
| `dn`, `diametro_exterior_mm` | el «Diámetro Externo» | en PE (ISO 4427) el DN es el DE; la ficha lo dice en la propia columna |
| `espesor_mm` | e mín. | es lo que publica; dicho en `referencia` |
| `sdr`, `serie_s`, `pn_bar` | 11 / 5 / 16 y 17 / 8 / 10 | cabecera de la columna, fila PE 100 (el PN ya está en bar) |
| `diametro_interior_mm` | `"no_publicado"` | no se calcula DE − 2e |
| `longitud_m` | `"no_publicado"` | la ficha no dice si son tiras de 6 m, 12 m o rollos: pregúntalo |
| `juntas` | `["termofusion", "electrofusion", "brida", "mecanica"]` | «Sistemas de Empalme» (brida-stub end → `brida`) |
| `deflexion_junta_grados` | `"no_publicado"` | con cuatro sistemas, la fusión no tendría deflexión (`no_aplica`) pero la junta mecánica sí y no se publica; la fila declara la falta |
| `radio_curvatura_min` | `{"veces_de": 25}` (SDR 11), `{"veces_de": 27}` (SDR 17) | columna 20 °C, tal cual: no se multiplica por el DE |
| `trazado` | `"flexible"` | la ficha publica el radio de curvatura del tubo: se curva sin codos (D22, F20-00d) |
| `accesorios` | `[]` | la ficha no tiene; vacío declarado |
| asteriscos | se copian las filas | la nota de la misma ficha dice que (*) es el sello Sedapal: no cambia la medida |

Preguntas para el ingeniero: longitud de las tiras o rollos; temperatura de instalación si no es
20 °C (el radio pasa a 52 o 75 veces el DE); si la red usará solo termofusión (entonces la
deflexión pasa a `"no_aplica"` y `juntas` a `["termofusion"]`).

## 3. Extracto que la CLI acepta

```json
{
  "schema": "redes.catalogo/1",
  "fabricante": "Pavco Wavin Perú (Mexichem Perú S.A.)",
  "linea": "Tubos de polietileno de alta densidad (HDPE - PEAD) para abastecimiento de agua",
  "norma": "NTP ISO 4427-2",
  "material": "pead",
  "trazado": "flexible",
  "unidad_dn": "mm",
  "fuente": {
    "documento": "Pavco Wavin, Ficha técnica «Tubos de polietileno de alta densidad (HDPE - PEAD) para abastecimiento de agua», 2 págs.",
    "edicion": "Edición Septiembre 2025-PERÚ",
    "url": "https://mediahub.wavin.com/m/45ac2163a1f06861/original/Ficha_Tecnica_de_Polietileno_Pavco_Wavin.pdf"
  },
  "tubos": [
    {
      "dn": 110,
      "clase": "PE 100 SDR 11 (S 5, PN 16)",
      "diametro_exterior_mm": 110,
      "diametro_interior_mm": "no_publicado",
      "espesor_mm": 10.0,
      "sdr": 11,
      "serie_s": 5,
      "pn_bar": 16,
      "longitud_m": "no_publicado",
      "juntas": ["termofusion", "electrofusion", "brida", "mecanica"],
      "deflexion_junta_grados": "no_publicado",
      "radio_curvatura_min": { "veces_de": 25 },
      "referencia": "pág. 1, tabla «NTP ISO 4427-2», DE 110, columna SDR 11 (e mín.); radio: pág. 2, «Radio de curvatura Vs temperatura», 20 °C; juntas: pág. 2, «Sistemas de Empalme»"
    },
    {
      "dn": 110,
      "clase": "PE 100 SDR 17 (S 8, PN 10)",
      "diametro_exterior_mm": 110,
      "diametro_interior_mm": "no_publicado",
      "espesor_mm": 6.6,
      "sdr": 17,
      "serie_s": 8,
      "pn_bar": 10,
      "longitud_m": "no_publicado",
      "juntas": ["termofusion", "electrofusion", "brida", "mecanica"],
      "deflexion_junta_grados": "no_publicado",
      "radio_curvatura_min": { "veces_de": 27 },
      "referencia": "pág. 1, tabla «NTP ISO 4427-2», DE 110, columna SDR 17 (e mín.); radio: pág. 2, «Radio de curvatura Vs temperatura», 20 °C; juntas: pág. 2, «Sistemas de Empalme»"
    }
  ],
  "accesorios": []
}
```

Validación: `redes -p out\prueba.redes --dry-run importar catalogo --archivo pead.catalogo.json
--red agua` → `ok: true`, `sin_dato`: `diametro_interior_mm` 2, `longitud_m` 2,
`deflexion_junta_grados` 2.

## 4. Errores típicos de esta ficha

- Tomar la columna PE 80 (PN 12,5 en SDR 11) en vez de PE 100 (PN 16).
- Multiplicar el radio (25 × 110 mm = 2,75 m) y escribirlo en metros: se pierde de dónde sale y la
  temperatura; va `{"veces_de": 25}`.
- Rellenar la longitud con «12 m, lo normal en PEAD»: es inventar.
- Copiar la «Ovalidad» o el «Peso»: no son del contrato (`E_FMT_CAMPO`).
