# Austausch mit Visio und draw.io

ShapePilot liest und schreibt die Formate von Visio (ab Visio 2013, .vsdx und .vssx) und draw.io (diagrams.net) sowie CAD-Zeichnungen als DXF und DWG. So kannst du vorhandene Zeichnungen weiterbearbeiten und deine Zeichnungen an Leute weitergeben, die mit diesen Programmen arbeiten.

## Visio-Zeichnungen öffnen

**Datei › Öffnen…** öffnet eine Visio-Zeichnung (.vsdx) direkt. ShapePilot übernimmt:

- alle Seiten mit Format und Maßstab, Hintergrundseiten als Hintergrundblätter,
- Shapes mit Geometrie, Text, Format, Formatvorlagen, Ebenen und Shape-Daten,
- Gruppen mit ihrem Auswahlverhalten,
- Verbinder mit ihren Klebungen,
- die Master der Dokumentschablone,
- Bilder; Vektorbilder im Format EMF oder WMF werden als Zeichnung dargestellt.

Nach dem Öffnen meldet die Statusleiste, wie viele Seiten, Shapes und Verbinder gelesen wurden und wie viele Verbinderenden kleben. Schraffuren und Füllmuster kommen als Muster an und lassen sich im Format-Fenster ändern (Kapitel 8). Die alten Farbverläufe von Visio, die dort als Muster 25 bis 40 zählen, werden zu einer Mischfarbe; die Meldung nennt ihre Zahl. Klebt ein Verbinder an einer Stelle ohne Verbindungspunkt, bekommt das Shape beim Export nach Visio dort einen; draw.io merkt sich die Stelle selbst. Linienenden, die es in ShapePilot nicht gibt, werden durch das ähnlichste ersetzt. Was ShapePilot nicht lesen kann – etwa eingebettete Office-Objekte –, erscheint als Platzhalter.

Gespeichert wird die geöffnete Zeichnung als ShapePilot-Zeichnung (.spdx). Die Visio-Datei bleibt unverändert.

Ältere Visio-Formate (.vsd, .vss) lassen sich noch nicht öffnen; sie folgen in einer späteren Version. Bis dahin hilft es, sie in Visio als .vsdx zu speichern.

## Visio-Schablonen übernehmen

Im Schablonenmenü (Zahnrad im Fenster Schablonen) übernimmt **Visio-Schablone importieren…** eine Visio-Schablone (.vssx) als ShapePilot-Schablone. Die Meldung danach nennt die Zahl der Master und der Bilder, die nur als Platzhalter übernommen werden konnten. Die neue Schablone liegt im Schablonenordner und lässt sich wie jede eigene Schablone bearbeiten.

## Als Visio-Zeichnung exportieren

**Datei › Als Visio-Zeichnung exportieren…** schreibt die Zeichnung als .vsdx-Datei, die Visio öffnen und weiterbearbeiten kann:

- Seiten, Shapes, Text, Formate, Ebenen und Shape-Daten,
- Verbinder mit ihren Klebungen,
- Bilder; Formate, die Visio nicht kennt, werden in PNG umgewandelt; EMF-Bilder gehen unverändert zurück,
- die Master der Dokumentschablone als Visio-Master. Shapes aus Mastern verweisen darauf und speichern nur, was von ihrem Master abweicht – so lässt sich die Zeichnung in Visio mit Schablone weiterbearbeiten. Der Verbinder-Master heißt „Dynamic connector“, wie Visio ihn erwartet,
- Rahmen und Schriftfeld als Hintergrundseite.

Einige Dinge kennt Visio nicht oder anders. Die Meldung nach dem Export nennt, was betroffen ist:

- Konstruktionslinien und Führungskreuze entfallen,
- Shapes, die in ShapePilot an einer Linie eingerastet sind, haften in Visio nicht,
- ShapePilot-eigene Formeln werden als feste Werte geschrieben.

> **Tipp:** Willst du sicherstellen, dass ein Empfänger die Zeichnung genau so sieht wie du, schicke zusätzlich ein PDF mit.

## draw.io

### Öffnen und einfügen

**Datei › Öffnen…** öffnet auch draw.io-Zeichnungen (.drawio und .xml). **Einfügen › Seiten › draw.io-Zeichnung…** fügt die Seiten einer draw.io-Zeichnung nach der aktuellen Seite in die offene Zeichnung ein.

Übernommen werden Seiten, Ebenen, Shapes, Text, Formate, Gruppen, Bilder und Verbinder mit ihren Klebungen. Bilder, die draw.io nur verlinkt statt eingebettet hat, erscheinen als Platzhalter; Symbole aus draw.io-Bibliotheken, die ShapePilot nicht kennt, als Rechteck mit ihrer Beschriftung. Die Meldung nach dem Öffnen nennt beides.

### Exportieren

**Datei › Als draw.io-Zeichnung exportieren…** schreibt eine .drawio-Datei mit Seiten, Ebenen, Shapes, Verbindern, Gruppen und Bildern. Rahmen, Ansichtsfenster und Hintergründe werden als einfache Shapes und Bilder geschrieben, weil draw.io sie nicht kennt. draw.io (diagrams.net) ist kostenlos im Browser und als Desktop-Programm erhältlich – ein guter Weg, eine Zeichnung an Leute ohne Visio weiterzugeben, die sie bearbeiten sollen.

## Muster in anderen Programmen

- **Visio** hat 23 feste Muster und keinen eigenen Abstand. Beim Export nimmt ShapePilot das ähnlichste, eine technische Schraffur wird dort also zu einer einfachen. Kommt die Datei zurück, stehen Muster, Abstand und Winkel wieder da, solange das Muster in Visio nicht geändert wurde.
- **draw.io** kennt Schraffur, Kreuzschraffur und Punkte, dazu Abstand und Winkel. Eine Hintergrundfarbe hat es dabei nicht; ShapePilot merkt sie sich für den Rückweg.
- **DXF und DWG** bekommen eine echte Schraffur mit allen Linien, Abstand, Winkel und Hintergrundfarbe. Schraffuren aus CAD-Zeichnungen werden zu Flächen mit Muster; kennt ShapePilot es nicht, behält es seinen Namen und seine Linien und lässt sich in Farbe, Abstand und Winkel ändern.

## DXF und DWG

### Einfügen

CAD-Zeichnungen fügst du mit **Einfügen › Grafik › CAD-Zeichnung…** ein; Kapitel 3 beschreibt das Fenster und was aus der Zeichnung wird.

### Als DXF oder DWG exportieren

**Datei › Als DXF oder DWG exportieren…** schreibt die aktuelle Seite oder alle Seiten. Bei allen Seiten entsteht je Seite eine Datei; vorhandene Dateien werden dabei nicht überschrieben.

Geschrieben wird in wirklicher Größe in mm: Ein Schrank, der im Maßstab 1:20 auf dem Blatt 30 mm breit ist, wird in der CAD-Datei 600 mm breit.

- Ebenen, Farben, Linienarten, Linienstärken und Texte gehen mit.
- Gruppen werden Blöcke, ihre Shape-Daten unsichtbare Attribute.
- Maße werden echte CAD-Maße, die im CAD-Programm änderbar bleiben.
- Verbinder werden Linien, Rahmen und Hintergrundseiten gehen als Linien und Text mit.

Weiße Füllungen und Bilder aus Pixeln fehlen in der Datei; ist in einem Text nur ein Teil fett oder farbig, geht diese Auszeichnung verloren.

> **DXF oder DWG?** Nimm im Zweifel DXF: Es ist besser erprobt, und jedes CAD-Programm liest es. Verlangt der Empfänger DWG, prüfe das Ergebnis vorher in einem CAD-Programm.

## Übersicht

| Format | Öffnen | Einfügen | Exportieren |
|---|---|---|---|
| ShapePilot-Zeichnung (.spdx) | ja | Seiten über Verschieben/Kopieren nach… | – (Speichern) |
| ShapePilot-Vorlage (.sptx) | ja (als neue Zeichnung) | – | Als Vorlage speichern |
| ShapePilot-Schablone (.spss) | ja (Schablonenmenü) | – | Schablone speichern |
| Visio-Zeichnung (.vsdx) | ja | – | ja |
| Visio-Schablone (.vssx) | importieren | – | – |
| draw.io (.drawio, .xml) | ja | ja | ja |
| CAD-Zeichnung (.dxf, .dwg) | – | ja | ja |
| PDF | als Hintergrund | – | ja |
| Bilder (PNG, JPEG, GIF, BMP, WebP, TIFF) | – | ja | – |
