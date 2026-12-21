# Drucken und PDF

## Was gedruckt wird

Gedruckt und ins PDF geschrieben werden die Shapes, der Rahmen, die Zeichnungsköpfe, Ansichtsfenster und Hintergründe, deren Haken **Drucken und im PDF** gesetzt ist. Nicht gedruckt werden:

- Raster, Führungslinien, Führungskreuze und Konstruktionslinien,
- Markierungen, Griffe und Verbindungspunkte,
- Shapes auf Ebenen ohne den Haken **Drucken** und auf ausgeblendeten Ebenen,
- Shapes, deren Formel **Sichtbar** FALSE ergibt,
- ein leerer Logo-Platzhalter und Hinweise wie „teilweise dargestellt“.

Hintergrundblätter werden nicht als eigene Seiten gedruckt, sondern nur hinter den Seiten, die sie benutzen.

## Seitenansicht

**Ansicht › Zoom › Seitenansicht** ([Strg]+[F2]) zeigt die Seiten so, wie sie gedruckt werden – ohne Raster, Hilfslinien und Markierungen.

| Aktion | Wie |
|---|---|
| Zoomen | Mausrad |
| Verschieben | Ziehen |
| Ganze Seite | Doppelklick |
| Blättern | [Bild auf] und [Bild ab] oder die Pfeile |
| Schließen | [Esc] oder **Schließen** |

## Als PDF exportieren

**Datei › Als PDF exportieren…** schreibt die Zeichnung als PDF-Datei. Jede Seite wird eine PDF-Seite genau im Blattformat der Seite – im Maßstab 1 : 1 und ohne Druckränder. Das PDF ist vektorbasiert: Linien und Texte bleiben beim Vergrößern scharf, Texte lassen sich im PDF durchsuchen.

- **Seiten:** alle, die aktuelle Seite oder ein Bereich von – bis.
- **Farbe:** in **Farbe**, in **Graustufen** oder in **Schwarzweiß** – etwa für Pläne, die auf einem Schwarzweiß-Kopierer vervielfältigt werden.

> **Tipp:** Ein PDF ist der sicherste Weg, eine Zeichnung an jemanden weiterzugeben, der ShapePilot nicht hat. Für Leute mit Visio oder draw.io gibt es außerdem den Export in deren Formate (Kapitel 14).

## Drucken

**Datei › Drucken…** ([Strg]+[P]) druckt die Zeichnung. Der Ablauf unterscheidet sich zwischen Linux und Windows.

### Unter Linux

ShapePilot zeigt einen eigenen Druckdialog mit den Druckern des Systems (CUPS):

- **Drucker**, **Papier** und **Kopien**,
- **Seiten:** alle, die aktuelle oder ein Bereich,
- **Größe:** **Originalgröße (1:1)** oder **An Papier anpassen**; daneben steht der sich ergebende Maßstab in Prozent,
- **Druckrand:** ShapePilot fragt den Drucker nach seinem nicht bedruckbaren Rand. Lässt er sich nicht sicher erkennen oder stimmt er nicht, legst du ihn mit **Druckrand selbst festlegen** fest.

Liegen bei Originalgröße Teile des Blatts außerhalb des bedruckbaren Bereichs, warnt der Dialog, dass sie abgeschnitten werden. **Seitenvorschau** zeigt die Seiten so, wie sie mit diesen Einstellungen gedruckt werden.

### Unter Windows

Nach **Drucken…** wählst du Drucker, Papier, Ausrichtung und Anzahl im gewohnten Windows-Druckdialog. Ist unter Windows kein Drucker eingerichtet, meldet ShapePilot das; es genügt auch „Microsoft Print to PDF“, oder du exportierst direkt als PDF.

> **Für Visio-Umsteiger:** Eine Seite in ShapePilot entspricht immer genau einem Blatt. Große Pläne druckst du mit **An Papier anpassen** verkleinert oder exportierst sie als PDF im Originalformat für den Plotter. Das Aufteilen einer Seite auf mehrere Druckblätter („Seitenumbrüche“) folgt in einer späteren Version.
