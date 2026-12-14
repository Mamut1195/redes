# Visión: Redes

Visor y revisor 3D de redes de agua potable y alcantarillado **ya diseñadas** en otras aplicaciones.
El detalle del alcance y sus límites está en [docs/01 §1](../01-arquitectura.md) y en las decisiones
de [docs/22](../22-decisiones.md); este documento solo los resume.

## Problema
El diseño de una red se calcula en Civil 3D, EPANET, SWMM, Excel o un SIG, pero revisarlo y aprobarlo
en 3D, junto al terreno, a la ortofoto y a las piezas reales, no tiene una herramienta propia, y
devolverlo al CAD cuesta trabajo. Un segundo motor de cálculo crearía «dos verdades»: el número lo
firma quien lo calculó y Redes solo lo muestra, con su procedencia (docs/01 §1, D4).

## Usuarios
- **Ingeniero revisor** (de cualquier país, que trae su propia norma: D40, docs/24). Carga la red,
  la recorre en 3D, la observa y la aprueba por objeto, saca la lista de materiales y la devuelve en DXF.
- **Agentes** que trabajan por la CLI `redes` y el sobre `redes.envelope/1`. Con las skills
  `redes-ingesta` y `redes-catalogo` traducen las entregas ajenas a `redes.plan/1`, `redes.topografia/1`
  y `redes.catalogo/1` (D5, D22).

## Objetivos
- Revisar por objeto (pendiente, aprobado, observado), con observaciones, journal y acta, y aprobar el
  proyecto solo cuando no quede nada pendiente (D2, D7, D9).
- Reimportar un diseño nuevo conservando la revisión de lo que no cambió (D9).
- Ver la red en 3D sobre el terreno real (TIN, varias superficies, ortofoto), en cualquier CRS
  proyectado declarado y nunca supuesto (D18, D21, D25).
- Llegar a un gemelo del diseño entregado «hasta el perno»: piezas horneadas en Blender, despiece,
  uniones y tornillería contados con su fuente (D104–D120, D113).
- Biblioteca jerárquica de elementos con capas oficial, empresa y usuario, y versiones fijadas en el
  proyecto (D127–D143, ADR [0001-biblioteca-jerarquica](../adr/0001-biblioteca-jerarquica.md)).
- Entregar DXF R12, GeoJSON, glTF, IFC 4.3, escena de Blender, planta y perfiles, CSV de cantidades y
  lista de materiales sin precios (D3, D19, D24, D94).

## No-objetivos
- Calcular hidráulica, hidrología, movimiento de tierras ni presupuesto; valorar cantidades (D3, D4).
- Verificar normativa: `validar` aplica reglas geométricas con umbrales del usuario, no dice «cumple» (D6, D28).
- Editar el diseño: ningún `Comando` crea, mueve ni re-mide un objeto (D12, D46 P1, D49).
- DWG (D1), STEP en el núcleo (D123), estado operativo o as-built (D112, D119).
- Traer normas nacionales incrustadas (D40) o adaptadores por programa en código (D5: los traduce una skill).
- Identificar a quien revisa (D2). MCP: solo en la versión de pago, y aún no se construye (D23).

## Métricas de éxito
- **Prueba final de la v1 (F16-14):** dos proyectos vitrina impecables, de agua potable (de la
  captación a la distribución) y de alcantarillado (hasta la planta), con `validar` limpio, todas las
  piezas horneadas con materiales y aprobados por Jonnathan. Junto con las vitrinas A y C de F24
  (D104) y el floculador de F25-21 (D137). [POR CONFIRMAR: de dónde sale el diseño de las vitrinas,
  docs/23.]
- **Rendimiento** (cifras vigentes en [docs/21](../21-cifras-medidas.md) §4): 50 000 tramos con ingesta
  de unos 485 ms y escena de unos 49 ms; 60 fps en una gráfica integrada; 100 pozos horneados en
  unos 7,2 s (86 ms desde caché). El banco del CI no empeora.
- **Calidad**: el CI en verde y ninguna mutación sobrevive a `scripts/mutar.ps1`.
- [POR CONFIRMAR: métricas de adopción o de uso después de la v1, si las hay.]

## Restricciones
- Windows 10/11 x64 con DX12; la app está hecha con Rune (vendorizado en `vendor/rune`, sin parches propios).
- Interfaz, mensajes, comandos de la CLI y documentos en español; el código nuevo en inglés (D13).
  Inglés y portugués llegan en F22 (D54).
- Licencia MIT para el código y CC-BY-4.0 para los modelos oficiales (D141).
- La versión gratuita es la app compilada más la CLI `redes`: todo debe poder hacerse con ellas (D23).
- Todo número es `Dato{valor, unidad, fuente}`; si falta se muestra «—» y nunca se inventa.
