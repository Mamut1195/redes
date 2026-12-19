# 05 · Guía: Dev Drive y Defender para compilar Rust más rápido

Para: Jonnathan. Ticket 05 de «Compilación en tandas» (cubre parte de CA-05).
Esta guía no cambia nada en la máquina: los pasos los das tú, con una cuenta de administrador.
Fuentes consultadas el 18/12/2026; están al final.

## Resumen en cinco pasos

1. Mide el «antes» con el script del ticket 01 (sección 4).
2. Crea un Dev Drive de tipo VHDX dinámico de unos 100 GB, guardado dentro de tu carpeta de usuario en C: (sección 1).
3. Lleva solo la salida de compilación (`target/`) al Dev Drive. El repo y los worktrees se quedan donde están (sección 2).
4. Deja Defender en «modo de rendimiento», que viene activado en un Dev Drive. Añade exclusiones solo si la medición dice que todavía hace falta (sección 3).
5. Mide el «después» con el mismo script y anota las cifras en `evidencia/` (sección 4).

Ninguna mejora de tiempo está medida todavía. Cualquier ganancia es **sin verificar** hasta que existan
las cifras del ticket 01 y de este ticket.

---

## 1. Crear el Dev Drive

### Requisitos según Microsoft Learn y estado de esta PC

| Requisito (Microsoft Learn, Dev Drive) | Esta PC |
|---|---|
| Windows 11, compilación 10.0.22621.2338 o posterior | Windows 11 Home 10.0.26300: cumple. El Dev Drive existe en todas las ediciones |
| Memoria: mínimo 8 GB, se recomiendan 16 GB | Compruébalo en Configuración > Sistema > Información |
| Al menos 50 GB libres, que es también el tamaño mínimo del Dev Drive | C: tiene unos 68 GB libres |
| Permisos de administrador local | Los necesitas para crearlo y para usar `fsutil` |
| Disco interno y no extraíble | D: es exFAT y externo: **no sirve**. Microsoft no admite un Dev Drive en un disco extraíble ni un VHD alojado en uno |
| La unidad C: no puede ser un Dev Drive | Hay que crear una unidad nueva |

Para que Defender use el modo de rendimiento hace falta además la plataforma antimalware
`4.18.2303.8` o posterior y la protección en tiempo real encendida (Microsoft Learn, «performance
mode»). Puedes comprobarlo en PowerShell:

```powershell
Get-MpComputerStatus | Select-Object AMProductVersion, AntivirusSignatureVersion, RealTimeProtectionEnabled
```

### Qué opción elegir y de qué tamaño

Microsoft ofrece tres caminos: un VHD nuevo, reducir un volumen existente, o usar espacio sin asignar.
Te recomiendo **«Crear VHD nuevo»** con formato **VHDX** y tipo **expansión dinámica**, por tres razones:

- Una partición es algo más rápida, pero achicar C: es más arriesgado y el espacio queda fijo. Si le dieras 60 GB, a C: le quedarían unos 8 GB libres.
- Un VHDX dinámico solo ocupa en C: lo que de verdad se escribe. Microsoft recomienda VHDX y expansión dinámica.
- Se borra fácilmente si no convence: primero se desconecta el VHD y luego se elimina el archivo.

**Tamaño máximo sugerido: 100 GB.** El `target/` de este repo llegó a 46 GB (AGENTS.md, «Trampas»), y
los `target/` propios de los worktrees que trabajan en paralelo se suman a eso. Ten en cuenta que el
espacio real sale de los 68 GB libres de C:. Cada vez que el VHDX crezca, C: pierde ese mismo espacio.
No sé si el VHDX se encoge solo cuando borras archivos dentro de él (**sin verificar**). Vigila el
espacio libre de C:.

**Ubicación del archivo:** usa una carpeta dentro de tu perfil, por ejemplo
`%USERPROFILE%\DevDrive\redes.vhdx`. Microsoft recomienda una ruta por usuario.
**Letra de unidad:** en esta guía se usa `R:` como ejemplo. D: ya está ocupada.

### Pasos en Configuración (camino recomendado)

1. Abre Configuración > Sistema > Almacenamiento > Configuración avanzada de almacenamiento > Discos y volúmenes.
2. Elige **Crear unidad de desarrollo** (en inglés, «Create dev drive»).
3. Elige **Crear VHD nuevo** y completa:
   - Nombre: `redes-dev`.
   - Ubicación: `%USERPROFILE%\DevDrive`.
   - Tamaño: 100 GB.
   - Formato: **VHDX**.
   - Tipo: **Expansión dinámica**.
4. Ponle la etiqueta `DevRedes` y la letra `R:`.
5. Comprueba el resultado en PowerShell como administrador:
   ```powershell
   fsutil devdrv query R:
   ```
   Debe decir que es un Dev Drive de confianza («trusted»). Si no lo es, márcalo como de confianza:
   ```powershell
   fsutil devdrv trust R:
   ```
6. Abre Seguridad de Windows > Protección contra virus y amenazas > Administrar la configuración >
   protección de la unidad de desarrollo > **Ver volúmenes**. `R:` debe salir con el modo de
   rendimiento activado.

### Alternativa por línea de comandos (como administrador)

Windows 11 Home no trae el módulo Hyper-V, así que `New-VHD` no está disponible. Se usa `diskpart`
para crear el disco y `Format-Volume` para formatearlo:

```text
diskpart
  create vdisk file="%USERPROFILE%\DevDrive\redes.vhdx" maximum=102400 type=expandable
  attach vdisk
  create partition primary
  assign letter=R
  exit
```

`maximum` va en MB, así que 102400 MB son 100 GB. `diskpart` puede no expandir `%USERPROFILE%`: si
falla, escribe la ruta completa en la consola, pero no la copies a ningún documento.

Después, en PowerShell como administrador:

```powershell
Format-Volume -DriveLetter R -DevDrive
fsutil devdrv query R:
```

Hay dos cosas sin verificar en esta máquina:

- Que este camino deje el disco conectado de nuevo tras reiniciar. Por Configuración, Windows se encarga de eso.
- Que la secuencia de `diskpart` funcione igual en Windows Home.

Por eso el camino recomendado es el de Configuración.

### Advertencias de Microsoft

- Formatear un volumen como Dev Drive **borra todo su contenido**. Usa solo un volumen nuevo.
- No instales aplicaciones en el Dev Drive. Las herramientas (Visual Studio, SDK) se quedan en C:.
- Si el BitLocker de C: está activo, el VHDX queda cifrado con él.

---

## 2. Qué mover al Dev Drive

### Recomendación: solo `target/`, sin mover el repo

| Qué | ¿Mover? | Por qué |
|---|---|---|
| `target/` (salida de compilación) | **Sí** | Es lo que más se escribe y se lee al compilar. Se puede regenerar, así que perderlo no cuesta nada |
| El repo completo | **No, por ahora** | Git guarda rutas absolutas de los worktrees de `.claude/worktrees/`. Mover el repo los dejaría apuntando a una ruta que ya no existe. Si algún día lo mueves, hace falta `git worktree repair` (**sin verificar** en este repo) |
| `CARGO_HOME` (caché del registro y `bin`) | Opcional, en una segunda fase | Microsoft lo nombra como caché que conviene llevar al Dev Drive. Moverlo exige cambiar el PATH; el procedimiento está más abajo |
| `RUSTUP_HOME` (las cadenas de herramientas) | **No** | Son herramientas instaladas, y Microsoft dice que las herramientas se quedan en C:. Rustup pide fijar esta variable antes de instalar |

### Cómo apuntar `target/` al Dev Drive sin romper los worktrees

`CARGO_TARGET_DIR` le dice a Cargo dónde dejar todo lo que genera (documentación de Cargo). **No lo
fijes como variable global de usuario.** AGENTS.md exige que los agentes en paralelo usen un `target/`
propio, porque uno compartido corre código ajeno. Usa una carpeta por árbol de trabajo:

```powershell
# Sesión de trabajo en la raíz del repo:
New-Item -ItemType Directory -Force R:\target\redes-main | Out-Null
$env:CARGO_TARGET_DIR = 'R:\target\redes-main'

# Sesión dentro de un worktree: una carpeta propia con el nombre del worktree.
$env:CARGO_TARGET_DIR = "R:\target\$(Split-Path -Leaf (Get-Location))"
```

`$env:` vale solo para esa ventana de PowerShell. El ticket 04 (cola de compilación) es el lugar
natural para que los scripts y los agentes fijen esta variable solos. Eso queda para ese ticket o para
uno nuevo; esta guía no lo cambia.

**Trampa encontrada al leer el repo.** Tres scripts usan la ruta fija `target/release/…` en lugar de
`CARGO_TARGET_DIR`:

- `scripts/check.ps1` (línea 268, paso «capa oficial (estricta)»)
- `scripts/empaquetar.ps1` (línea 31)
- `scripts/hornear-cadena.ps1` (línea 13)

Si `target/` se va a `R:` y la carpeta vieja sigue existiendo, esos scripts usarían un `redes.exe`
**viejo**, sin avisar. Si ya no existe, fallarían. `scripts/demo.ps1` sí respeta `CARGO_TARGET_DIR`.
Hay que arreglar esos tres scripts antes de mudar `target/`. Esto queda como hallazgo para el
orquestador.

Hay otro camino que no exige tocar scripts: un enlace de tipo junction de `target` hacia `R:`
(`New-Item -ItemType Junction -Path target -Target R:\target\redes-main`). Que Cargo y Defender lo
traten bien está **sin verificar**. Microsoft avisa que una exclusión de carpeta no cubre las
subcarpetas que son puntos de reanálisis, como una junction.

**No borres nada mientras pruebas.** Deja el `target/` viejo hasta comprobar que `check` pasa en verde
con el nuevo. Los `target/` de los worktrees no se tocan. Cuando todo funcione, puedes liberar el
espacio del `target/` principal en C: con `cargo clean` (sin `CARGO_TARGET_DIR` en esa ventana).

### Segunda fase, opcional: `CARGO_HOME`

Basado en Microsoft Learn (Dev Drive) y en la documentación de rustup:

1. Cierra todas las consolas, los editores y los agentes que usen Cargo.
2. **Copia** la carpeta, sin moverla: `robocopy "$env:USERPROFILE\.cargo" R:\cargo /E`.
3. Fija `CARGO_HOME` como variable de usuario: `setx CARGO_HOME R:\cargo`. Microsoft usa `/M` (todo el sistema), pero para una sola persona basta la variable de usuario.
4. En la variable PATH de usuario, cambia `%USERPROFILE%\.cargo\bin` por `R:\cargo\bin`. Rustup exige que `CARGO_HOME\bin` esté en el PATH.
5. Abre una consola nueva y comprueba con `cargo --version`, `rustup show` y `cargo nextest --version`.
6. Si algo falla, borra la variable `CARGO_HOME`, devuelve el PATH a como estaba y sigue usando la copia original, que no se ha tocado.

Que los programas proxy de rustup que viven en `.cargo\bin` funcionen después de copiarlos está
**sin verificar**.

---

## 3. Defender: modo de rendimiento y exclusiones

### Primero: el modo de rendimiento (lo trae el Dev Drive)

Microsoft lo describe así: en un Dev Drive de confianza, Defender analiza los archivos de forma
**asíncrona**. El archivo se abre de inmediato y se analiza después. Según Microsoft, esto protege
«bastante mejor» que excluir carpetas, porque una exclusión no analiza nunca. Microsoft recomienda
este modo por defecto.

Si lo encuentras apagado, enciéndelo en PowerShell como administrador:

```powershell
Set-MpPreference -PerformanceModeStatus Enabled
```

Ojo: `Get-MpPreference` informa el estado al revés de lo que uno espera (1 = activado). Para
confirmarlo, mira **Ver volúmenes** en Seguridad de Windows.

**Riesgo:** un archivo malicioso puede alcanzar a ejecutarse o leerse antes de que termine el
análisis. Es un riesgo bajo si en `R:` solo hay compilaciones de este repo.

### Después, solo si la medición lo justifica: exclusiones

Recomendación: **mide primero con el modo de rendimiento solo.** Añade exclusiones únicamente si el
«después» sigue mostrando tiempo de Defender (ver sección 4). Microsoft insiste en que cada exclusión
es un hueco en la protección y que hay que usarlas solo para resolver un problema concreto.

Cómo funciona cada tipo de exclusión, según Microsoft Learn:

- **Carpeta** (`-ExclusionPath`): no analiza nada dentro de esa carpeta.
- **Proceso** (`-ExclusionProcess`): no analiza los **archivos que ese proceso abre**. El ejecutable del proceso sigue analizándose. Usa siempre la **ruta completa**: un nombre solo, como `rustc.exe`, excluye a cualquier programa con ese nombre en cualquier lugar, incluso en una memoria USB. Además, una exclusión de proceso apaga la protección de red y las reglas ASR para ese proceso.
- **Variables de entorno:** Defender las lee como la cuenta SYSTEM, así que `%USERPROFILE%` escrito literalmente en una exclusión apunta a la carpeta del sistema, no a la tuya. En los comandos de abajo, PowerShell sustituye `$env:USERPROFILE` por tu carpeta antes de guardar la exclusión. Abre PowerShell como administrador **con tu propia cuenta**.

Busca primero dónde están los ejecutables. Las rutas cambian con la versión instalada:

```powershell
Get-ChildItem "$env:USERPROFILE\.rustup\toolchains\*\bin\cargo.exe", "$env:USERPROFILE\.rustup\toolchains\*\bin\rustc.exe"
Get-ChildItem "$env:USERPROFILE\.rustup\toolchains" -Recurse -Filter rust-lld.exe
Get-ChildItem "${env:ProgramFiles}\Microsoft Visual Studio", "${env:ProgramFiles(x86)}\Microsoft Visual Studio" -Recurse -Filter link.exe -ErrorAction SilentlyContinue
```

`cargo.exe` en `.cargo\bin` es solo un proxy de rustup. El que compila de verdad está en `toolchains\<versión>\bin`.

Comandos en PowerShell como administrador. Elige solo las filas que necesites. Para deshacer cualquiera,
usa el mismo comando con `Remove-MpPreference`.

| Exclusión | Comando | Riesgo |
|---|---|---|
| Carpeta `R:\target` | `Add-MpPreference -ExclusionPath 'R:\target'` | Bajo o medio. Ahí solo hay compilados de este repo, pero los binarios de prueba y los `build.rs` que se generan ahí no se analizan. Es innecesaria si el modo de rendimiento basta |
| `rustc.exe` (ruta completa, con `*` para la versión) | `Add-MpPreference -ExclusionProcess "$env:USERPROFILE\.rustup\toolchains\*\bin\rustc.exe"` | **Medio.** `rustc` abre el código de todas las dependencias bajadas de crates.io y carga las macros procedimentales. Un crate malicioso en la cadena de suministro no se analizaría al compilar |
| `cargo.exe` (real, de la cadena de herramientas) | `Add-MpPreference -ExclusionProcess "$env:USERPROFILE\.rustup\toolchains\*\bin\cargo.exe"` | **Medio.** `cargo` descarga y descomprime crates. Lo descargado no se analizaría al escribirse |
| `rust-lld.exe` (ruta que dio la búsqueda) | `Add-MpPreference -ExclusionProcess '<ruta completa de rust-lld.exe>'` | Bajo. Solo lee objetos ya compilados y escribe el ejecutable. Útil cuando el ticket 02 active `rust-lld` |
| `link.exe` de MSVC (ruta que dio la búsqueda) | `Add-MpPreference -ExclusionProcess '<ruta completa de link.exe>'` | Bajo. Igual que el anterior. Sobra si el ticket 02 cambia a `rust-lld` |

Nunca excluyas esto:

- `powershell.exe`, `cmd.exe` ni `bash.exe`. Están en la lista de Microsoft de procesos que no se deben excluir.
- Toda la carpeta `%USERPROFILE%`, ni la carpeta que contiene los perfiles de todos los usuarios. También están en esa lista.
- Los filtros antivirus del Dev Drive (`fsutil devdrv enable /disallowAv`). Microsoft lo marca como de «extrema precaución», y nextest solo lo menciona como algo a probar «según tolerancia al riesgo».

Para ver todas las exclusiones que tienes:

```powershell
$p = Get-MpPreference; 'ExclusionPath','ExclusionProcess' | % { $t=$_; $p.$t | % {[pscustomobject]@{Tipo=$t; Valor=$_}} } | Format-Table -AutoSize
```

La documentación de cargo-nextest (fuente de terceros, no de Microsoft) recomienda el Dev Drive y,
si no hay Dev Drive, excluir `CARGO_HOME`, el repo y `target/`. En los foros de Rust hay reportes
contradictorios: en un caso, desactivar Defender no cambió los tiempos de compilación (es **solo de
foro**). Por eso hay que medir antes de excluir.

---

## 4. Cómo medir antes y después

Se usa **el script de medición del ticket 01** de este cambio. Aún no existe; el ticket lo deja en
`scripts/` o en `tools/fabrica/`. En esta guía se llama `scripts/medir.ps1` como nombre provisional:
vale el nombre que fije el 01. Mide `check` rápido en frío y en tibio, el tiempo por paso, `cargo
build --timings` y la memoria pico.

1. **Antes.** Las cifras del 01 quedan en `evidencia/01-antes.md` (CA-01), con `target/` todavía en C:.
2. **Dev Drive con modo de rendimiento, sin exclusiones.** En la misma ventana:
   ```powershell
   $env:CARGO_TARGET_DIR = 'R:\target\redes-main'
   ./scripts/medir.ps1   # nombre provisional: usa el del ticket 01
   ```
   Corre en frío, con `R:\target\redes-main` vacío, y en tibio, igual que en el 01.
3. **Con exclusiones**, solo si las añades. Repite la misma medición.
4. Anota las tres columnas en `evidencia/05-despues-dev-drive.md` con la fecha, el método y la
   configuración de cada corrida. Si algo empeora, dilo y deshaz ese paso (CA-05).

Condiciones para que la comparación valga:

- Que no corra ninguna otra compilación ni ningún agente. Aquí rige la regla de una compilación a la vez.
- El mismo commit en todas las corridas.
- Corriente conectada si es un portátil.
- Repetir cada medición al menos dos veces.

Para ver cuánto tiempo se lleva Defender, hay una herramienta opcional de Microsoft, el «Performance
Analyzer» (enlazado desde la página del modo de rendimiento):

```powershell
New-MpPerformanceRecording -RecordTo "$env:USERPROFILE\defender-check.etl"   # corre check en otra ventana y pulsa Enter al terminar
Get-MpPerformanceReport -Path "$env:USERPROFILE\defender-check.etl" -TopProcesses 10 -TopPaths 10
```

La sintaxis exacta de estos dos comandos está **sin verificar** en esta guía: revísala en la página
de Microsoft antes de usarlos.

---

## Qué queda sin verificar

- Toda ganancia de tiempo o porcentaje: no hay cifras en `evidencia/` todavía. El ticket 01 da el antes y este ticket el después.
- Si el VHDX dinámico se encoge al borrar archivos, y cuánto espacio real ocupará en C:.
- La secuencia de `diskpart` en Windows 11 Home, y si el disco se vuelve a conectar al reiniciar cuando se crea por consola.
- Si la junction `target` → `R:` se lleva bien con Cargo y con Defender.
- Si los proxies de rustup funcionan después de copiar `CARGO_HOME` a `R:`.
- La ruta exacta de `rust-lld.exe` y de `link.exe` en esta PC: se obtiene con los comandos de búsqueda.
- La sintaxis de `New-MpPerformanceRecording` y `Get-MpPerformanceReport`.

## Fuentes (consultadas el 18/12/2026)

Primarias:
- Microsoft Learn, «Set up a Dev Drive on Windows 11» (requisitos, pasos, VHD o partición, `Format-Volume -DevDrive`, `fsutil devdrv`, caché de Cargo, limitaciones): https://learn.microsoft.com/en-us/windows/dev-drive/
- Microsoft Learn, «Protect Dev Drive using performance mode» (análisis asíncrono, versiones mínimas, `Set-MpPreference -PerformanceModeStatus`, verificación): https://learn.microsoft.com/en-us/defender-endpoint/microsoft-defender-endpoint-antivirus-performance-mode
- Microsoft Learn, «Exclusions in Microsoft Defender Antivirus» (exclusiones de carpeta y de proceso, comodines, variables de entorno bajo SYSTEM): https://learn.microsoft.com/en-us/defender-endpoint/microsoft-defender-antivirus-exclusions-overview
- Microsoft Learn, «Configure custom exclusions for Microsoft Defender Antivirus» (`Add-MpPreference`, `Remove-MpPreference`, listar exclusiones): https://learn.microsoft.com/en-us/defender-endpoint/microsoft-defender-antivirus-exclusions-configure
- Microsoft Learn, «Exclusions to avoid in Microsoft Defender Antivirus»: https://learn.microsoft.com/en-us/defender-endpoint/defender-endpoint-exclusions-common-mistakes
- Microsoft Learn (archivo de Windows Server 2012 R2), «Create vdisk» (diskpart; `maximum` en MB; `type=expandable`): https://learn.microsoft.com/en-us/previous-versions/windows/it-pro/windows-server-2012-r2-and-2012/gg252579(v=ws.11)
- The Cargo Book, «Environment Variables» (`CARGO_HOME`, `CARGO_TARGET_DIR`): https://doc.rust-lang.org/cargo/reference/environment-variables.html
- The rustup book, «Installation» (`RUSTUP_HOME`, `CARGO_HOME`, `CARGO_HOME\bin` en el PATH): https://rust-lang.github.io/rustup/installation/index.html

De terceros:
- cargo-nextest, «Windows» (antivirus y Dev Drive): https://nexte.st/docs/installation/windows/

Solo foro:
- users.rust-lang.org, «Extremely slow Windows compile times» (desactivar Defender no cambió los tiempos en ese caso): https://users.rust-lang.org/t/extremely-slow-windows-compile-times/60688

Del repo, leído el 18/12/2026:
- `AGENTS.md`, «Trampas» (46 GB de `target/`, un `target/` propio por worktree).
- `scripts/check.ps1:268`, `scripts/empaquetar.ps1:31` y `scripts/hornear-cadena.ps1:13` (ruta fija `target/release`).
- `scripts/demo.ps1:58` (respeta `CARGO_TARGET_DIR`).
