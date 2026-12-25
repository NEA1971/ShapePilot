# Rahmen und Schriftfeld

Technische Zeichnungen brauchen einen Rahmen, ein Schriftfeld mit Titel, Nummer und Revision und oft eine Feldeinteilung am Rand. ShapePilot baut das aus drei Teilen zusammen:

- dem **Rahmen** der Seite – Rahmenlinien, Feldeinteilung, Faltmarken, Kopf- und Fußzeile, rechtlicher Hinweis,
- den **Zeichnungsköpfen** – eigenständigen Shapes aus der Schablone „Rahmen und Zeichnungsköpfe“, die sich an eine Ecke des Rahmens andocken,
- den **Eigenschaften der Zeichnung** – Titel, Nummer, Projekt, Autor, Revisionen und Logo, die Rahmen und Zeichnungsköpfe auf allen Seiten füllen.

## Die Eigenschaften der Zeichnung

**Datei › Eigenschaften…** sammelt die Angaben, die in Schriftfeldern, Kopf- und Fußzeilen und Feldern erscheinen. Trägst du sie einmal ein, stehen sie auf allen Seiten richtig.

| Feld | Beispiel |
|---|---|
| Titel, Untertitel | Übersichtsplan Leittechnik, Gebäude A |
| Zeichnungsnummer | 4711-LT-001 |
| Projekt | Neubau Betriebshof |
| Erstellt durch, Geprüft von, Genehmigt von | Namen oder Kürzel |
| Organisation, Verantwortliche Abteilung | Firma und Abteilung |
| Technische Referenz, Dokumentenart, Dokumentenstatus | nach Bedarf, etwa für DIN EN ISO 7200 |
| Änderung, Ausgabedatum | aktueller Änderungsstand und Datum |
| Sprache, Rechtlicher Eigentümer, Klassifikation | weitere Angaben für das Schriftfeld nach ISO 7200 |
| Rechtlicher Hinweis | Schutzvermerk, der am Rahmen erscheinen kann |
| Logo | ein Bild oder SVG für Zeichnungsköpfe |

Dazu kommen die **Zeichnungssprache** – in ihr erscheinen Beschriftungen von Schriftfeld und Feldern, unabhängig von der Sprache der Oberfläche – und das **Datumsformat**. Maßstab, Blatt und Format kommen nicht aus den Eigenschaften, sondern von der jeweiligen Seite.

### Die Revisionsliste

Unter **Revisionsliste** führst du die Änderungsstände der Zeichnung: je Zeile **Version**, **Beschreibung**, **Datum** und **Name**. **Revision hinzufügen** legt eine neue Zeile an. Arbeitest du mit Versionen, trägt ShapePilot beim Anlegen, Prüfen und Freigeben Änderung, Erstellt durch, Geprüft von, Genehmigt von und die Revisionsliste selbst ein (Kapitel 17, „So geht's: Versionsangaben im Zeichnungskopf“). Die **Reihenfolge in Revisionstabellen** – **Neueste oben** oder **Neueste unten** – bestimmt, wie Zeichnungsköpfe die Liste zeigen. Hat ein Zeichnungskopf weniger Zeilen als die Liste Einträge, zeigt er die Initialversion und die neuesten.

### Das Logo

Unter **Logo** lädst du ein Bild oder eine SVG-Datei hoch oder wählst ein schon geladenes aus. Zeichnungsköpfe zeigen es in ihrem Logo-Feld. **Logo für neue Zeichnungen** legt ein Logo fest, das jede neue Zeichnung automatisch bekommt.

## Der Rahmen

### Einen Rahmen einfügen

Du hast zwei Wege:

- Ziehe den Master **Rahmen ISO 5457** oder **Druckrand** aus der Schablone **Rahmen und Zeichnungsköpfe** auf die Seite. Er passt sich selbst dem Papierformat an. Ein zweiter Rahmen ersetzt den ersten.
- Oder öffne das Rahmen-Fenster (siehe unten), wähle dort einen der beiden Rahmen und klicke auf **Rahmen einfügen**.

| Rahmen | Wofür |
|---|---|
| **Rahmen ISO 5457** | technische Zeichnungen: Rahmen mit Feldeinteilung bis an den Papierrand, dazu ein Zeichnungskopf |
| **Druckrand** | einfache Blätter ohne Zeichnungskopf: eine dünne Linie 5 mm vom Papierrand, darunter eine Fußzeile mit Titel, Blatt und Datum |

Beim **Druckrand** stehen alle Angaben in der Kopf- und der Fußzeile, und nur diese beiden stellst du ein. Die mitgelieferte Fußzeile lautet `{title} · {pageno}/{pages} · {today}`; die Kopfzeile ist leer.

Der Rahmen gehört zur Seite: Er passt sich an, wenn sich Format oder Ausrichtung ändern, auch beim Drehen der Seite, und neue Seiten übernehmen ihn.

### Den Rahmen einstellen

Das Rahmen-Fenster öffnest du mit einem Doppelklick auf den Rand des Rahmens, über **Objekteigenschaften › Rahmen**, im klassischen Menü über **Seite › Rahmen bearbeiten…** oder mit einem Klick auf die Blattangabe in der Statusleiste. Es zeigt links die Einstellungen und rechts eine **Vorschau** der aktuellen Seite. Änderungen wirken sofort auf den Rahmen dieser Seite.

| Einstellung | Bedeutung |
|---|---|
| Abstand zum Papierrand | links, oben, rechts, unten; neue Rahmen beginnen am Papierrand (0 mm), für einen Heftrand vergrößerst du links |
| Rahmenlinie | Breite der Rahmenlinie |
| Feldeinteilung | Felder am Rahmen, Zahlen waagerecht, Buchstaben senkrecht, mit ungefährer **Feldgröße** und **Rahmenstärke** |
| Faltmarken (DIN 824) | **Faltmarken zeigen** schaltet sie ein, vorgewählt ist Form B ohne Heftrand; Form A ist mit Heftrand. In neuen Rahmen sind sie aus |
| Mittenmarken | Markierungen in der Mitte jeder Seite, in neuen Rahmen aus |
| Kopfzeile, Fußzeile | Text mit Feldern, nur bei Rahmen ohne Feldeinteilung |
| Rechtlicher Hinweis | nicht drucken, links senkrecht oder unten links waagerecht, mit Schrifthöhe |
| Schrifthöhe | Größe der Schrift in Feldeinteilung, Kopf- und Fußzeile |

Die Felder der Feldeinteilung verteilt ShapePilot gleichmäßig, in gerader Anzahl und symmetrisch nach ISO 5457; die Buchstaben I und O werden ausgelassen.

In Kopf- und Fußzeile setzt du Felder in geschweiften Klammern ein: {title}, {subtitle}, {number}, {project}, {author}, {checker}, {approved}, {revision}, {date}, {today}, {now}, {page}, {pageno}, {pages}, {sheet}, {scale} und {format}. „Blatt {sheet} – {title}“ ergibt etwa „Blatt 2/5 – Übersichtsplan“.

### Den Rahmen entfernen

**Rahmen entfernen** im Rahmen-Fenster nimmt den Rahmen von der Seite; angedockte Zeichnungsköpfe bleiben stehen.

## Zeichnungsköpfe

Ein Zeichnungskopf ist ein Shape mit Feldern, die sich aus den Eigenschaften der Zeichnung und der Seite füllen. Die Schablone **Rahmen und Zeichnungsköpfe** enthält zwei:

- **Zeichnungskopf einfach** – Titel, Zeichnungsnummer, Projekt, Ausgabedatum, Maßstab, Erstellt durch, Änderung und Blatt,
- **Zeichnungskopf ISO 7200** – das Schriftfeld nach DIN EN ISO 7200 mit Abteilung, Technischer Referenz, Dokumentenart und -status, Erstellt durch, Genehmigt von, Titel, Untertitel, Eigentümer, Zeichnungsnummer, Änderung, Ausgabedatum, Sprache, Klassifikation, Maßstab und Blatt.

Logo und Revisionstabelle kannst du in einem eigenen Zeichnungskopf ergänzen (siehe unten).

### So geht's: Zeichnungskopf auf alle Seiten

1. Ziehe den Zeichnungskopf auf die Seite.
2. Er dockt sich an die Ecke unten rechts des Rahmens an. Die Ecke stellst du in **Objekteigenschaften › Verhalten › An Rahmenecke andocken** ein: aus, unten rechts, unten links, oben rechts oder oben links.
3. Wähle im Kontextmenü des Zeichnungskopfs **Kopf auf alle Seiten**. Alle anderen Seiten bekommen eine Kopie an derselben Ecke.

Ein angedockter Zeichnungskopf bleibt an seiner Ecke, wenn sich Format oder Ausrichtung der Seite ändern, und neue Seiten übernehmen ihn.

### Eigene Zeichnungsköpfe

Ein eigener Zeichnungskopf ist ein gewöhnlicher Master mit Feldern (Kapitel 7):

1. Kopiere einen der mitgelieferten Zeichnungsköpfe in eine eigene Schablone (**In eigene Schablone kopieren und bearbeiten**, Kapitel 4) oder zeichne einen neuen.
2. Öffne ihn mit **Master bearbeiten** und ändere Linien, Texte und Felder. Felder für die Eigenschaften der Zeichnung findest du unter **Einfügen › Text › Feld… › Zeichnungseigenschaften**, die Revisionstabelle über die Funktion REVISION (Anhang B).
3. Für das Logo fügst du mit **Einfügen › Grafik › Logo-Platzhalter** einen Platzhalter ein. Er zeigt das Logo der Zeichnung eingepasst und mittig; hat die Zeichnung kein Logo, bleibt er leer und wird nicht gedruckt.
4. Speichere den Master und die Schablone.

> **Für Visio-Umsteiger:** In Visio liegen Rahmen und Schriftfeld meist auf einer Hintergrundseite. In ShapePilot gehören sie zur Seite selbst und passen sich ihrem Format an. Beim Export nach Visio legt ShapePilot den Rahmen auf eine Hintergrundseite.
