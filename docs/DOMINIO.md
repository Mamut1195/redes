# Dominio: Redes

Dónde buscar el conocimiento que este proyecto necesita. Los agentes lo consultan antes de
implementar o revisar cualquier regla del dominio. Mapa global: `fabrica/fuentes.md`.

Redes **no calcula ni verifica normativa** (D4, D6): el conocimiento de dominio sirve para dibujar lo
declarado, contar piezas con su fuente, traducir entregas (skills) y redactar fichas, nunca para
corregir un diseño.

## Alcance técnico
- Geometría y topología de redes de agua potable y alcantarillado (sanitario y pluvial): nodos,
  tramos, cotas de solera, recubrimiento contra la superficie de referencia.
- Piezas y materiales: tuberías (PVC, PEAD, hierro dúctil), accesorios, válvulas, pozos, bridas,
  tornillería y juntas, tal como las publica el fabricante o la norma del usuario.
- Estructuras de captación, tratamiento y saneamiento (familias de [docs/20](20-familias-captacion-tratamiento.md)).
- Georreferencia: CRS proyectados (UTM), reproyección, datum vertical.
- Topografía: levantamientos, TIN restringido, nubes LAS, ortofotos.
- Formatos de intercambio: DXF R12, GeoJSON, glTF 2.0, IFC 4.3, EPANET `.inp`, SWMM `.inp`, LandXML, PNEZD.

## Normas que rigen
Ninguna norma nacional va incrustada en la app (D40): cada usuario trae la suya como
`redes.norma/1` ([docs/24](24-norma-del-usuario.md)). Las normas citadas por las fichas de familia
(RAS, OS.070, CPE INEN, EMAAP-Q, CONAGUA) sirven de orientación al redactar fichas, no de regla.

| Norma | Edición | Para qué | Dónde está |
|---|---|---|---|
| Normas de bridas (ISO 7005, EN 1092-1, AWWA C207) | [POR CONFIRMAR] | Taladrado y número de pernos por DN y PN, solo si el usuario las trae (D116) | No está en los vaults |
| Normas de tubería (NTE INEN de PVC y PEAD, ISO 4427, AWWA C151) | [POR CONFIRMAR] | Orientación para catálogos y fichas | No está en los vaults |
| Norma de diseño de agua y alcantarillado del país del usuario (p. ej. CPE INEN 5, RAS, OS.070) | [POR CONFIRMAR] | Umbrales de `validar` que el usuario declara | No está en los vaults; solo citadas en `docs/familias/fichas/` |

## Fuentes de conocimiento
| Tema | Fuente | Ruta o URL |
|---|---|---|
| Agua potable, alcantarillado sanitario y pluvial, hierro dúctil, AWWA, pozos | Mays, *Hydraulic Design Handbook* | `Vaults\Biblioteca\Hidraulica\HydraulicDesignHandbookMays.pdf` |
| Redes de distribución, sanitario, pluvial, modelos y SIG | Walski, *Computer Applications in Hydraulic Engineering* | `Vaults\Biblioteca\Hidraulica\ComputerApplicationsHydraulicEngineeringWalski.epub` |
| Agua y saneamiento (contexto) | Leal Filho, *Clean Water and Sanitation* | `Vaults\Biblioteca\Hidraulica\CleanWaterSanitationLealFilho.pdf` |
| Canales y pluvial | Akan, *Open Channel Hydraulics*; Chow, *Applied Hydrology*; Cruise, *Elementary Hydraulics* | `Vaults\Biblioteca\Hidraulica\` |
| CRS, SIG y shapefile | Lawhead, *Learning Geospatial Analysis with Python* | `Vaults\Varios\LearningGeospatialAnalysisPythonLawhead.epub` |
| Familias: qué son, cuándo se usan, partes y rangos | Fichas propias, con fuentes citadas | `docs\familias\fichas\*.md` |
| Traducción de entregas (EPANET, SWMM, DXF Civil 3D, SIG, topografía, CRS, ortofoto) | Referencias de la skill | `skills\redes-ingesta\references\` |
| Lectura de fichas técnicas de fabricante | Skill de catálogo | `skills\redes-catalogo\` |

Las rutas `Vaults\…` cuelgan de `C:\Users\Jonnathan\OneDrive\Documentos\MAMUT SYSTEMS\`; el catálogo
de la Biblioteca está en `Vaults\Biblioteca\Catalogo.md`.

## Web confiable
- EPSG y PROJ (definiciones y transformaciones de CRS): https://epsg.org, https://proj.org
- glTF 2.0 (Khronos): https://registry.khronos.org/glTF/
- IFC 4.3 (buildingSMART): https://ifc43-docs.standards.buildingsmart.org/
- DXF (referencia de Autodesk) y ASPRS LAS: [POR CONFIRMAR: URL y versión exactas]
- EPANET (EPA) y SWMM (EPA): manuales de usuario oficiales [POR CONFIRMAR: URL]
- Fichas técnicas de los fabricantes (Plastigama, Pavco, Saint-Gobain PAM…), siempre la versión vigente

URLs sin consultar en esta sesión: compruébalas antes de citarlas.

## Casos de validación
Problemas con resultado conocido para probar el código.
| Caso | Fuente | Resultado esperado | Tolerancia |
|---|---|---|---|
| Reproyección WGS 84 → UTM 17S y PSAD56 → UTM 17S en Ecuador | `crates/redes-core/tests/fixtures/crs_proj.oraculo.json` (PROJ 9.9.0) | Coordenadas del oráculo; p. ej. (−81,0; 0,0) → (500 000; 10 000 000) m | 0,001 m; 1e-8° |
| DXF de ida y vuelta | Pruebas `dxf_round_trip` sobre los `.plan.json` de las fixtures | El plan reimportado es igual al exportado | exacto en códigos y topología [POR CONFIRMAR: tolerancia en cotas] |
| EPANET y SWMM a plan | Fixtures `.inp` con su `.plan.json` esperado (`crates/redes-core/tests/fixtures`) | El plan esperado | exacto |
| Levantamiento con quebrada | Fixture de F17-11 ([docs/familias/F17-11](familias/F17-11-topografia.md)) | Ningún triángulo del TIN cruza la línea de quiebre del cauce | exacto |
| Tornillería de una brida | Norma de bridas del usuario (p. ej. EN 1092-1 PN16) [POR CONFIRMAR: norma, edición y tabla] | Número y diámetro de pernos por DN según la tabla citada; «—» si no hay norma | exacto |

## Unidades y convenciones
- Longitudes y cotas en metros; diámetros en milímetros (`d_mm`). Cada `Dato` lleva su unidad.
- Coordenadas planas en el CRS del proyecto, en `f64` absoluto con un `origin` local; el render resta
  el origen antes de bajar a `f32` (docs/15).
- Cotas referidas al datum vertical declarado, sin conversión entre datums (D29).
- Lo que falta se muestra «—» con su motivo; lo que no cuadra es una discrepancia.

## Huecos
- No hay normas de bridas, tornillería, tuberías ni válvulas (ISO 7005, EN 1092, AWWA C207/C151/C509/C515,
  ISO 4427, NTE INEN) en los vaults. Coherente con D40 y D116, pero no hay un caso de validación de
  tornillería con fuente primaria a mano.
- No hay normas nacionales de agua potable ni alcantarillado en los vaults: solo se citan en las fichas.
- Las especificaciones de DXF, glTF 2.0, IFC 4.3, LAS y EPSG/PROJ no están en los vaults.
- No hay fuentes de topografía ni fotogrametría.
- *Fundamentals of Fluid Mechanics* (Gerhart) está escaneado y sin texto extraído.
