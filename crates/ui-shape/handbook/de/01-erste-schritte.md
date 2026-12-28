# Erste Schritte

## ShapePilot installieren

ShapePilot gibt es für Linux und Windows. Jede Version steht als Release auf GitHub bereit (github.com/NEA1971/ShapePilot, Bereich „Releases“) und enthält ShapePilot in drei Formen:

- **Linux:** eine AppImage-Datei. Sie wird nicht installiert, sondern nur ausführbar gemacht (Rechtsklick › Eigenschaften › „Als Programm ausführen“ oder `chmod +x`) und dann gestartet.
- **Windows-Setup:** installiert ShapePilot wie ein gewöhnliches Programm, legt Startmenü-Einträge an und ordnet die Dateitypen zu.
- **Windows portabel:** eine ZIP-Datei zum Auspacken in einen beliebigen Ordner, ohne Installation. Gedacht für Rechner, auf denen du nichts installieren darfst.

Daneben liegt der **ShapePilot Viewer** in denselben drei Formen, für alle, die Zeichnungen nur ansehen, prüfen oder freigeben (Kapitel 19).

Beim ersten Start fragt ShapePilot, ob Zeichnungen (.spdx), Vorlagen (.sptx) und Schablonen (.spss) künftig per Doppelklick mit ShapePilot geöffnet werden sollen. Die Antwort lässt sich jederzeit unter **Datei › Einstellungen… › Allgemein › Dateitypen** ändern.

**Hilfe › Nach Updates suchen…** fragt bei GitHub, ob es eine neuere Version gibt, und lädt sie auf Wunsch herunter: unter Linux wird die neue AppImage-Datei neben die laufende gelegt, unter Windows landet das Setup im Ordner „Downloads“.

## Die Dateien von ShapePilot

| Endung | Art | Inhalt |
|---|---|---|
| .spdx | Zeichnung | Seiten, Shapes, Formatvorlagen, Master und Eigenschaften einer Zeichnung |
| .sptx | Vorlage | eine Zeichnung, aus der neue Zeichnungen entstehen |
| .spss | Schablone | eine Sammlung von Mastern zum Ziehen auf die Seite |

Daneben öffnet ShapePilot Visio-Zeichnungen (.vsdx) und draw.io-Zeichnungen (.drawio) und übernimmt Visio-Schablonen (.vssx). Mehr dazu in Kapitel 14.

## Die erste Zeichnung

Am schnellsten lernst du ShapePilot kennen, wenn du ein kleines Schema zeichnest. Das folgende Beispiel zeigt die wichtigsten Handgriffe in zehn Minuten.

### So geht's: ein kleines Schema

1. Starte ShapePilot. Es öffnet sich eine leere Zeichnung mit einer Seite im Format A4 quer.
2. Links siehst du die **Schablonen**. Klappe die Schablone **Standardformen** auf und ziehe ein **Rechteck** auf die Seite.
3. Ziehe ein zweites Rechteck rechts daneben. Beim Ziehen fängt das Shape am Raster und an den Kanten des ersten Rechtecks, so landet es leicht auf derselben Höhe.
4. Doppelklicke auf das erste Rechteck und tippe „Steuerung“. Ein Klick daneben oder [Esc] beendet die Eingabe. Beschrifte das zweite Rechteck mit „Antrieb“.
5. Wähle im Menüband **Start › Werkzeuge › Verbinder** ([Strg]+[3]). Ziehe vom ersten zum zweiten Rechteck. Wenn das Ende über dem Ziel grün wird, klebt der Verbinder.
6. Schalte mit **Start › Werkzeuge › Zeigertool** ([Strg]+[1]) zurück und verschiebe ein Rechteck: Der Verbinder geht mit.
7. Markiere beide Rechtecke (Klick auf das erste, [Umschalt]+Klick auf das zweite) und wähle im Menüband **Start › Farben › Füllung** eine Farbe.
8. Speichere mit [Strg]+[S]. Beim ersten Speichern fragt ShapePilot nach Ordner und Name; die Zeichnung bekommt die Endung .spdx.

> **Tipp:** Hast du dich vertan, nimmt [Strg]+[Z] den letzten Schritt zurück, [Strg]+[Y] stellt ihn wieder her. Die Liste der Schritte reicht weit zurück.

## Zeichnungen anlegen, öffnen und speichern

### Neu

**Datei › Neu** ([Strg]+[N]) zeigt eine **Leere Zeichnung** und die Vorlagen aus dem Vorlagenordner. Eine Vorlage ist eine Zeichnung mit fertig eingestellten Seiten, Rahmen, Formatvorlagen und Schablonen; aus ihr entsteht eine neue, noch unbenannte Zeichnung, die Vorlage selbst bleibt unverändert.

Ist schon eine Zeichnung offen, öffnet sich die neue in einem eigenen Fenster. Jedes Fenster ist eine eigene Zeichnung; zwischen den Fenstern lassen sich Shapes über die Zwischenablage und ganze Seiten über **Verschieben/Kopieren nach…** austauschen (Kapitel 9).

### Öffnen

**Datei › Öffnen…** ([Strg]+[O]) öffnet ShapePilot-Zeichnungen und -Vorlagen sowie Visio-Zeichnungen (.vsdx). **Datei › Zuletzt verwendet** zeigt die letzten Zeichnungen; mit der Nadel angeheftete bleiben oben stehen, nicht mehr vorhandene Dateien sind als „nicht gefunden“ markiert und lassen sich aus der Liste entfernen.

Ist eine Datei bereits in einem anderen ShapePilot-Fenster offen, meldet ShapePilot das und öffnet sie kein zweites Mal – so können nicht zwei Fenster dieselbe Datei überschreiben.

### Speichern

- **Speichern** ([Strg]+[S]) schreibt die Zeichnung in ihre Datei.
- **Speichern unter…** ([Strg]+[Umschalt]+[S]) speichert unter neuem Namen oder in einem anderen Ordner.
- **Als Vorlage speichern…** legt die Zeichnung als Vorlage (.sptx) in den Vorlagenordner. Sie erscheint dann unter **Datei › Neu**.

ShapePilot legt beim Speichern auf Wunsch eine Sicherungskopie der vorherigen Fassung an (Name.spdx.bak) und sichert offene Zeichnungen automatisch in einstellbaren Abständen. Stürzt das Programm ab oder fällt der Strom aus, bietet ShapePilot beim nächsten Start an, die automatisch gesicherte Fassung wiederherzustellen. Beides stellst du unter **Datei › Einstellungen… › Speichern und Ordner** ein.

> **Für Visio-Umsteiger:** Eine Visio-Zeichnung lässt sich direkt öffnen. Gespeichert wird sie danach als ShapePilot-Zeichnung (.spdx); eine .vsdx-Datei entsteht über **Datei › Als Visio-Zeichnung exportieren…** (Kapitel 14).

### Schließen und Beenden

**Datei › Schließen** schließt die Zeichnung, **Datei › Beenden** das ganze Programm. Gibt es ungespeicherte Änderungen, fragt ShapePilot vorher: **Speichern**, **Nicht speichern** oder Abbrechen.

## Die Zeichnung in drei Begriffen

Drei Begriffe tauchen im ganzen Handbuch auf:

- **Shape:** jedes Objekt auf der Seite – ein Rechteck, eine Linie, ein Text, ein Bild, ein Verbinder oder eine Gruppe aus mehreren Shapes. Jedes Shape hat eine Lage, eine Größe, einen Winkel, ein Format und kann Text und Daten tragen.
- **Master:** die Vorlage eines Shapes in einer Schablone. Ziehst du einen Master auf die Seite, entsteht eine Kopie, die mit ihrem Master verbunden bleibt. Ändert sich der Master, können alle Kopien nachgezogen werden (Kapitel 4).
- **Seite:** eine Zeichenfläche mit eigenem Papierformat, Maßstab, Rahmen und eigenen Ebenen. Eine Zeichnung hat eine oder mehrere Seiten; dazu kommen Hintergrundblätter, die hinter anderen Seiten liegen (Kapitel 9).

## Die CAD-Oberfläche

ShapePilot baut auf dem CAD-Programm CADCraft auf und bringt es mit. **Extras › CAD › CAD-Oberfläche öffnen** startet es als eigenes Programm. ShapePilot fragt vorher nach ungespeicherten Änderungen und wird dann beendet. Einen Weg zurück gibt es in der CAD-Oberfläche nicht: Beende sie und starte ShapePilot neu. Die CAD-Oberfläche ist für reine CAD-Arbeit gedacht und wird in diesem Handbuch nicht beschrieben; alles Folgende bezieht sich auf die ShapePilot-Oberfläche.

Für die CAD-Oberfläche gibt es eine ausführliche Anleitung des CADCraft-Projekts im Internet: **cadcraft.org/tutorials** (auf Englisch). Sie erklärt Schritt für Schritt Befehlszeile, Koordinateneingabe, Zeichnen, Fangen, Bearbeiten (etwa Versetzen, Stutzen, Abrunden), Layer, Bemaßung, Schraffuren, Blöcke, Layouts und den Austausch von DXF- und DWG-Dateien.
