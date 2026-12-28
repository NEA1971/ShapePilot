# Einstellungen und Tastenkombinationen

**Datei › Einstellungen…** öffnet die Einstellungen. Links stehen die Reiter und ihre Abschnitte, rechts die Einstellungen; ein Klick auf einen Abschnitt springt dorthin. **OK** übernimmt und schließt, **Übernehmen** übernimmt ohne zu schließen, **Abbrechen** verwirft.

Die Einstellungen gelten für ShapePilot als Ganzes und bleiben über Neustarts erhalten – mit Ausnahme des Reiters **Zeichnung**, der zur offenen Zeichnung gehört.

## Allgemein

- **Oberfläche:** Sprache der Oberfläche (Deutsch oder Englisch) und die Darstellung der Befehle – Ribbon klassisch, Ribbon vereinfacht oder klassisches Menü.
- **Maus und Werkzeuge:** **Zeichenwerkzeug nach dem Zeichnen aktiv lassen (wie CAD)** und das Verhalten des **Mausrads** – wie CAD (Rad zoomt) oder wie Visio (Rad blättert, [Strg]+Rad zoomt).
- **Dateitypen:** ordnet .spdx, .sptx und .spss ShapePilot zu, sodass sie per Doppelklick öffnen, und nimmt die Zuordnung wieder heraus. Auf Wunsch erscheinen auch Visio-Dateien (.vsdx, .vssx) unter „Öffnen mit“. Hat das Windows-Setup die Dateitypen zugeordnet, nimmt die Deinstallation sie wieder heraus.
- **Updates:** **Nach Updates suchen** nie von selbst, einmal am Tag beim Start oder bei jedem Start, und was mit der alten AppImage-Datei nach einem Update geschieht. Gefragt wird nur GitHub nach der neuesten ShapePilot-Version; dabei werden keine Daten über dich oder deine Zeichnungen gesendet.
- **Name und Unterschrift:** **Mein Name** steht bei Versionen ohne Unterschrift in der Versionsliste und im Zeichnungskopf (Kapitel 17); leer gilt der Name aus dem Betriebssystem. Darunter zeigt ShapePilot den persönlichen Schlüssel; **Schlüssel verwalten…** legt ihn an, ändert sein Kennwort, exportiert und importiert ihn (Kapitel 18).

## Zeichnen

- **Drehen:** Winkelschritt beim Drehen mit gedrückter [Umschalt]-Taste (Vorgabe 15°); ohne [Umschalt] dreht es stufenlos.
- **Größe & Position:** **Linien über Anfangs- und Endpunkt** (X1/Y1/X2/Y2 statt Länge und Winkel) und worauf sich **Skalieren** bezieht – auf die jetzige Größe oder auf die Basisgröße beim Einfügen bzw. aus dem Master.
- **Fangen**, **Kleben** und **Erweiterungslinien:** die Einstellungen aus **Datei › Einstellungen… › Zeichnen › Fangen** (Kapitel 3), mit der **Fangstärke**. Auch sie gelten erst mit **OK** oder **Übernehmen**. Die Schalter in der Statusleiste wirken dagegen sofort.

## Zeichnung

Diese Einstellungen gehören zur offenen Zeichnung. **Als Vorgabe speichern** macht sie zur Vorgabe für neue Zeichnungen, **Vorgabe laden** holt die Vorgabe zurück.

- **Seite einrichten:** Papierformat, Ausrichtung, Zeichnungsmaßstab und Maßeinheit (Kapitel 9).
- **Raster**, **Lineale**, **Führungslinien**, **Konstruktionslinien:** Abstände, Darstellung, Farben, Nullpunkt; **Alle löschen** entfernt alle Führungslinien der Seite (Kapitel 3).
- **Linienführung und Kreuzungen:** wie Verbinder geführt werden und an Kreuzungen springen (Kapitel 6).
- **Zeichnungsschutz:** Formatvorlagen und Ebenen schützen (Kapitel 8); mit Kennwort zum Schützen braucht das Abschalten das Kennwort (Kapitel 18).
- **Zeichnungssprache und Datum:** Sprache und Datumsformat für neue Zeichnungen; für die offene Zeichnung unter **Datei › Eigenschaften…** (Kapitel 10).
- **Klassifizierung:** die Klassen, die in den Eigenschaften zur Wahl stehen, mit freier Anzahl, einem deutschen und einem englischen Text und freier Reihenfolge.

## Rechtschreibung

- **Prüfung:** die Prüfung während der Eingabe und die Wellenlinien an- oder abschalten, Wörter in Großbuchstaben und mit Ziffern auslassen, britisches oder amerikanisches Englisch.
- **LanguageTool:** Adresse, Benutzername und API-Schlüssel eines LanguageTool-Dienstes, **Verbindung testen**. Der Schlüssel wird verschlüsselt gespeichert. Ohne Adresse prüft das eingebaute Wörterbuch.
- **Eigene Wörter:** das eigene Wörterbuch und die Wörter der Zeichnung ansehen, ergänzen, löschen, exportieren und importieren. Diese Änderungen gelten sofort, auch bei **Abbrechen**.

Kapitel 7 beschreibt die Rechtschreibprüfung im Ganzen.

## Speichern und Ordner

- **Speichern:** **Sicherungskopie der vorherigen Fassung beim Speichern** – neben der Datei (Name.spdx.bak) oder im Programmordner – und **Automatisch sichern alle … Min.**
- **Ordner:** **Schablonenordner** und **Vorlagenordner**. Leer bedeutet Dokumente/ShapePilot/Schablonen bzw. Dokumente/ShapePilot/Vorlagen.

## Tastenkombinationen

Im Reiter **Tastenkombinationen** stehen alle Befehle, gruppiert nach Datei, Bearbeiten, Werkzeuge und Zeichnen, Shape und Format, Schrift und Absatz, Ansicht und Zeichenhilfen sowie Weitere. Das Suchfeld findet Befehle nach Namen; **nur belegte** zeigt nur Befehle mit einer Taste.

### So geht's: eine Taste belegen

1. Suche den Befehl und klicke in seine Tastenspalte.
2. Drücke die neue Tastenkombination. [Esc] bricht ab.
3. Gehört die Kombination schon einem anderen Befehl, sagt ShapePilot welchem; **Umbelegen** gibt sie dem neuen Befehl und nimmt sie dem alten.
4. **Tastenkombination entfernen** löscht die Taste eines Befehls, **Standard** stellt seine Standardtaste wieder her, **Alle auf Standard** alle.

Buchstaben und Ziffern brauchen [Strg] oder [Alt]. Fest und nicht umbelegbar sind [Esc], [Entf], [Enter], [Tab], die [Pfeiltasten] sowie [Strg]+[C], [Strg]+[X], [Strg]+[V] und [Strg]+[Umschalt]+[Z] (Wiederholen).

Die belegten Tasten erscheinen in den Menüs und in den Hinweisen der Knöpfe. Anhang C listet alle Standardtasten, Anhang D ist eine Kurzreferenzkarte zum Ausdrucken.

> **Für Visio-Umsteiger:** Viele Standardtasten sind wie in Visio: [Strg]+[1] bis [Strg]+[9] für die Werkzeuge, [Strg]+[G] zum Gruppieren, [Strg]+[R] und [Strg]+[L] zum Drehen, [Strg]+[H] und [Strg]+[J] zum Spiegeln, [Strg]+[Umschalt]+[F] für In den Vordergrund, [Strg]+[Umschalt]+[W] für Ganze Seite, [Strg]+[Bild auf] und [Strg]+[Bild ab] zum Blättern. Anders sind: Gruppierung aufheben [Strg]+[U] (Visio: [Strg]+[Umschalt]+[U]), In den Hintergrund [Strg]+[Umschalt]+[H] (Visio: [Strg]+[Umschalt]+[B]), Fett, Kursiv und Unterstrichen mit zusätzlichem [Umschalt] (Visio: [Strg]+[B], [Strg]+[I], [Strg]+[U]) sowie die Funktionstasten: In ShapePilot schalten [F3] und [F7] bis [F10] die Zeichenhilfen und [Umschalt]+[F7] öffnet die Rechtschreibung; in Visio startet [F7] die Rechtschreibung, [F3] öffnet das Fenster Shape formatieren und [F8] das Ausrichten.

### Weitere feste Tasten

| Taste | Wirkung |
|---|---|
| [Esc] | Werkzeug, Texteingabe, Gruppe oder Dialog beenden |
| [Entf] | markierte Shapes löschen (im Werkzeug Form bearbeiten: den roten Punkt) |
| [Pfeiltasten] | markierte Shapes um einen Rasterschritt verschieben |
| [Umschalt]+[Pfeiltasten] | um ein Zehntel Rasterschritt verschieben |
| [Enter] | Polylinie, Zuschnitt oder Eingabe abschließen |
| [Rücktaste] | beim Zeichnen einer Polylinie den letzten Punkt zurücknehmen |
| [Strg]+[Umschalt]+[Z] | Wiederholen (zusätzlich zu [Strg]+[Y]) |
| [Strg]+Klick | ersten Hyperlink eines Shapes öffnen; weitere Shapes in die Auswahl nehmen |
| [Umschalt] beim Zeichnen | Quadrat, Kreis, Linie in 45°-Schritten |
| [Umschalt] beim Größe ändern | Seitenverhältnis beibehalten (bei Bildern: frei verzerren) |
| [Umschalt] beim Drehen | in Winkelschritten drehen |
| [Strg] beim Verschieben | Kopie ablegen |
| [Alt] beim Ziehen eines Steuergriffs | ohne Fangen |
