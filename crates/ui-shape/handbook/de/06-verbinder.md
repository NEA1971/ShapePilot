# Verbinder

Verbinder sind Linien, deren Enden an Shapes kleben. Verschiebst du ein verbundenes Shape, folgt der Verbinder und sucht sich einen neuen Weg. Damit bleiben Schemata, Netzpläne und Flussdiagramme beim Umbauen ordentlich.

## Verbinder zeichnen

### So geht's: zwei Shapes verbinden

1. Wähle **Start › Werkzeuge › Verbinder** ([Strg]+[3]).
2. Fahre über das erste Shape. Seine Verbindungspunkte werden sichtbar.
3. Ziehe von einem Verbindungspunkt zum zweiten Shape. Wird das Ende grün, klebt es.
4. Lass los. Der Verbinder ist fertig; das Werkzeug bleibt aktiv für den nächsten. [Esc] beendet es.

Es gibt drei Arten zu kleben:

- **An einem Verbindungspunkt:** Das Ende sitzt fest auf diesem Punkt.
- **Am ganzen Shape:** Lässt du das Ende irgendwo auf dem Shape statt auf einem Punkt los, klebt es am Shape als Ganzes. Der Verbinder wählt dann bei jeder Verschiebung selbst die günstigste Seite.
- **An einer Stelle des Umrisses:** Mit **Kleben an Shape-Geometrie**, **Shape-Griffe** oder **Eckpunkte** (**Datei › Einstellungen… › Zeichnen › Fangen**, nach der Installation aus) klebt das Ende genau dort, wo du es an einer Kante, einem Griff oder einer Ecke loslässt. Es geht beim Verschieben, Drehen, Spiegeln und bei Größenänderung mit. Liegt ein Verbindungspunkt in Reichweite, geht er vor.

### Shapes verbinden auf einmal

**Shape › Verbinden › Shapes verbinden** verbindet die markierten Shapes in der Reihenfolge, in der du sie markiert hast: das erste mit dem zweiten, das zweite mit dem dritten und so weiter. Praktisch für Ketten und Abläufe.

> **Für Visio-Umsteiger:** Das entspricht „Shapes verbinden“ in Visio. Den Verbinder ziehst du wie in Visio mit dem Verbinder-Werkzeug; ein „Dynamischer Verbinder“ ist in ShapePilot jeder Verbinder, der am ganzen Shape klebt.

## Linienführung

Wie ein Verbinder verläuft, stellst du in **Objekteigenschaften › Verbinder** ein:

- **Rechtwinklig** (Standard): nur waagerechte und senkrechte Stücke.
- **Gerade:** eine direkte Linie vom Anfang zum Ende.
- **Bogen:** eine geschwungene Kurve.

Rechtwinklige Verbinder führt ShapePilot auf Wunsch um andere Shapes herum. Das gilt für alle Verbinder, deren Weg nicht von Hand geändert wurde; Linien, Verbinder, Bilder und reine Texte werden dabei nicht umfahren.

### Den Weg von Hand ändern

Ein markierter Verbinder zeigt Griffe:

- an den **Enden** zum Umkleben an ein anderes Shape oder einen anderen Punkt,
- in der **Mitte** zum Verschieben des Mittelstücks bzw. zum Biegen eines Bogens,
- an den **Ecken und Stücken** rechtwinkliger Verbinder zum Verschieben einzelner Abschnitte.

**Verbinder neu führen** vergisst alle Änderungen von Hand und lässt ShapePilot den Weg wieder selbst bestimmen, auch um Shapes herum.

## Kreuzungen

Wo sich Verbinder kreuzen, kann einer über den anderen springen – mit einem kleinen **Bogen** oder **unterbrochen**. Die Grundeinstellung gilt für die ganze Seite und steht unter **Datei › Einstellungen… › Zeichnung › Linienführung und Kreuzungen**:

- **Rechtwinklige Verbinder um Shapes führen** und **Abstand zu Shapes**,
- **Kreuzungen:** keine, Bogen oder unterbrochen,
- **Es springen:** die waagerechten oder die senkrechten Linien; schräge zählen nach ihrer überwiegenden Richtung,
- **Größe** der Sprünge.

Für einen einzelnen Verbinder lassen sich **Um Shapes führen** und **Sprünge an Kreuzungen** in seinen Objekteigenschaften abweichend einstellen: **wie Seite**, **immer** oder **nie**. Verbinder springen über andere Verbinder und über einfache Linien.

## Sprungverbinder

In großen Plänen kreuzen lange Verbinder die halbe Seite. Ein **Sprungverbinder** verbindet wie ein normaler Verbinder, zeichnet aber nur ein kurzes Stück an jedem Ende – jedes mit eigenem Linienende und eigenem Text am äußeren Ende, etwa einem Verweis auf das Ziel.

- **Start › Werkzeuge › Sprungverbinder** zeichnet einen neuen Sprungverbinder.
- In **Objekteigenschaften › Sprungverbinder** wird ein vorhandener Verbinder mit **Als Sprungverbinder** zum Sprungverbinder und mit **Als normaler Verbinder** zurück.
- Für das **Stück am Anfang** und das **Stück am Ende** stellst du Länge, Linienende am Shape, Linienende außen und den Text ein.

Die Verbindung bleibt dabei erhalten: Verschiebst du ein Shape, folgen die Stücke.

## Anschlüsse am Netzwerkbalken

Am Netzwerkbalken (Rohr) braucht ein Verbinder keinen Verbindungspunkt: Sein Ende gleitet am Balken entlang und steht immer senkrecht unter oder über dem anderen Ende. Wie du Linien aus dem Balken ziehst, steht in Kapitel 4 unter „Gelbe Griffe“.

## Verbindungspunkte

Verbindungspunkte sind die Stellen eines Shapes, an denen Verbinder bevorzugt kleben. Die meisten Master haben sie schon; **Ansicht › Anzeigen › Verbindungspunkte** blendet sie ein.

Mit dem Werkzeug **Verbindungspunkt** ([Strg]+[Umschalt]+[1]) bearbeitest du sie: Ein Klick wählt ein Shape, ein weiterer Klick darauf setzt einen neuen Punkt, Ziehen verschiebt einen Punkt, [Entf] löscht den markierten. [Esc] beendet das Werkzeug.

In **Objekteigenschaften › Verbindungspunkte** stehen alle Punkte mit ihrer Lage ab der linken unteren Ecke des Shapes. Dort fügst du Punkte hinzu, löschst sie oder stellst mit **Standard** die Punkte der Form wieder her. Die Punkte wandern bei Größenänderungen anteilig mit. Bei Gruppen lassen sich auch die Punkte der Mitglieder zeigen.

## Format von Verbindern

Verbinder formatierst du wie Linien (Kapitel 8): Farbe, Breite, Linienart und vor allem die **Linienenden** – ohne, Pfeil offen, Pfeil gefüllt, Punkt oder Querstrich, jeweils klein, mittel oder groß. Hast du einen Verbinder so eingerichtet, wie neue aussehen sollen, wählst du im Format-Fenster **Als Standard für neue Objekte**; ShapePilot übernimmt das Format dann für alle neuen Verbinder.

Verbinder können Text tragen wie jedes Shape: Doppelklick auf den Verbinder und tippen. Der Text wandert mit, wenn sich der Verbinder bewegt.
