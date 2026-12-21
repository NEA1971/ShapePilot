# Shape-Daten und Formeln

Shapes können mehr als nur aussehen: Sie tragen **Shape-Daten** – etwa Hersteller, Typ, IP-Adresse, Leistung oder Preis – und können mit **Formeln** rechnen. Aus den Daten entstehen Stücklisten und Berichte (Kapitel 12), Formeln färben Shapes nach ihrem Status, beschriften sie selbst oder halten Maße voneinander abhängig.

## Shape-Daten

### Felder definieren

Welche Datenfelder ein Shape hat, legst du mit **Daten › Shape-Daten › Felder definieren…** fest. Markiere vorher das Shape oder die Shapes, die die Felder bekommen sollen.

Im Reiter **Markierte Shapes** stehen links die Felder, rechts die Einstellungen des gewählten Felds:

| Einstellung | Bedeutung |
|---|---|
| Bezeichnung | wie das Feld im Fenster Shape-Daten heißt, etwa „Nennleistung“ |
| Name | Name für Formeln, etwa „Leistung“ (nur Buchstaben, Ziffern und _); folgt der Bezeichnung, bis du ihn von Hand änderst |
| Typ | Text, Zahl, Währung, Datum, Dauer, Ja/Nein, Feste Liste oder Liste mit eigener Eingabe |
| Werte | bei Listen die Einträge, durch ; getrennt, etwa rot;grün;blau |
| Nachkommastellen, Einheit | bei Zahlen |
| Format | wie der Wert gezeigt wird, etwa 0.00 für zwei Nachkommastellen, 0.0" kW" mit Einheit oder dd.MM.yyyy für ein Datum |
| Wert | Vorgabewert für die markierten Shapes; bleibt das Feld unverändert, behält jedes Shape seinen Wert |
| Hinweis | erscheint, wenn die Maus im Fenster Shape-Daten über der Bezeichnung steht |
| Unsichtbar | das Feld erscheint nicht im Fenster Shape-Daten, steht aber für Formeln zur Verfügung |

**Neu**, **Löschen**, **Nach oben** und **Nach unten** verwalten die Felder. Stammt das Shape aus einem Master, legt **Auch am Master „…“ festlegen** die Felder zusätzlich am Master fest – für neue und vorhandene Kopien.

### Datensätze

Viele Shapes brauchen dieselben Felder, etwa alle Netzwerkgeräte Hersteller, Modell, IP-Adresse und Standort. Dafür gibt es **Datensätze**: benannte Sammlungen von Feldern, die du einmal anlegst und dann beliebigen Shapes gibst.

- Im Reiter **Datensätze** legst du mit **Neu** einen Datensatz an und definierst seine Felder wie oben.
- **Als Datensatz speichern** im Reiter **Markierte Shapes** macht die Felder des markierten Shapes zu einem Datensatz.
- **Datensatz hinzufügen…** gibt den markierten Shapes die Felder eines Datensatzes.

Ändert sich ein Datensatz, ändern sich die Felder aller Shapes, die ihn benutzen. **Verbindung lösen** trennt ein einzelnes Feld vom Datensatz; es bleibt am Shape, folgt Änderungen aber nicht mehr.

### Das Fenster Shape-Daten

**Ansicht › Fenster › Shape-Daten** zeigt die Felder des markierten Shapes zum Eintragen. Feste Listen bieten ihre Werte zur Wahl, Ja/Nein-Felder ein Häkchen; alle anderen Felder nehmen getippten Text an, Zahlen und Datumsangaben werden nach ihrem Format gezeigt. Sind mehrere Shapes markiert, stehen unterschiedliche Werte als „unterschiedlich“; eine Eingabe gilt dann für alle.

Beginnt ein Wert mit „=“, wird er eine Formel – etwa `=PROP("Leistung")*PROP("Anzahl")`. Dann erscheint neben dem Feld das **fx** für die Formelreferenz.

> **Für Visio-Umsteiger:** Shape-Daten heißen auch in Visio so; ältere Visio-Versionen nannten sie „Benutzerdefinierte Eigenschaften“. Sie werden mit Visio-Zeichnungen in beide Richtungen ausgetauscht. Datensätze entsprechen den Shape-Datensätzen in Visio.

### Daten 1 bis 3

Unabhängig von den Shape-Daten hat jedes Shape die drei freien Felder **Daten 1**, **Daten 2** und **Daten 3** sowie einen **Hilfetext** unter **Objekteigenschaften › Spezial**, wie in Visio. Der Hilfetext erscheint als Hinweis, wenn die Maus über dem Shape steht.

## Shape-Daten importieren und exportieren

### Exportieren

**Daten › Import/Export › Exportieren…** schreibt die Shape-Daten in eine Tabelle: Excel (.xlsx), LibreOffice (.ods) oder CSV mit Semikolon. Jede Zeile ist ein Shape – auch Mitglieder von Gruppen – mit Seite, ID, Name und Master, danach eine Spalte je Feld. **Bereich** wählt die **Ganze Zeichnung**, die **Aktuelle Seite** oder die **Markierung**; **Auch Shapes ohne Shape-Daten** nimmt alle Shapes auf.

### Importieren

**Importieren…** liest eine so aufgebaute Tabelle zurück. Die Shapes werden über Seite und ID wiedererkannt; Spalten, die es als Feld noch nicht gibt, werden neue Textfelder. Vor dem Einlesen zeigt ShapePilot, wie viele Shapes und Werte sich ändern, welche Felder neu sind und welche Zeilen kein passendes Shape haben.

So pflegst du Daten bequem in einer Tabellenkalkulation: exportieren, in Excel oder LibreOffice bearbeiten, wieder einlesen. Seite und ID dürfen dabei nicht verändert werden. Rückgängig nimmt den Import zurück.

## Formeln

Eine Formel berechnet einen Wert aus anderen Werten. Formeln gibt es an vier Stellen:

| Wo | Wofür |
|---|---|
| Größe und Position, Eingabe mit „=“ | Breite, Höhe, Winkel und Lage aus anderen Werten |
| Objekteigenschaften › Formeln | Breite, Höhe, Winkel, Füllfarbe, Linienfarbe, Linienstärke, Text, Sichtbar, Textposition, Textblock-Breite und -Höhe sowie jedes Datenfeld |
| Felder im Text | was ein Feld anzeigt (Kapitel 7) |
| Shape-Daten mit „=“ | ein berechneter Datenwert |

### Aufbau einer Formel

- **Zahlen** mit Dezimalpunkt: 2.5. Längen rechnen Formeln in Millimetern, Winkel in Grad.
- **Texte** in Anführungszeichen: "Pumpe". Ein Anführungszeichen im Text wird verdoppelt.
- **Rechenzeichen:** + − * / und ^ für Potenzen, & hängt Texte aneinander, = <> < > <= >= vergleichen.
- **Funktionen** werden englisch geschrieben, Groß- und Kleinschreibung ist egal. Argumente stehen in Klammern und werden mit Semikolon getrennt (Komma geht auch): ROUND(Width; 1).
- **Bezüge** lesen Werte des Shapes: Width, Height, Angle, PinX, PinY, Prop.Feldname.

### Beispiele

| Formel | Wo | Wirkung |
|---|---|---|
| Width/2 | Höhe | das Shape ist immer halb so hoch wie breit |
| PROP("Typ") & " " & ID() | Text | beschriftet sich selbst, etwa „Kamera 12“ |
| IF(PROP("Status")="Störung"; RGB(220;40;40); RGB(0;160;0)) | Füllfarbe | rot bei Störung, sonst grün |
| `PROP("Spannung")*PROP("Strom")` | Datenfeld Leistung | rechnet die Leistung aus |
| PROP("IP"; "Server 1") | Text | zeigt die IP-Adresse eines anderen Shapes |
| COUNT("Videokamera"; "Seite") | Feld im Text | Anzahl der Kameras auf dieser Seite |
| SUMPROP("Leistung") | Feld im Text | Summe der Leistung aller Shapes der Zeichnung |
| FORMAT(NOW(); "dd.MM.yyyy") | Feld im Text | das heutige Datum |
| PROP("Aktiv") | Sichtbar | das Shape erscheint nur, wenn das Feld „Aktiv“ angehakt ist |

Die vollständige Liste aller Funktionen mit Erklärung und Beispielen steht in Anhang B und im Programm unter **Hilfe › Formelreferenz**.

### Hilfe beim Schreiben

- **fx** neben jedem Formelfeld öffnet die Formelreferenz. **Einfügen** bei einer Funktion setzt sie an der Cursorstelle in das Feld, aus dem du gekommen bist.
- Tippst du eine Funktion mit Klammer, etwa „ROUND(“, erscheint unter dem Feld ein kleiner **Funktionshinweis** mit der Schreibweise; das Argument, an dem du gerade bist, ist fett. **Mehr…** springt zur Erklärung in der Referenz, × oder [Esc] blendet den Hinweis aus, bis du eine neue Funktion beginnst.
- **[F1]** im Formelfeld öffnet die Formelreferenz bei der Funktion, in der der Cursor steht.

### Fehler

Ist eine Formel nicht lesbar oder passt ihr Ergebnis nicht, zeigt ShapePilot den Grund neben dem Feld: „Formel nicht lesbar“, „keine Zahl“, „keine Farbe“, „Datenfeld fehlt“, „verweist auf sich selbst“ oder „Schleife: Shapes verweisen gegenseitig aufeinander“. Der alte Wert bleibt dann stehen.

### Formel entfernen

In den Objekteigenschaften leerst du die Formelzeile. In **Größe und Position** gibst du einen festen Wert ohne „=“ ein oder übernimmst den Formel-Editor leer.

> **Für Visio-Umsteiger:** Die Formeln ähneln dem ShapeSheet von Visio: Width, Height, Angle, PinX, PinY und Prop.Name funktionieren wie dort, ebenso IF, AND, OR, NOT, RGB und FORMAT. Funktionen wie COUNT, SUMPROP oder PROP mit Shape-Namen sind ShapePilot-Erweiterungen. Beim Export nach Visio werden ShapePilot-eigene Formeln als feste Werte geschrieben.
