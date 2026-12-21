# Text und Felder

## Text eingeben

Jedes Shape kann Text tragen, auch Linien und Verbinder.

- **Doppelklick** auf ein Shape oder **[F2]** öffnet seinen Text zum Bearbeiten.
- **[Esc]** oder ein Klick daneben beendet die Eingabe; der Text bleibt.
- Das Werkzeug **Text** ([Strg]+[2]) setzt ein reines Textfeld, per Klick oder durch Aufziehen eines Rechtecks in der gewünschten Größe. **Einfügen › Text › Textfeld** tut dasselbe.

Beim Bearbeiten funktionieren die üblichen Tasten: [Pfeiltasten], [Pos1]/[Ende], [Umschalt] zum Markieren, [Strg]+[C]/[X]/[V] für die Zwischenablage, [Enter] für einen neuen Absatz.

## Text formatieren

Die Knöpfe unter **Start › Schriftart** und **Start › Absatz** wirken auf den markierten Text, wenn du gerade einen Text bearbeitest, und sonst auf den ganzen Text der markierten Shapes.

### Schrift

- **Schriftart** und **Schriftgrad**; **Standard** ist die mitgelieferte Schrift von ShapePilot, daneben stehen alle Schriften des Rechners zur Wahl.
- **Schrift vergrößern** ([Strg]+[Umschalt]+[.]) und **Schrift verkleinern** ([Strg]+[Umschalt]+[,]) in Stufen.
- **Fett** ([Strg]+[Umschalt]+[B]), **Kursiv** ([Strg]+[Umschalt]+[I]), **Unterstrichen** ([Strg]+[Umschalt]+[U]), im Format-Fenster auch **Durchgestrichen**.
- **Hochgestellt** und **Tiefgestellt**, etwa für m² oder H₂O.
- **Schriftfarbe**.
- **Zeichenabstand** im Format-Fenster: zusätzlicher Abstand zwischen den Zeichen in Prozent der Schriftgröße; negative Werte rücken enger.

> **Für Visio-Umsteiger:** In Visio sind Fett, Kursiv und Unterstrichen [Strg]+[B], [Strg]+[I] und [Strg]+[U]. In ShapePilot kommt [Umschalt] dazu, weil [Strg]+[U] eine Gruppierung aufhebt. Du kannst die Tasten unter **Extras › Einstellungen… › Tastenkombinationen** umbelegen.

### Absatz

- **Linksbündig**, **Zentriert**, **Rechtsbündig**: waagerechte Ausrichtung.
- **Oben**, **Mitte**, **Unten**: senkrechte Lage im Textblock.
- **Aufzählungszeichen** vor den markierten Absätzen.
- **Umbrechen**: bricht den Text an der Breite des Textblocks um oder hält ihn in einer Zeile.

Im Format-Fenster unter **Text** stehen außerdem der **Innenabstand** zwischen Textblock und Text und ein **Hintergrund** hinter dem Text, damit eine Beschriftung über einer Linie lesbar bleibt.

## Der Textblock

Der Text eines Shapes steht in seinem **Textblock**. Anfangs ist das die ganze Fläche des Shapes; du kannst ihn aber verschieben, verkleinern und drehen, etwa um eine Beschriftung neben ein Symbol zu setzen.

- Das Werkzeug **Textblock** ([Strg]+[Umschalt]+[4]): Ein Klick wählt ein Shape, ein grüner Rahmen zeigt den Textblock. Ziehen verschiebt ihn, die Griffe ändern die Größe, der runde Griff dreht ihn (mit [Umschalt] in Schritten). Ein Doppelklick bearbeitet den Text, [Esc] beendet das Werkzeug.
- Genau geht es im Format-Fenster unter **Textblock**: Mitte, Breite, Höhe und Winkel. Die Mitte zählt ab der linken unteren Ecke des Shapes; ändert sich die Größe des Shapes, wandert der Block anteilig mit.
- **Fixiert:** Der Textblock behält seinen Winkel zur x-Achse, wenn das Shape gedreht wird – die Schrift bleibt also waagerecht lesbar.
- **Standard** setzt den Textblock wieder auf die ganze Form zurück.

## Text entlang der Form

**Start › Absatz › Text entlang der Form…** lässt den Text am Umriss des Shapes entlanglaufen: an einer Linie, einem Bogen, einem Kreis oder einem Rechteck.

- **Seite:** oberhalb bzw. außen oder unterhalb bzw. innen.
- **Lage:** Anfang, Mitte, Ende oder **Ganze Länge** – dann verteilen sich die Zeichen über den ganzen Umriss.
- **Abstand** zum Umriss.

Bei Kreisen und Rechtecken beginnt der Text oben und läuft im Uhrzeigersinn.

## Felder

Ein Feld ist ein Platzhalter im Text, der seinen Wert selbst einsetzt und aktuell hält: die Seitennummer, das Datum, den Titel der Zeichnung oder einen Wert aus den Shape-Daten.

### So geht's: ein Feld einfügen

1. Öffne den Text eines Shapes und setze den Cursor an die Stelle, an der das Feld stehen soll.
2. Wähle **Einfügen › Text › Feld…**.
3. Wähle links die **Kategorie** und rechts das **Feld**. Unten siehst du das **Ergebnis**.
4. Wähle bei Bedarf ein **Format**, etwa für ein Datum oder eine Zahl mit zwei Nachkommastellen.
5. Bestätige mit **OK**.

Die Kategorien:

| Kategorie | Felder |
|---|---|
| Shape | Name, ID, Master, Art, Breite, Höhe, Winkel, Ebenen, Daten 1–3 und alle Shape-Daten-Felder |
| Seite | Seitenname, Seitennummer, Seitenanzahl, Blatt (Nummer/Anzahl), Maßstab, Blattformat |
| Zeichnungseigenschaften | Titel, Untertitel, Zeichnungsnummer, Projekt, Autor und alle weiteren Eigenschaften aus **Datei › Eigenschaften…**, Revisionsliste, Dateiname, Text je Zeichnungssprache |
| System | Datum und Uhrzeit |
| Zählen und Summen | Anzahl der Kopien eines Masters, Summen von Datenfeldern, Anzahl mit Bedingung – als Beispiele zum Anpassen |
| Benutzerdefinierte Formel | eine freie Formel; Beispiele zum Anklicken und Anpassen |

Ein Feld verhält sich im Text wie ein einziges Zeichen: Es lässt sich als Ganzes markieren, löschen und formatieren. Wie Formeln aufgebaut sind, erklärt Kapitel 11; neben dem Formelfeld öffnet **fx** die Formelreferenz.

> **Tipp:** Ein Feld mit COUNT("Videokamera") zeigt, wie viele Kameras in der Zeichnung stehen, und zählt beim Hinzufügen oder Löschen selbst weiter. So entsteht eine Legende, die immer stimmt.

## Hyperlinks

**Einfügen › Verknüpfungen › Hyperlink…** ([Strg]+[K]) verknüpft ein Shape oder markierte Wörter mit einer Webseite, einer Datei oder einer anderen Seite der Zeichnung.

- **Anzeigetext:** der Name des Links, wie er im Kontextmenü erscheint.
- **Adresse:** eine Webadresse oder über **Datei…** ein Dokument; oder unter **Seite** eine Seite der Zeichnung.
- Bearbeitest du gerade einen Text und hast Wörter markiert, werden nur diese Wörter zum Link (blau unterstrichen).
- Ein Shape kann mehrere Hyperlinks haben (**Weiteren Hyperlink hinzufügen**).

[Strg]+Klick auf das Shape öffnet den ersten Link, das Kontextmenü zeigt alle. Die Links eines Shapes stehen auch in **Objekteigenschaften › Hyperlinks**.

## Doppelklick

Was ein Doppelklick auf ein Shape bewirkt, legt **Objekteigenschaften › Doppelklick** fest: **Nichts tun**, **Text bearbeiten** (Standard), **Gruppe öffnen**, **Hyperlink folgen**, **Format-Fenster öffnen** oder **Zu Seite gehen** mit der Zielseite. So entstehen etwa Übersichtsblätter, auf denen ein Doppelklick auf ein Gebäude zu dessen Detailplan springt.

## Suchen und Ersetzen

**Start › Bearbeiten › Suchen…** ([Strg]+[F]) sucht Text in den Shapes, auf der **Aktuellen Seite** oder auf **Allen Seiten**, auf Wunsch mit **Groß-/Kleinschreibung** und **Nur ganzes Wort**. **Weitersuchen** springt zum nächsten Treffer und markiert das Shape.

**Ersetzen…** ([Strg]+[Alt]+[F]) ersetzt den gefundenen Text – einzeln oder mit **Alle ersetzen**, auf der Seite, auf allen Seiten oder in der **Auswahl**. Suchen und Ersetzen erfassen auch die Eigenschaften der Zeichnung (Zeichnungskopf); Treffer dort werden mit dem Namen des Felds gemeldet.

## Text schützen

Soll ein Text nicht versehentlich geändert werden, schaltest du in **Objekteigenschaften › Schutz** den Schutz für **Text** ein. Ein Doppelklick öffnet den Text dann nicht mehr; die Statuszeile meldet den Schutz.
