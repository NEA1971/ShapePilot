# Format, Formatvorlagen und Ebenen

## Das Format-Fenster

Das Format-Fenster (**Ansicht › Fenster › Format**) bündelt alles, was das Aussehen der markierten Shapes bestimmt. Es hat diese Abschnitte, die sich einzeln auf- und zuklappen lassen:

- **Formatvorlage** – welche Vorlage für Linie, Füllung und Text gilt,
- **Textblock** – Lage, Größe und Winkel des Textblocks (Kapitel 7),
- **Text** – Schrift, Größe, Schnitt, Ausrichtung, Innenabstand, Hintergrund (Kapitel 7),
- **Füllung**,
- **Linie**,
- **Schatten**.

Die Befehle **Format › Shape-Format › Text…**, **Linie…**, **Füllbereich…** und **Schatten…** öffnen das Format-Fenster beim jeweiligen Abschnitt. Sind mehrere Shapes mit unterschiedlichen Werten markiert, weist das Fenster darauf hin; eine Änderung gilt dann für alle.

### Füllung

- **Farbe** und **Transparenz**. Hat das Shape ein Muster, heißt die Farbe **Hintergrund**: Sie erscheint zwischen den Linien; „Keine“ lässt durchsehen, was darunter liegt.
- **Muster:** Schraffuren, Gitter und Punkte sowie technische Schraffuren (siehe unten).
- **Farbverlauf:** Kein, Linear, Kreisförmig oder Rechteckig, mit **Farbe 2**. Lineare Verläufe haben eine **Richtung** (von links nach rechts, von oben nach unten, diagonal …), kreisförmige und rechteckige einen **Ausgang** (Mitte oder eine Ecke). **Mischung** verschiebt die Stelle, an der beide Farben halb und halb gemischt sind.

Verläufe mit mehr als zwei Farbstufen aus Visio-Zeichnungen bleiben erhalten; das Fenster zeigt dann die Zahl der Stufen.

### So geht's: Eine Fläche schraffieren

1. Markiere ein oder mehrere Shapes und klappe im Format-Fenster **Füllung** auf.
2. Wähle bei **Muster** eines aus der Liste. Oben stehen die Schraffuren und Punkte, wie Visio sie kennt, darunter technische Schraffuren: Stahl, Leichtmetall, Mauerwerk, Ziegelverband, Beton, Stahlbeton, Erdreich, Sand, Kies, Dämmung weich und hart, Holz, Glas, Rasen und Wasser.
3. Stelle bei Bedarf **Musterfarbe**, **Hintergrund**, **Abstand** und **Winkel** ein.

Der **Abstand** gilt auf dem Papier: Machst du das Shape größer, kommen Linien dazu, das Muster wird nicht gestreckt. Mit dem Shape dreht sich auch das Muster; der **Winkel** dreht es zusätzlich, gegen den Uhrzeigersinn. Muster und Farbverlauf schließen sich aus: Wählst du das eine, entfällt das andere. **Kein** nimmt das Muster wieder weg.

Weit herausgezoomt, wenn die Linien auf dem Bildschirm ineinanderlaufen würden, zeigt ShapePilot die Fläche als hellen Ton in der Musterfarbe. Im PDF und im Druck stehen immer die einzelnen Linien.

> **Technische Schraffuren** sind den üblichen Darstellungen nachempfunden. Verlangt ein Auftraggeber die Schraffuren einer bestimmten Norm, vergleiche sie vorher mit dieser.

### Linie

- **Farbe**, **Breite** und **Transparenz**.
- **Linienart:** durchgezogen, gestrichelt kurz, gestrichelt, gestrichelt lang, punktiert eng und weit, Strich-Punkt, Strich-Punkt-Punkt, Strich-Strich-Punkt und Lang-Kurz (Mittellinie).
- **Strichlänge:** Länge von Strichen und Lücken in Prozent. Bei 100 % wachsen sie mit der Linienstärke; kleinere Werte machen breite gestrichelte Linien feiner.
- **Linienende:** rund, flach oder eckig.
- **Anfang** und **Ende:** ohne, Pfeil offen, Pfeil gefüllt, Punkt oder Querstrich, jeweils klein, mittel oder groß.

### Schatten

**Schatten zeigen** schaltet den Schatten ein; dazu kommen Farbe, **Versatz X** und **Versatz Y** sowie die Transparenz.

### Ecken

**Format › Shape-Format › Ecken…** öffnet im Format-Fenster die Zeile **Ecken**. Links wählst du die Art, rechts daneben die Größe in mm:

- **Rund** – die Größe ist der Radius.
- **Fase** – die Ecke wird gerade abgeschnitten; die Größe ist die Länge, die an beiden Seiten der Ecke wegfällt. An einem rechten Winkel ergibt das 45°.

Bei 0 mm bleiben die Ecken spitz. Die Angabe gilt für alle Ecken von Rechtecken, Linienzügen und Vielecken; an kurzen Seiten wird sie kleiner, höchstens bis zur halben Seite. Einzelne Ecken bearbeitest du mit **Abrunden** und **Fasen** unter **Shape › Operationen**.

### Farben wählen

Alle Farbknöpfe öffnen dieselbe Farbauswahl: eine Palette, die **Zuletzt benutzt**en Farben, **Keine** für transparent, **Benutzerdefiniert …** mit einem Farbfeld und der Eingabe als Hex-Wert (etwa #1F4E8C) sowie die **Pipette**, mit der du eine Farbe von einem anderen Shape abnimmst.

### Standard für neue Objekte

Hast du ein Shape so formatiert, wie neue Shapes aussehen sollen, wählst du im Format-Fenster **Als Standard für neue Objekte**. Neue Objekte bekommen dann dieses Format. Ist ein Verbinder markiert, wird das Format zum Standard für neue Verbinder.

## Formatvorlagen

Eine Formatvorlage ist ein benanntes Format, das viele Shapes teilen. Ändert sich die Vorlage, ändern sich alle Shapes, die sie benutzen. So lassen sich etwa alle „Kabel 230 V“ mit einem Handgriff von Rot auf Orange umstellen.

ShapePilot unterscheidet wie Visio drei Teile:

- **Linienvorlage** – Farbe, Breite, Art und Enden der Linie,
- **Füllvorlage** – Füllung und Schatten,
- **Textvorlage** – Schrift und Absatz.

Eine Vorlage kann einen, zwei oder alle drei Teile festlegen.

### So geht's: eine Formatvorlage anlegen

1. Formatiere ein Shape so, wie die Vorlage aussehen soll, und markiere es.
2. Wähle **Format › Formatvorlagen › Formatvorlagen definieren…** und **Neu**.
3. Gib einen **Namen** ein, etwa „Kabel 230 V“.
4. Wähle unter **Basierend auf** bei Bedarf eine andere Vorlage, von der die neue alles erbt, was sie nicht selbst festlegt.
5. Kreuze unter **Legt fest** an, welche Teile die Vorlage bestimmt (Linie, Füllung, Text).
6. Klicke **Vom markierten Shape übernehmen**. Linie, Füllung und Text des Shapes gehen in die Vorlage.
7. Schließe das Fenster.

### Vorlagen zuweisen

Markiere die Shapes und wähle unter **Format › Formatvorlagen** die **Linienvorlage**, **Füllvorlage** und **Textvorlage** – oder mit **Formatvorlagen** eine Vorlage für alle drei Teile auf einmal. Dasselbe geht im Format-Fenster unter **Formatvorlage**.

Mit **Eigene Formatierung der Shapes beibehalten** behalten die Shapes, was du an ihnen von Hand geändert hast. Ohne diesen Haken setzt die Vorlage alle ihre Teile durch.

> **Für Visio-Umsteiger:** Linien-, Füll- und Textvorlagen arbeiten wie die Formatvorlagen in Visio (Registerkarte **Entwicklertools**); „Basierend auf“ entspricht der Vererbung dort. Formatvorlagen werden mit Visio-Zeichnungen ausgetauscht.

## Ebenen

Ebenen sind Kategorien für Shapes, etwa „Elektro“, „Netzwerk“ und „Beschriftung“. Mit ihnen blendest du Teile einer Zeichnung aus, sperrst sie gegen Änderungen, druckst sie nicht oder hebst sie farbig hervor. Jede Seite hat ihre eigenen Ebenen. Ein Shape kann auf keiner, einer oder mehreren Ebenen liegen.

### Das Fenster Ebenen

**Ansicht › Fenster › Ebenen** oder **Shape › Ebenen › Ebenen…** zeigt die Ebenen der Seite als Tabelle:

| Spalte | Bedeutung |
|---|---|
| Name | Doppelklick zum Umbenennen |
| # | Anzahl der Shapes auf der Ebene |
| Sichtbar | ausgeblendete Ebenen erscheinen weder am Bildschirm noch im Druck |
| Drucken | Ebenen ohne diesen Haken sind sichtbar, werden aber nicht gedruckt |
| Aktiv | neue Shapes kommen auf die aktive Ebene |
| Sperren | Shapes gesperrter Ebenen lassen sich nicht auswählen oder ändern |
| Fangen | andere Shapes fangen an Shapes dieser Ebene |
| Kleben | Verbinder kleben an Shapes dieser Ebene |
| Farbe | zeigt alle Shapes der Ebene in einer Farbe; der Prozentwert ist die Transparenz der Füllung |

**Neue Ebene** legt eine Ebene an, **Ebene löschen** entfernt sie – die Shapes bleiben dabei erhalten.

Ein Shape auf mehreren Ebenen ist sichtbar, solange eine seiner Ebenen sichtbar ist.

### Shapes Ebenen zuweisen

Markiere die Shapes und wähle **Shape › Ebenen › Ebene zuweisen…**. Im Fenster kreuzt du die Ebenen an, auf denen die Shapes liegen sollen. Dieselbe Auswahl steht in **Objekteigenschaften › Ebenen**.

> **Tipp:** Lege vor dem Zeichnen eine Ebene „Beschriftung“ an und mache sie aktiv, bevor du Texte setzt. Später blendest du alle Beschriftungen mit einem Klick aus, etwa für eine Übersicht ohne Text.

## Zeichnungsschutz

Unter **Datei › Einstellungen… › Zeichnung › Zeichnungsschutz** (auch über **Seite einrichten…**) schützt **Formatvorlagen und Ebenen schützen** die ganze Zeichnung: Vorlagen und Ebenen lassen sich dann nicht ändern, bis der Schutz wieder aufgehoben wird. Das ist nützlich für Vorlagen, die viele Leute benutzen. Der Schutz einzelner Shapes in **Objekteigenschaften › Schutz** gilt unabhängig davon immer.

Ist unter **Datei › Schützen…** ein **Kennwort zum Schützen** gesetzt, braucht das Abschalten des Zeichnungsschutzes dieses Kennwort (Kapitel 18).

## Shapes schützen

**Objekteigenschaften › Schutz** schützt einzelne Eigenschaften der markierten Shapes: **Breite**, **Höhe**, **Seitenverhältnis**, **X-Position**, **Y-Position**, **Drehung**, **Anfangspunkt**, **Endpunkt**, **Text**, **Format**, **Löschen** und **Auswahl**. Geschützte Eigenschaften lassen sich nicht ändern; ein Versuch wird zurückgenommen und in der Statuszeile gemeldet.

Ist **Auswahl** geschützt, lässt sich das Shape nicht mehr anklicken. Um den Schutz wieder aufzuheben, öffnest du die **Objekteigenschaften**, ohne etwas zu markieren, und klickst auf **Ihren Schutz ändern…**. Das Fenster gilt dann für alle so geschützten Shapes der Seite. Ein Rechtsklick auf ein einzelnes geschütztes Shape geht auch.

Mit einem Kennwort zum Schützen fragt ShapePilot vor dem Übernehmen geänderter Schutzeinstellungen nach dem Kennwort.
