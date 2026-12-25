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

### Hilfetext

Jedes Shape kann unter **Objekteigenschaften › Spezial** einen **Hilfetext** haben. Er erscheint als Hinweis, wenn die Maus über dem Shape steht.

> **Für Visio-Umsteiger:** Die Felder Daten 1 bis 3 aus Visios Fenster „Spezial“ gibt es in ShapePilot nicht. Stehen in einer Visio-Zeichnung oder in einer Zeichnung aus einer älteren Version Angaben darin, werden sie zu Shape-Daten mit den Namen „Daten 1“ bis „Daten 3“.

## Shape-Daten importieren und exportieren

### Exportieren

**Daten › Import/Export › Exportieren…** schreibt die Shape-Daten in eine Tabelle: Excel (.xlsx), LibreOffice (.ods) oder CSV mit Semikolon. Jede Zeile ist ein Shape – auch Mitglieder von Gruppen – mit Seite, ID, Name und Master, danach eine Spalte je Feld. **Bereich** wählt die **Ganze Zeichnung**, die **Aktuelle Seite** oder die **Markierung**; **Auch Shapes ohne Shape-Daten** nimmt alle Shapes auf.

### Importieren

**Importieren…** liest eine so aufgebaute Tabelle zurück. Die Shapes werden über Seite und ID wiedererkannt; Spalten, die es als Feld noch nicht gibt, werden neue Textfelder. Vor dem Einlesen zeigt ShapePilot, wie viele Shapes und Werte sich ändern, welche Felder neu sind und welche Zeilen kein passendes Shape haben.

So pflegst du Daten bequem in einer Tabellenkalkulation: exportieren, in Excel oder LibreOffice bearbeiten, wieder einlesen. Seite und ID dürfen dabei nicht verändert werden. Rückgängig nimmt den Import zurück.

## Externe Daten

Shapes lassen sich mit den Zeilen einer Tabelle verknüpfen, die außerhalb der Zeichnung liegt. Typisch ist eine Geräteliste: Jedes Gerät hat eine Zeile, und die Shape-Daten in der Zeichnung kommen aus dieser Liste. Ändert sich die Liste, holt ein Klick auf **Aktualisieren** die neuen Werte.

Als Tabelle geht:

| Art | Lesen und verknüpfen | Liste neu anlegen | Shapes nachträglich aufnehmen |
|---|---|---|---|
| Excel (.xlsx), LibreOffice (.ods), CSV | ja, erstes Blatt | ja, als neue Datei | nein |
| SQLite-Datei | ja | ja | ja |
| PostgreSQL | ja | ja | ja |
| MariaDB, MySQL | ja | ja | ja |

ShapePilot löscht in der Tabelle nie eine Zeile. Neue Tabellen und neue Zeilen legt es nur auf deinen Wunsch an, und vorhandene Werte ändert es nur, wenn du das für eine Datenbanktabelle erlaubst und jedes Mal bestätigst (siehe „Änderungen zurückschreiben“).

### Verbindungen

Eine Verbindung sagt, wo die Tabelle liegt. Sie gehört zum Rechner, nicht zur Zeichnung: In der Zeichnung steht nur ihr Name. Öffnet ein Kollege die Zeichnung, richtet er bei sich eine Verbindung mit demselben Namen ein.

1. Wähle **Daten › Externe Daten › Externe Daten…** und dort **Verbindungen…**.
2. Lege mit **Neu** eine Verbindung an und gib ihr einen Namen, zum Beispiel „Geräteliste Projekt X“.
3. Wähle die **Art**. Bei Dateien bestimmst du mit **Vorhandene…** die Datei, oder mit **Neue…** den Ort für eine Liste, die ShapePilot erst anlegen soll. Bei einer Datenbank trägst du **Server**, **Datenbank**, **Benutzer** und **Kennwort** ein. Der **Port** bleibt leer, wenn es der übliche ist.
4. **Verbindung testen** zeigt, ob es klappt.

**Verschlüsselt verbinden (TLS)** verlangt vom Server ein gültiges Zertifikat. Hat deine Firma eine eigene Zertifizierungsstelle, gib deren **Zertifikatsdatei** (.pem) an.

### Kennwörter

Mit **Kennwort verschlüsselt speichern** musst du es nicht jedes Mal eingeben. ShapePilot verschlüsselt es und legt den Schlüssel dafür im Schlüsselspeicher des Systems ab: unter Windows in der Anmeldeinformationsverwaltung, unter Linux im Schlüsselbund von GNOME oder einem vergleichbaren Dienst. Die Einstellungsdatei allein nützt also niemandem. Gibt es keinen Schlüsselspeicher, gilt das Kennwort nur bis zum Beenden. Genauso wird der API-Schlüssel für LanguageTool gespeichert.

### So geht's: eine Geräteliste aus der Zeichnung anlegen

Dieser Weg passt, wenn die Zeichnung zuerst da ist.

1. Gib den Shapes ihre Shape-Daten, zum Beispiel „Nummer“, „IP-Adresse“ und „Leistung“.
2. Wähle **Daten › Externe Daten › Externe Daten…** und **Liste aus der Zeichnung anlegen…**.
3. Wähle die Verbindung, den Namen der Tabelle, den Bereich und die Felder. Darunter steht, wie viele Zeilen entstehen.
4. **Anlegen** schreibt die Tabelle und verknüpft die Shapes.

Die erste Spalte heißt **Kennung**. Darin steht für jedes Shape eine eindeutige Kennung, die nie ein zweites Mal vergeben wird. Lass diese Spalte unverändert; an ihr erkennt ShapePilot die Zeile wieder. Name, Master und Seite stehen nur zur Orientierung dabei und werden nicht zurückgelesen.

Kommen später Shapes hinzu, nimmt **Mehr › Fehlende Shapes in die Liste aufnehmen…** sie in eine Datenbanktabelle auf.

### So geht's: eine vorhandene Liste verknüpfen

Dieser Weg passt, wenn es die Liste schon gibt.

1. Wähle **Vorhandene Tabelle verknüpfen…**, dann Verbindung und Tabelle. Statt einer Tabelle geht auch eine **Eigene Abfrage**; sie muss mit SELECT oder WITH beginnen und darf nur lesen.
2. Prüfe die **Schlüsselspalte**. Jeder Wert darin darf nur einmal vorkommen, zum Beispiel die Gerätenummer.
3. Wähle die Spalten, die Shape-Daten füllen sollen, und bei Bedarf eine andere Bezeichnung.
4. Verknüpfe die Shapes:
    - **Ziehen:** Zieh eine Zeile aus dem Fenster auf ein Shape. Auf einer leeren Stelle entsteht ein neues Shape.
    - **Mit markiertem Shape verknüpfen:** Klicke eine Zeile an und markiere ein Shape.
    - **Automatisch verknüpfen:** Haben die Shapes schon ein Feld mit dem Schlüssel, etwa „Nummer“, findet ShapePilot die passenden Zeilen selbst.

Eine Zeile gehört immer zu genau einem Shape. Kopierst du ein verknüpftes Shape, ist die Kopie nicht verknüpft; beim Ausschneiden und Einfügen auf einer anderen Seite bleibt die Verknüpfung erhalten.

### So geht's: Shapes aus Zeilen anlegen

Dieser Weg passt, wenn die Liste zuerst da ist und die Zeichnung erst entsteht.

**Ein einzelnes Shape:** Zieh eine Zeile aus dem Fenster **Externe Daten** auf eine leere Stelle. Dort entsteht ein verknüpftes Shape. Welcher Master und welche Beschriftung es bekommt, richtet sich nach den zuletzt benutzten Einstellungen des folgenden Fensters.

**Viele auf einmal:**

1. Filtere bei Bedarf die Zeilen oder markiere mehrere: [Strg]+Klick nimmt einzelne dazu, [Umschalt]+Klick einen Bereich.
2. Klicke auf **Shapes aus Zeilen anlegen…**.
3. Lege fest, was entstehen soll. Auf der Seite siehst du die neuen Shapes gestrichelt.
4. **Anlegen** erzeugt sie.

| Einstellung | Bedeutung |
|---|---|
| Freie Zeilen | alle, die gefilterten oder die markierten. Zeilen, die schon ein Shape haben, bleiben immer außen vor. |
| Master: Einer für alle | derselbe Master für jede Zeile, oder ein einfaches Rechteck |
| Master: Nach einer Spalte | Eine Spalte wie „Gerätetyp“ entscheidet. Zu jedem Wert wählst du den Master; gleichnamige sind schon eingetragen. Ohne passenden Master entsteht ein Rechteck, mit **(auslassen)** gar nichts. |
| Beschriftung | Diese Spalte steht als Text im Shape und folgt der Tabelle. Hat der Master eigene Textfelder, bleibt sein Text. |
| Position: Im Raster | von links oben, mit der gewählten Zahl an Spalten und dem Abstand; vorhandene Shapes werden nicht überdeckt |
| Position: Aus zwei Spalten | X und Y in Millimetern ab der linken unteren Blattecke, gemeint ist die Mitte des Shapes. Fehlt ein Wert, kommt das Shape ins Raster. |
| Gruppieren nach | je Wert ein Block mit Überschrift, zum Beispiel je Standort |
| Seite | Eine Spalte nennt die Seite. Fehlende Seiten legt ShapePilot hinter der aktuellen an, mit demselben Zeichnungsrahmen. |

Zur Wahl stehen die Master der Zeichnung und der geöffneten Schablonen. Passen nicht alle Shapes auf das Blatt, stehen die übrigen rechts daneben, und das Fenster nennt ihre Zahl. Auf einmal entstehen höchstens 2000 Shapes.

[Strg]+[Z] nimmt alles in einem Schritt zurück. Verteilen sich die Shapes auf mehrere Seiten, gilt das je Seite, und neu angelegte Seiten bleiben stehen; lösche sie bei Bedarf selbst. Die Einstellungen merkt sich die Zeichnung.

### Aktualisieren

**Daten › Externe Daten › Aktualisieren** liest alle verknüpften Tabellen neu. Auf Wunsch fragt ShapePilot auch beim Öffnen der Zeichnung danach. Kommen in der Tabelle Zeilen hinzu, meldet ShapePilot zum Beispiel „Neue Zeilen ohne Shape: 3“; Shapes entstehen daraus nur, wenn du sie anlegst. Von allein ändert sich nie etwas, und ohne Verbindung bleiben die letzten Werte stehen. [Strg]+[Z] nimmt die Änderungen zurück, je Seite.

Felder aus der Tabelle sind in der Zeichnung gesperrt, solange du Änderungen nicht erlaubst, und tragen im Fenster Shape-Daten ein Kettensymbol. Berechnet eine Formel das Feld, gilt die Formel.

### Änderungen zurückschreiben

Normalerweise fließen Werte nur von der Tabelle in die Zeichnung. Für Datenbanktabellen (SQLite, PostgreSQL, MariaDB, MySQL) geht es auf Wunsch auch andersherum. Excel-, LibreOffice- und CSV-Dateien, Ansichten und eigene Abfragen bleiben nur lesend.

**Einmal je Tabelle erlauben:** Wähle im Fenster **Externe Daten** den Punkt **Mehr › Einrichtung ändern…** und schalte **Änderungen in der Zeichnung erlauben** ein. Danach sind die Felder in den Shape-Daten frei. Die Schlüsselspalte bleibt immer gesperrt.

**So geht's:**

1. Ändere die Werte in der Zeichnung wie gewohnt. Das Shape bekommt einen violetten Stift, und das Feld ist violett beschriftet; der Tooltip zeigt den Wert der Tabelle.
2. Wähle **Daten › Externe Daten › Zurückschreiben…**. ShapePilot liest die Tabelle neu und zeigt jeden geänderten Wert: was in der Tabelle steht und was in der Zeichnung.
3. Entscheide je Zeile unter **Was tun?**:

| Auswahl | Wirkung |
|---|---|
| In die Tabelle | der Wert der Zeichnung wird geschrieben |
| Tabelle gilt | deine Änderung wird verworfen, das Shape übernimmt den Wert der Tabelle |
| Später | nichts geschieht, die Änderung bleibt vorgemerkt |

4. Der Knopf **… in die Tabelle schreiben** schreibt die gewählten Werte.

**Konflikte:** Hat inzwischen jemand denselben Wert in der Tabelle geändert, steht die Zeile oben, der Tabellenwert ist orange und **Was tun?** ist noch offen. Entscheidest du nicht, bleibt der Wert für später stehen.

**Alles oder nichts:** Lehnt die Datenbank einen Wert ab, etwa einen Text in einer Zahlenspalte oder mangels Schreibrecht, wird keiner geschrieben, und das Fenster nennt den Grund. Das gilt auch, wenn sich die Tabelle zwischen Vorschau und Schreiben noch ändert.

**Gut zu wissen:**

- Berechnete Felder werden mit ihrem Ergebnis geschrieben und sind in der Liste mit „berechnet“ gekennzeichnet.
- Ein leeres Feld leert den Wert in der Tabelle.
- Passt die Datenbank einen Wert an, zum Beispiel durch Runden, sagt ShapePilot das.
- **Aktualisieren** überschreibt Änderungen nicht, die noch nicht zurückgeschrieben sind, und nennt ihre Zahl.
- Fehlt die Zeile in der Tabelle, wird das nur gemeldet.
- [Strg]+[Z] wirkt nur in der Zeichnung. Um einen alten Wert in der Tabelle wiederherzustellen, nimm die Änderung in der Zeichnung zurück und schreibe noch einmal zurück.

**Protokoll:** Jeder geschriebene Wert wird mit Zeit, Benutzer, Tabelle, Zeile, Shape, Feld, altem und neuem Wert in der Zeichnung festgehalten. **Protokoll…** im Fenster **Externe Daten** zeigt die Liste und speichert sie als CSV-Datei. Speichere nach dem Zurückschreiben die Zeichnung, sonst geht der Protokolleintrag verloren.

### Zeichen am Shape

| Zeichen | Bedeutung |
|---|---|
| blaue Kette | verknüpft |
| violetter Stift | in der Zeichnung geändert, noch nicht zurückgeschrieben |
| orange, durchgestrichen | Die Zeile fehlt in der Tabelle. Das Shape behält seine Werte. |
| grau, durchgestrichen | Du hast die Verknüpfung gelöst. |
| kein Zeichen | nie verknüpft |

Die Zeichen gibt es nur auf dem Bildschirm, nie im Druck oder Export. **Ansicht › Zeichen für externe Daten** schaltet sie aus. Shapes ohne Zeile stehen auch als Liste im Fenster **Externe Daten**; ein Klick springt hin.

Im Kontextmenü unter **Objekteigenschaften › Externe Daten** kannst du die Zeile zeigen, die **Verknüpfung lösen**, sie wieder herstellen oder das graue **Zeichen entfernen**.

### Freigegebene Versionen und Viewer

Gespeicherte Versionen (Kapitel 17) ändern sich durch das Aktualisieren nicht, nur der Arbeitsstand. Weichen die neuen Werte von der freigegebenen Version ab, gilt die Zeichnung als geändert. Der ShapePilot Viewer verbindet sich nie mit einer Tabelle.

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
