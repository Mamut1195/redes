# Ejemplo trabajado: una válvula de compuerta de ejemplo

Pieza de prueba de F20-15, versionada en `crates/redes-cli/tests/fixtures/pieza_propia/`. **No es un producto
real**: sus medidas están inventadas para la prueba y cada fila lo dice en su `fuente` («diseño de
ejemplo de la prueba F20-15 (no es un producto real)»). En una pieza de verdad, la fuente es el
diseño, el catálogo del fabricante o la ficha (`modelado.md` §1). `modelar_valvula_ejemplo.py` es
solo el guion que genera la fixture, no una receta: así queda reproducible byte a byte.

## 1. Tabla de medidas

| Medida | Valor | Fuente |
|---|---|---|
| DN | 100 mm | diseño de ejemplo |
| eje del paso sobre la base | 0,11 m | diseño de ejemplo |
| cuerpo (largo × ancho × alto) | 0,20 × 0,14 × 0,22 m | diseño de ejemplo |
| brida (radio × espesor) | 0,11 × 0,02 m | diseño de ejemplo |
| vástago (radio; hasta) | 0,012 m; 0,39 m | diseño de ejemplo |
| volante (radio × espesor) | 0,10 × 0,02 m | diseño de ejemplo |
| número de pernos | — | no lo da: `sin_dato` |

## 2. Componentes y cómo se cuentan

| Componente (`redes_parte`) | Objetos | Material | Medida | Cantidad |
|---|---|---|---|---|
| `cuerpo` | `cuerpo` | `hierro_ductil` | volumen | 0,00616 m³ |
| `bridas` | `brida_entrada`, `brida_salida` | `hierro_ductil` | piezas | 2 u |
| `vastago` | `vastago` | `acero` | volumen | 0,000076 m³ |
| `volante` | `volante` | `acero` | piezas | 1 u |
| `pernos` | — (no se dibujan) | — | `sin_dato` | — («el diseño de ejemplo no da el número de pernos») |
| `agua` | `agua` | `agua` | `no_se_cuenta` | («el agua del paso se dibuja para leer la sección; no es material») |

Anclas: `entrada` (−0,12; 0; 0,06), `salida` (0,12; 0; 0,06) y `solera` (0; 0; 0,06), en el fondo
interior del paso (eje a 0,11 m menos el radio interior, 0,05 m).

## 3. El despiece

`valvula_compuerta_ejemplo.despiece.json` (las filas medidas, abreviadas):

```json
{
  "schema": "redes.despiece/1",
  "pieza": "valvula_compuerta_ejemplo",
  "unidades": "m",
  "componentes": [
    { "componente": "cuerpo", "descripcion": "cuerpo de la válvula", "cantidad": 0.00616, "unidad": "m3",
      "material": "hierro_ductil", "dn_mm": 100, "clase": null,
      "fuente": "diseño de ejemplo de la prueba F20-15 (no es un producto real)", "motivo": null },
    { "componente": "bridas", "descripcion": "bridas de conexión", "cantidad": 2, "unidad": "u",
      "material": "hierro_ductil", "dn_mm": 100, "clase": null,
      "fuente": "diseño de ejemplo de la prueba F20-15 (no es un producto real)", "motivo": null },
    { "componente": "pernos", "descripcion": "pernos de las bridas", "cantidad": null, "unidad": "u",
      "material": null, "dn_mm": null, "clase": null, "fuente": null,
      "motivo": "el diseño de ejemplo no da el número de pernos" }
  ],
  "no_se_cuenta": [
    { "componente": "agua", "motivo": "el agua del paso se dibuja para leer la sección; no es material" }
  ]
}
```

## 4. Importar, fijar y contar

```powershell
redes biblioteca importar --glb modelo\valvula_compuerta_ejemplo.glb --familia agua.valvula `
    --subtipo compuerta --capa usuario --licencia MIT --autor "prueba F20-15"
# data.referencia: "usuario/agua-valvula/valvula-compuerta-ejemplo@1.0"
redes -p p.redes biblioteca fijar --elemento usuario/agua-valvula/valvula-compuerta-ejemplo@1.0 `
    --familia agua.valvula --subtipo compuerta
redes -p p.redes cantidades --grupo despiece
```

En `cantidades` la válvula sale en `objetos` con sus cinco filas (los pernos como `—` con su motivo)
y el cuerpo de hierro dúctil suma 0,00616 m³ por válvula; el agua no aparece.

## 5. Lo que pasa si algo falla

| Cambio | Aviso | Resultado |
|---|---|---|
| sin `.despiece.json` | `W_DESPIECE_AUSENTE` | la válvula se dibuja y sale en `sin_despiece` |
| quitar la fila `volante` | `W_DESPIECE_NO_DECLARADO` («objeto «volante» de componente «volante» no declarado») | ídem |
| cuerpo declarado un 10 % mayor | `W_DESPIECE_CANTIDAD` (0,006776 frente a 0,00616 m³) | ídem |
| una fila `tapa` que no se dibujó | `W_DESPIECE_SIN_OBJETO` | ídem |
| una fila medida sin `fuente` | `W_DESPIECE_INVALIDO` | ídem |

Son los casos de `crates/redes-cli/tests/pieza_propia.rs`.
