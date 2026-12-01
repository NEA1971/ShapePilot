<p align="center">
  <img src="assets/app-icon/hicolor/256x256/apps/io.github.nea1971.ShapePilot.png" width="128" height="128" alt="ShapePilot icon: a set square with two connected shapes">
</p>

# ShapePilot

**Deutsch:** ShapePilot soll ein modernes Zeichenprogramm im Stil des klassischen Visio (Version 4 / 2000) werden: Shapes aus Schablonen, Verbinder mit Klebepunkten, Shape-Daten – mit der Präzision eines CAD-Programms darunter. Basis ist die Engine von [CADCraft](https://github.com/storytold/cadcraft).

**English:** ShapePilot aims to be a modern drawing program in the style of classic Visio (version 4 / 2000): shapes from stencils, glued connectors, shape data – with CAD precision underneath. It is built on the engine of [CADCraft](https://github.com/storytold/cadcraft).

## Stand / Status

Version 0.5.0: Objekte zeichnen und bearbeiten – Rechteck, Ellipse, Linie, Text; auswählen, verschieben, kopieren, Größe ändern, drehen, Text bearbeiten; Größe & Position; Rückgängig/Wiederholen; Fangen an Objektpunkten; Dialog Ausrichten und Kleben. Version 0.4.7: Rahmen mit Außen- und Innenlinie (Abstand zum Papierrand bis zum Außenrahmen, einstellbare Rahmenstärke), Faltmarken nach DIN 824, rechtlicher Hinweis, Zeichnungssprache und Datumsformat, neue Felder für Kopf- und Fußzeile. Version 0.4.5: Mehrere Seiten (Reiter unten) und Rahmen-Manager – Zeichnungsrahmen als Vorlagen im Programm, automatisch symmetrische Feldeinteilung nach ISO 5457, Mittenmarken, Kopf- und Fußzeile, Schriftkopf einfach oder nach DIN EN ISO 7200, Rahmen je Seite; Zeichnungseigenschaften füllen den Schriftkopf. Version 0.4.4: Befehlssuche mittig in der Schnellzugriffsleiste; Inhalte direkt per Ziehen aus dem Hauptfenster lösen und schwebende Fenster per Ziehen wieder andocken. Version 0.4.3: Inhalte der Seitenleisten per Greiffeld verschieben (Drag & Drop, Andock-Zonen an den Fensterrändern) und als eigenständige Fenster schweben lassen, auch auf einem zweiten Monitor. Version 0.4.2: Führungskreuz aus der Linealecke (Strg+Ziehen setzt den Nullpunkt), konfigurierbare Seitenleisten links/rechts/oben/unten mit mehreren Inhalten, automatischem Ausblenden, Schwenken & Zoomen und Linienliste. Version 0.4.1: Konstruktionslinien (unendlich, wie Führungslinien) über zwei Punkte, Punkt und Winkel, waagerecht, senkrecht, parallel im Abstand und als Winkelhalbierende, mit Eingabezeile, Fangen an Linien und Schnittpunkten. Version 0.4.0: Blatt und Ansicht – graue Arbeitsfläche um die Seite, Zoom und Verschieben (Mausrad wahlweise wie CAD oder wie Visio), Zoom-Regler in der Statusleiste, Raster über die ganze Fläche (variabel oder fest, Linien oder Punkte, Farbe, Strichstärke, Hauptlinien, Ursprung), Lineale mit verschiebbarem Nullpunkt und Zeigermarke, Führungslinien, Seite einrichten (A0–A5, Letter, Legal, frei; hoch/quer; Maßstab; mm/cm/m/Zoll), Dialoge „Lineal und Raster“, „Seite einrichten“ und „Optionen“. Darauf aufbauend: Ribbon mit allen Befehlen (auch den in Visio verschwundenen), klassisches Menü, Schnellzugriffsleiste, Befehlssuche (Deutsch/Englisch), Fang-Schalter in der Statusleiste; die CADCraft-Oberfläche startet mit `--cad`. Objekte zeichnen, Speichern und Drucken folgen mit Version 0.5.

## Builds

GitHub Actions baut bei jedem Push auf `main` ein AppImage (Linux x86_64) und ein portables ZIP (Windows x64), siehe `.github/workflows/shapepilot-build.yml`.

## Lizenz / License

MIT OR Apache-2.0, wie CADCraft. Siehe `LICENSE-MIT`, `LICENSE-APACHE` und `NOTICE`.
ShapePilot is not affiliated with the ArtCraft Team, Storyteller or Autodesk, Inc.
The original CADCraft README is kept in `docs/README-CADCraft.md`.
