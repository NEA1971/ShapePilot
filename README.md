<p align="center">
  <img src="assets/app-icon/hicolor/256x256/apps/io.github.nea1971.ShapePilot.png" width="128" height="128" alt="ShapePilot icon: a set square with two connected shapes">
</p>

# ShapePilot

**Deutsch:** ShapePilot soll ein modernes Zeichenprogramm im Stil des klassischen Visio (Version 4 / 2000) werden: Shapes aus Schablonen, Verbinder mit Klebepunkten, Shape-Daten – mit der Präzision eines CAD-Programms darunter. Basis ist die Engine von [CADCraft](https://github.com/storytold/cadcraft).

**English:** ShapePilot aims to be a modern drawing program in the style of classic Visio (version 4 / 2000): shapes from stencils, glued connectors, shape data – with CAD precision underneath. It is built on the engine of [CADCraft](https://github.com/storytold/cadcraft).

## Stand / Status

Version 0.3.1: Ribbon-Oberfläche mit den Reitern Start, Einfügen, Format, Shape, Seite, Daten, Ansicht, Extras (an Visio 2000 angelehnt, inkl. der später verschwundenen Funktionen), Statusleiste mit Fang-Schaltern wie in CAD; (klassisch oder vereinfacht, alternativ klassisches Menü) mit allen Befehlen, Schnellzugriffsleiste und Befehlssuche (Deutsch/Englisch); die CADCraft-Oberfläche startet mit `--cad`. Zeichnen folgt ab Version 0.4.

## Builds

GitHub Actions baut bei jedem Push auf `main` ein AppImage (Linux x86_64) und ein portables ZIP (Windows x64), siehe `.github/workflows/shapepilot-build.yml`.

## Lizenz / License

MIT OR Apache-2.0, wie CADCraft. Siehe `LICENSE-MIT`, `LICENSE-APACHE` und `NOTICE`.
ShapePilot is not affiliated with the ArtCraft Team, Storyteller or Autodesk, Inc.
The original CADCraft README is kept in `docs/README-CADCraft.md`.
