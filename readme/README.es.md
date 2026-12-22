<div align="center">

<img src="../resources/logo.svg" width="112" height="112" alt="Logotipo de Argus Nexus">

# Argus Nexus

**Un administrador de tareas de Windows rápido, moderno y completo**

Proyecto independiente basado en Argus 0.8.0, mantenido por **worlt**.

[简体中文](../README.md) · [繁體中文](README.zh-TW.md) · [English](README.en.md) · **Español** · [Deutsch](README.de.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Français](README.fr.md) · [Русский](README.ru.md)

[Funciones de Nexus](#funciones-de-argus-nexus) · [Memoria](#prueba-de-memoria-en-un-pc) · [Argus upstream](https://github.com/Ray-lea/Argus) · [Descargas](#descargas) · [Documentación](#documentación) · [Sitio web](https://argus-nexus-silk.vercel.app)

</div>

Argus Nexus conserva las funciones principales de Argus y mantiene de forma independiente su interfaz, actualizaciones y publicaciones. Las descargas, el sitio, la comunidad y las firmas de Argus pertenecen al [proyecto upstream](https://github.com/Ray-lea/Argus).

## Funciones de Argus Nexus

### Modo de fondo ultraligero

Al ocultar la ventana principal se liberan recursos de la interfaz y se mantienen las monitorizaciones activadas. Se puede cambiar desde la configuración, el panel de la bandeja o el menú de la bandeja del sistema.

### Importación de datos y snapshots del historial

Es posible previsualizar y seleccionar la configuración antes de importarla. Los archivos de origen permanecen intactos y la importación se puede deshacer. Los snapshots del historial se pueden consultar en modo de solo lectura.

### Identidad de instalación y monitor de la barra de tareas

El ejecutable instalado usa `ArgusNexus.exe` y conserva la compatibilidad con las entradas existentes de `argus.exe`. El monitor de la barra de tareas añade **potencia** y **potencia de carga**. La carga es positiva y la descarga negativa.

### Consulta de archivos mejorada

Argus 0.8.0 ya permitía arrastrar archivos y carpetas a la ventana para encontrar los procesos que los usan. Nexus amplía esa función con un botón en la barra de páginas, Ctrl+L, entrada de rutas en formatos habituales y finalización conjunta tras confirmarla.

### Formatos de rutas

El campo de ruta admite estos formatos habituales. Las variables de entorno se expanden primero y la ruta resultante debe ser absoluta.

| Formato | Ejemplo |
| --- | --- |
| Ruta absoluta de Windows | `D:\Projects\demo.txt` |
| Ruta entre comillas copiada del Explorador | `"D:\Projects\demo file.txt"` |
| URL `file:` | `file:///D:/Projects/My%20Files/demo.txt` |
| Variable de entorno | `%USERPROFILE%\Downloads\demo.zip` |
| Barras diagonales | `D:/Projects/demo.txt` |
| Barras invertidas repetidas | `D:\\Projects\\demo.txt` |
| Ruta de red UNC | `\\server\share\demo.txt` |

Se rechazan las rutas relativas.

## Prueba de memoria en un PC

En una prueba en el mismo equipo, el modo normal usó unos 101,9 MB y el modo ultraligero unos 12,5 MB. El uso real varía según el hardware, los controladores y las monitorizaciones activadas.

| Modo normal | Modo ultraligero |
| --- | --- |
| <img src="../docs/images/nexus/memory-normal-mode.png" width="100%" alt="Uso de memoria de Argus Nexus en modo normal"> | <img src="../docs/images/nexus/memory-ultra-lightweight.png" width="100%" alt="Uso de memoria de Argus Nexus en modo ultraligero"> |

## Argus upstream

Los procesos, el rendimiento, el historial, los bloqueos de archivos, los servicios, el inicio, las conexiones y los datos de hardware proceden de [Ray-lea/Argus](https://github.com/Ray-lea/Argus).

## Descargas

Descarga el instalador o la versión portable de Nexus desde [GitHub Releases](https://github.com/worlt/argus-nexus/releases/latest).

## Documentación

La documentación detallada está principalmente en chino simplificado e incluye inicio rápido, hardware, desarrollo, arquitectura y problemas conocidos.

## Requisitos del sistema

Windows 10 22H2 o posterior, x64 o ARM64, con un dispositivo gráfico y controlador compatibles con DirectX 11. Consulta la [compatibilidad de hardware y sistema](../docs/guide/hardware-data.md).

## Licencia

Argus Nexus se distribuye bajo [AGPL-3.0-or-later](../LICENSE). La procedencia y los derechos se describen en [NOTICE.md](../NOTICE.md).
