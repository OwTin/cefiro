# Céfiro — Navegador web ligero para PC y Android

> **Rápido como el viento. Optimizado para PC (Windows en Rust) y Android.**

**Céfiro** es un navegador web minimalista y optimizado para **PC (Windows)** y **Android**, pensado para navegar sin telemetría, con el mínimo consumo de recursos y con un bloqueador calibrable.

## Versión PC (Windows — Rust)
Escrita en **Rust** (`tao` + `wry` sobre **WebView2** nativo) con un ejecutable de apenas **0.63 MB**:
- **Pestañas múltiples y barra inteligente:** atajos `Ctrl+T`, `Ctrl+W`, `Ctrl+L`, `F5` y página de inicio instantánea.
- **Selector de buscador integrado:** cambia al instante entre **Google**, **DuckDuckGo**, **Bing** y **Brave**.
- **Escudo antirastreadores calibrable (4 niveles):** `Off`, `Suave`, `Medio` y `Estricto`, con contador en vivo.
- **Filtro ligero para YouTube:** oculta banners/overlays publicitarios, silencia y adelanta anuncios de video, y pulsa *Saltar* automáticamente.
- **Autolimpiador de RAM (< 250 MB):** monitorea el consumo real y recorta memoria inactiva automáticamente al acercarse a **250 MB**, con tope de memoria JS (`128 MB`) y arranque rápido.
- **Marcadores persistentes:** guardados localmente en `%APPDATA%\rust-mini-browser\bookmarks.json`.
- **Disponible en versión Portable e Instalador (Setup).**

## Versión Android (`android/`)
Proyecto ligero en **Kotlin + Android WebView** (sin librerías pesadas) con:
- **Mismo escudo calibrable (4 niveles):** `Off`, `Suave`, `Medio` y `Estricto` interceptando peticiones de red en vivo.
- **Filtro ligero para YouTube** y **selector de buscador** (**Google**, **DuckDuckGo**, **Bing** y **Brave**).
- **Icono oficial de Céfiro** en tonos rosa y morado oscuro.

Para compilar el `.apk`: abre la carpeta `android/` en **Android Studio** y ejecuta *Build → Build APK(s)*.

## ¿Quién soy?
Un creador independiente innovando con pocos recursos y mucha curiosidad — demostrando que el software útil, rápido y con identidad propia no necesita equipos enormes ni aplicaciones pesadas.

## Compilación PC (Windows)
```powershell
cargo build --release
```
El binario optimizado se genera en `target\release\rust-mini-browser.exe`.
