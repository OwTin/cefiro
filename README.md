# Céfiro — Navegador web ligero en Rust

> **Rápido como el viento. Apenas 0.63 MB.**

**Céfiro** es un navegador web minimalista y optimizado escrito en **Rust** (`tao` + `wry` sobre **WebView2** nativo en Windows). Nació con una idea simple: navegar sin telemetría, sin instalaciones gigantes y con el mínimo consumo de memoria posible.

## Características principales
- **Ultraligero:** ejecutable nativo optimizado para tamaño (`opt-level = "z"`, `lto = true`, `strip = true`).
- **Pestañas múltiples y barra inteligente:** atajos `Ctrl+T`, `Ctrl+W`, `Ctrl+L`, `F5` y página de inicio instantánea.
- **Selector de buscador integrado:** cambia al instante entre **Google**, **DuckDuckGo**, **Bing** y **Brave** desde la barra superior.
- **Escudo antirastreadores calibrable (4 niveles):** `Off`, `Suave`, `Medio` y `Estricto`, con contador en vivo.
- **Filtro ligero para YouTube:** oculta banners/overlays publicitarios, silencia y adelanta anuncios de video, y pulsa *Saltar* automáticamente.
- **Marcadores persistentes:** guardados localmente en `%APPDATA%\rust-mini-browser\bookmarks.json`.
- **Disponible en versión Portable e Instalador (Setup).**

## ¿Quién soy?
Un creador independiente innovando con pocos recursos y mucha curiosidad — demostrando que el software útil, rápido y con identidad propia no necesita equipos enormes ni aplicaciones pesadas.

## Compilación en Windows
```powershell
cargo build --release
```
El binario optimizado se genera en `target\release\rust-mini-browser.exe`.
