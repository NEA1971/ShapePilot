# Seiten, Hintergrundblätter, Ansichten und Ansichtsfenster

## Seiten

Eine Zeichnung besteht aus einer oder mehreren Seiten, höchstens 999. Jede Seite hat ihr eigenes Papierformat, ihren Maßstab, ihren Rahmen, ihre Ebenen und ihren Hintergrund.

### Die Seitenreiter

Unter der Zeichenfläche steht für jede Seite ein Reiter.

- **Klick** wechselt zur Seite. [Strg]+[Bild auf] und [Strg]+[Bild ab] blättern zur vorigen und nächsten Seite.
- **Doppelklick** benennt die Seite um. Namen müssen innerhalb der Zeichnung eindeutig sein.
- **[Strg]+Klick** nimmt weitere Seiten in die Auswahl, **[Umschalt]+Klick** einen ganzen Bereich. Mehrere ausgewählte Seiten lassen sich gemeinsam löschen oder verschieben.
- **Rechtsklick** öffnet das Menü mit **Neue Seite**, **Seite duplizieren**, **Umbenennen**, **Verschieben/Kopieren nach…**, **Als Hintergrundblatt** bzw. **Wieder als Seite**, **Seite löschen**, **Nach links verschieben** und **Nach rechts verschieben**.

Sind mehr Seiten da, als Reiter Platz haben, blättern die Pfeile am Rand durch die Reiter; **Alle Seiten** zeigt eine Liste zum Springen.

### Seiten anlegen, kopieren, löschen

- **Einfügen › Seiten › Neue Seite** fügt nach der aktuellen Seite eine leere Seite ein. Sie bekommt die Seiteneinstellungen der Vorgabe und übernimmt Rahmen und angedockte Zeichnungsköpfe der aktuellen Seite.
- **Seite duplizieren** legt eine Kopie der aktuellen Seite mit allen Shapes an.
- **Seite löschen** entfernt die Seite mit allem, was darauf liegt, nach einer Rückfrage. Rückgängig holt sie zurück.

### Seiten in andere Zeichnungen verschieben oder kopieren

**Einfügen › Seiten › Verschieben/Kopieren nach…** bringt die ausgewählten Seiten in eine andere Zeichnung:

- **Fenster:** eine Zeichnung, die in einem anderen ShapePilot-Fenster offen ist,
- **Datei:** eine Zeichnungsdatei auf der Festplatte,
- **Neue Zeichnung**.

Dazu wählst du, wo die Seiten eingefügt werden – **am Ende**, **vor Seite** oder **nach Seite** – und ob eine **Kopie** entstehen soll. Ohne diesen Haken werden die Seiten verschoben: Sie verschwinden hier, sobald das Ziel sie aufgenommen hat; Rückgängig holt sie zurück.

Was die Seiten brauchen, geht mit: verwendete Formatvorlagen, Master, das Hintergrundblatt (als Kopie) und die Ansichten, auf die Ansichtsfenster verweisen. Gibt es im Ziel schon gleichnamige Seiten, Vorlagen oder Shapes, bekommen die neuen einen freien Namen.

## Seite einrichten

**Format › Seite einrichten** stellt die aktuelle Seite ein:

- **Format:** A0 bis A5, Letter, Legal oder ein freies Format in Millimetern.
- **Ausrichtung:** Hoch- oder Querformat.
- **Maßstab:** das Verhältnis Seite : Wirklichkeit, etwa 1 : 100 für einen Gebäudeplan. Lineale, Raster, Koordinaten und Maße zeigen dann reale Maße, während die Seite in ihrem Papierformat bleibt.
- **Einheiten:** Millimeter, Zentimeter, Meter oder Zoll für Lineale und Eingaben.

**Datei › Seite einrichten…** öffnet dieselben Einstellungen ausführlich, zusammen mit Raster, Linealen, Führungs- und Konstruktionslinien, Linienführung der Verbinder, Zeichnungsschutz und Zeichnungssprache (Reiter **Zeichnung** der Einstellungen). **Als Vorgabe speichern** macht diese Einstellungen zur Vorgabe für jede neue Zeichnung, **Vorgabe laden** holt die Vorgabe in die aktuelle Zeichnung.

### Seite drehen

**Format › Seite einrichten › Seite links drehen** bzw. **Seite rechts drehen** dreht die Seite samt Inhalt um 90°: Hoch- und Querformat tauschen, alle Shapes drehen mit, Führungs- und Konstruktionslinien ebenso. Im Fenster wählst du, ob Texte **mitgedreht** werden oder **waagerecht bleiben**. Rahmen und Schriftfeld drehen nicht mit, sondern passen sich der neuen Ausrichtung an. Ein Hintergrundblatt, das auch andere Seiten benutzen, dreht nicht mit.

> **Tipp:** Willst du eine Seite nur bequemer lesen, ohne sie zu verändern, drehe stattdessen die Ansicht (Kapitel 2).

## Hintergründe

Hinter eine Seite lässt sich etwas legen, das nicht zu den Shapes gehört und sich nicht versehentlich verschieben lässt: ein Bild, eine Seite aus einer PDF-Datei oder ein Hintergrundblatt. Der Knopf **Format › Hintergrund und Rahmen › Hintergrund** bietet die drei Arten zur Wahl.

### Bild oder PDF als Hintergrund

Ein Bild (etwa ein eingescannter Grundriss) oder eine PDF-Seite (eingelesen mit 300 dpi) liegt nur hinter dieser einen Seite. Bei einer PDF-Datei mit mehreren Seiten fragt ShapePilot, welche Seite gemeint ist.

**Hintergrund bearbeiten…** stellt ein:

- Lage, **Breite**, **Höhe** und **Maßstab**, mit **Seitenverhältnis sperren**, **Originalgröße** und **Einpassen**,
- **90° drehen**,
- **Deckkraft**, damit die Zeichnung darüber gut lesbar bleibt,
- **Drucken und im PDF** – ohne diesen Haken ist der Hintergrund nur eine Zeichenhilfe am Bildschirm.

**Hintergrund ausrichten** verschiebt den Hintergrund mit der Maus und skaliert ihn an den Ecken (mit [Umschalt] frei verzerrt); [Esc] beendet das Ausrichten.

### So geht's: einen Plan maßstäblich hinterlegen

1. Lege den gescannten Plan als Bild-Hintergrund an.
2. Wähle in **Hintergrund bearbeiten…** den Knopf **Maßstab über zwei Punkte**.
3. Klicke zwei Punkte im Plan an, deren echten Abstand du kennst, etwa die Enden einer bemaßten Wand.
4. Gib den **Echten Abstand** ein und klicke **Anwenden**.

Der Hintergrund wird so skaliert, dass der Abstand im Maßstab der Seite stimmt. Jetzt kannst du direkt auf dem Plan maßstäblich zeichnen.

### Hintergrundblätter

Ein Hintergrundblatt ist eine Seite, deren Inhalt hinter anderen Seiten erscheint – ideal für alles, was auf vielen Seiten gleich ist, etwa ein Firmenlogo, ein Raster aus Feldern oder ein gemeinsamer Grundriss.

1. Lege eine neue Seite an und zeichne den gemeinsamen Inhalt darauf.
2. Wähle im Kontextmenü ihres Reiters **Als Hintergrundblatt**. Der Reiter wird anders dargestellt.
3. Wähle auf jeder Seite, die das Blatt nutzen soll, **Hintergrund › Hintergrundblatt** und das Blatt.

Ein Hintergrundblatt wird nicht als eigene Seite gedruckt, sondern nur hinter den Seiten, die es benutzen. Seine Shapes lassen sich auf diesen Seiten nicht anklicken. Ändern sie sich auf dem Hintergrundblatt, ändern sie sich auf allen Seiten. **Wieder als Seite** macht ein Hintergrundblatt zur gewöhnlichen Seite.

Ein Hintergrundblatt hat selbst keinen Hintergrund, und mindestens eine Seite der Zeichnung muss eine gewöhnliche Seite bleiben.

> **Für Visio-Umsteiger:** Hintergrundblätter entsprechen den Hintergrundseiten in Visio. Bild- und PDF-Hintergründe gibt es in Visio so nicht.

## Ansichten und Ansichtsfenster

Eine **Ansicht** ist ein benannter Ausschnitt einer Seite: die ganze Seite oder ein Bereich, den du aufziehst. Ein **Ansichtsfenster** zeigt eine Ansicht auf einem anderen Blatt – live, am Bildschirm, im Druck und im PDF. So entstehen Übersichtsblätter mit Ausschnitten aus Detailplänen oder Detailblätter mit vergrößerten Ausschnitten einer Gesamtansicht, die sich beim Ändern der Quelle von selbst aktualisieren.

### So geht's: einen Ausschnitt auf ein anderes Blatt bringen

1. Wechsle zur Quellseite und öffne **Ansicht › Zoom › Ansichten…**.
2. Wähle **Bereich aufziehen** und ziehe auf der Seite ein Rechteck um den gewünschten Ausschnitt. Die Ansicht erscheint in der Liste; ein Doppelklick auf ihren Namen benennt sie um.
3. Wechsle zur Zielseite, markiere die Ansicht in der Liste und klicke **Einfügen**. Das Ansichtsfenster erscheint auf der Seite.
4. Verschiebe und vergrößere das Ansichtsfenster wie ein Shape.

**Ganze Seite** legt statt eines Bereichs die ganze aktive Seite als Ansicht an; sie folgt der Seite, wenn sich deren Format ändert.

### Ansichtsfenster einstellen

In **Objekteigenschaften › Ansichtsfenster** stellst du ein:

- **Ansicht:** welche Ansicht das Fenster zeigt,
- **Größe:** **Passt sich an** (der Ausschnitt füllt das Fenster) oder **Fester Maßstab**, etwa 2 : 1 für eine vergrößerte Detailansicht,
- **Rahmen und Kopf der Quelle zeigen**.

Ein Doppelklick auf ein Ansichtsfenster springt zur Quellseite. **Zur Quelle** im Fenster Ansichten tut dasselbe.

Ein Ansichtsfenster kann nicht auf seiner eigenen Quellseite stehen und keine Schleife bilden (Blatt A zeigt Blatt B, das Blatt A zeigt). Wird eine Ansicht gelöscht, die noch gezeigt wird, warnt ShapePilot und nennt die betroffenen Blätter; die Fenster zeigen danach „Ansicht fehlt“.
