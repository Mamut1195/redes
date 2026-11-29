# Ejemplo trabajado: PVC Plastigama, Presión Espigo Campana (E/C)

Ficha: Plastigama Wavin, «Ficha técnica Presión Espigo Campana (E/C)», 2 páginas, Rev.: 2021-11-07,
<https://mediahub.wavin.com/m/ae8fd19c04227a29/original/Ficha-Tecnica-Presion-Espigo-Campana.pdf>.
Catálogo completo (DN 63, 90, 110 y 160, cuatro clases cada uno, codos, tees y uniones):
`demo/catalogos/pvc-plastigama-presion-ec.catalogo.json`.

## 1. Qué hay en la ficha

- **Página 1:** fotos de los accesorios con los DN en que se fabrican: «Codo E/C 45°», «Codo E/C
  90°», «Codo L/R E/C» de 11,25° a 90°, «Tee E/C», «Unión CC E/C», reductores, tapones. Cita
  «Fabricado con sello de calidad conforme NTE INEN 1373». **No** trae cotas de inserción.
- **Página 2, «Ventajas»:** «Longitud de fabricación 6m más la campana»; «Sistemas de presión con
  juntas por cementado solvente»; «Resisten asentamientos diferenciales y permiten deflexiones» (sin
  valor).
- **Página 2, tabla «Especificaciones Técnicas»:** columnas Diámetro Nominal (mm), Cód., Serie (S),
  Espesor de Pared (mm), Diámetro Interior (mm), Presión de Trabajo (MPa, kgf/cm², lb/plg²).

Fila de la tabla para DN 110:

| DN | Cód. | S | e (mm) | DI (mm) | MPa |
|---|---|---|---|---|---|
| 110.00 | 925950 | 25.0 | 2.2 | 105.6 | 0.50* |
| 110.00 | 925952 | 20.0 | 2.7 | 104.6 | 0.63 |
| 110.00 | 925953 | 16.0 | 3.4 | 103.2 | 0.80 |
| 110.00 | 925956 | 12.5 | 4.2 | 101.6 | 1.00 |
| 110.00 | 925954 | 10.0 | 5.3 | 99.4 | 1.25 |

«*Tubería baja presión. Producto para riego de fabricación bajo pedido.» El demo deja fuera esas
filas (riego, bajo pedido); si el ingeniero las quiere, entran con la nota en `clase`.

## 2. Decisiones de lectura

| Campo | Valor | Por qué |
|---|---|---|
| `diametro_exterior_mm` | = DN | la columna dice «Diámetro Nominal», pero es la serie métrica de NTE INEN 1373 (DN = DE) y la tabla lo confirma: 99,4 + 2 × 5,3 = 110. Va dicho en `referencia` |
| `serie_s` | 10, 12.5, 16, 20 | publicado |
| `sdr` | `"no_publicado"` | la ficha da S, no SDR; no se calcula 2S + 1 |
| `pn_bar` | 12.5, 10, 8, 6.3 | MPa × 10 (conversión exacta); la `clase` conserva el MPa original |
| `longitud_m` | 6 | «6m más la campana» |
| `juntas` | `["cementada"]` | «juntas por cementado solvente» |
| `deflexion_junta_grados` | `"no_publicado"` | «permiten deflexiones» no es un valor |
| `radio_curvatura_min` | `"no_publicado"` | no aparece |
| `trazado` | `"rigido"` | PVC espiga-campana cementado: cambia de dirección con los codos de la ficha o con la deflexión de la junta, no curvándose (D22, F20-00d) |
| `insercion_mm` | `"no_publicado"` | la página 1 no acota los accesorios |
| codo `angulo_grados` | 45, 90 | del nombre del accesorio |

Pregunta para el ingeniero: «¿Usas también los codos de radio largo (L/R) o solo los E/C?». El demo
lleva solo los E/C.

## 3. Extracto que la CLI acepta

```json
{
  "schema": "redes.catalogo/1",
  "fabricante": "Plastigama Wavin (Orbia), Ecuador",
  "linea": "Presión Espigo Campana (E/C): tubería de PVC a presión con junta por cementado solvente",
  "norma": "NTE INEN 1373",
  "material": "pvc",
  "trazado": "rigido",
  "unidad_dn": "mm",
  "fuente": {
    "documento": "Plastigama Wavin, Ficha técnica «Presión Espigo Campana (E/C)», 2 págs.",
    "edicion": "Rev.: 2021-11-07",
    "url": "https://mediahub.wavin.com/m/ae8fd19c04227a29/original/Ficha-Tecnica-Presion-Espigo-Campana.pdf"
  },
  "tubos": [
    {
      "dn": 110,
      "clase": "S 12,5 (1,00 MPa)",
      "diametro_exterior_mm": 110,
      "diametro_interior_mm": 101.6,
      "espesor_mm": 4.2,
      "sdr": "no_publicado",
      "serie_s": 12.5,
      "pn_bar": 10,
      "longitud_m": 6,
      "juntas": ["cementada"],
      "deflexion_junta_grados": "no_publicado",
      "radio_curvatura_min": "no_publicado",
      "referencia": "pág. 2, tabla «Especificaciones Técnicas», cód. 925956; longitud: pág. 2, «Ventajas»; DE = DN (serie métrica de NTE INEN 1373)"
    },
    {
      "dn": 110,
      "clase": "S 10 (1,25 MPa)",
      "diametro_exterior_mm": 110,
      "diametro_interior_mm": 99.4,
      "espesor_mm": 5.3,
      "sdr": "no_publicado",
      "serie_s": 10,
      "pn_bar": 12.5,
      "longitud_m": 6,
      "juntas": ["cementada"],
      "deflexion_junta_grados": "no_publicado",
      "radio_curvatura_min": "no_publicado",
      "referencia": "pág. 2, tabla «Especificaciones Técnicas», cód. 925954; longitud: pág. 2, «Ventajas»; DE = DN (serie métrica de NTE INEN 1373)"
    }
  ],
  "accesorios": [
    {
      "tipo": "codo",
      "angulo_grados": 45,
      "bocas": [
        { "dn": 110, "junta": "cementada", "insercion_mm": "no_publicado" },
        { "dn": 110, "junta": "cementada", "insercion_mm": "no_publicado" }
      ],
      "referencia": "pág. 1, «Codo E/C 45°»"
    },
    {
      "tipo": "tee",
      "bocas": [
        { "dn": 110, "junta": "cementada", "insercion_mm": "no_publicado" },
        { "dn": 110, "junta": "cementada", "insercion_mm": "no_publicado" },
        { "dn": 110, "junta": "cementada", "insercion_mm": "no_publicado" }
      ],
      "referencia": "pág. 1, «Tee E/C»"
    }
  ]
}
```

Validación: `redes -p out\prueba.redes --dry-run importar catalogo --archivo pvc.catalogo.json
--red agua` → `ok: true`, `sin_dato`: `sdr` 2, `deflexion_junta_grados` 2,
`radio_curvatura_min` 2, `insercion_mm` 5.

## 4. Errores típicos de esta ficha

- Leer la columna «Serie» como SDR (S 10 ≠ SDR 10): `sdr` quedaría mal y nadie lo notaría.
- Copiar 0,50 MPa de las filas con asterisco como si fueran de agua potable.
- Poner `"elastomerica"`: esta línea es cementada; la U/Z de Plastigama es otra ficha.
- Omitir `deflexion_junta_grados` porque «no viene»: es `E_CATALOGO_FALTA`; se declara
  `"no_publicado"`.
