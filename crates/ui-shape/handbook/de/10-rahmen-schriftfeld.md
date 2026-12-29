# Rahmen und Schriftfeld

Technische Zeichnungen brauchen einen Rahmen, ein Schriftfeld mit Titel, Nummer und Revision und oft eine Feldeinteilung am Rand. ShapePilot baut das aus drei Teilen zusammen:

- dem **Rahmen** der Seite – Rahmenlinien, Feldeinteilung, Faltmarken, Kopf- und Fußzeile, rechtlicher Hinweis,
- den **Zeichnungsköpfen** – eigenständigen Shapes aus der Schablone „Rahmen und Zeichnungsköpfe“, die sich an eine Ecke des Rahmens andocken,
- den **Eigenschaften der Zeichnung** – Titel, Nummer, Projekt, Autor und Logo, die Rahmen und Zeichnungsköpfe auf allen Seiten füllen.

## Die Eigenschaften der Zeichnung

**Datei › Eigenschaften…** sammelt die Angaben, die in Schriftfeldern, Kopf- und Fußzeilen und Feldern erscheinen. Trägst du sie einmal ein, stehen sie auf allen Seiten richtig.

| Feld | Beispiel |
|---|---|
| Titel, Untertitel | Übersichtsplan Leittechnik, Gebäude A |
| Zeichnungsnummer | 4711-LT-001 |
| Projekt | Neubau Betriebshof |
| Erstellt durch, Geprüft von, Genehmigt von | Namen oder Kürzel, daneben unter **am** je ein eigenes Datum |
| Organisation, Verantwortliche Abteilung | Firma und Abteilung |
| Technische Referenz, Dokumentenart, Dokumentenstatus | nach Bedarf, etwa für DIN EN ISO 7200 |
| Änderung, Ausgabedatum | aktueller Änderungsstand und Datum |
| Sprache, Rechtlicher Eigentümer | weitere Angaben für das Schriftfeld nach ISO 7200 |
| Klassifizierung | Auswahl aus deinen Klassen, etwa „Intern“ |
| Eigene Felder | was sonst noch gebraucht wird, etwa eine Vertragsnummer |
| Rechtlicher Hinweis | Schutzvermerk, der am Rahmen erscheinen kann |
| Logo | ein Bild oder SVG für Zeichnungsköpfe |

Dazu kommen die **Zeichnungssprache** – in ihr erscheinen Beschriftungen von Schriftfeld und Feldern, unabhängig von der Sprache der Oberfläche – und das **Datumsformat**. Maßstab, Blatt und Format kommen nicht aus den Eigenschaften, sondern von der jeweiligen Seite.

Die Datumsfelder zeigen das Format grau, solange sie leer sind. Du darfst ein Datum in beiden Schreibweisen eingeben, auch kurz wie „3.2.26“: Verlässt du das Feld, stellt ShapePilot es auf das Datumsformat der Zeichnung um. Schaltest du das Format um, folgen alle Daten der Eigenschaften und der Revisionstabelle. Text, der kein Datum ist, bleibt stehen.

Die Eigenschaften dürfen mehr enthalten, als der Zeichnungskopf zeigt. Welche davon er zeigt, wählst du im Zeichnungskopf selbst (siehe unten).

### Eigene Felder

Mit **Feld hinzufügen** legst du unter **Eigene Felder** ein Feld mit eigenem Namen und Wert an. Es steht danach überall zur Wahl, wo auch die übrigen Eigenschaften stehen: im Zeichnungskopf, unter **Einfügen › Text › Feld…** und als `{Name}` in Kopf- und Fußzeile. In Formeln heißt es `DOCPROPERTY("Name")`.

### Die Klassen der Klassifizierung

Welche Klassen zur Wahl stehen, legst du mit **Klassen bearbeiten…** am Ende der Auswahlliste fest; das öffnet **Datei › Einstellungen… › Zeichnung › Klassifizierung**. Dort kannst du Klassen umbenennen, hinzufügen, entfernen und verschieben. Die Änderungen gelten mit **OK** oder **Übernehmen**. Vorgegeben sind Öffentlich, Intern, Vertraulich und Streng vertraulich.

Jede Klasse hat einen deutschen und einen englischen Text. In der Auswahl und im Zeichnungskopf steht der Text der **Zeichnungssprache**; stellst du sie um, wechselt die gewählte Klasse mit. Lässt du einen der beiden Texte leer, gilt der andere für beide Sprachen. Die Liste gehört zum Programm, die gewählte Klasse zur Zeichnung: Eine Klasse, die in deiner Liste fehlt, bleibt in der Zeichnung stehen.

### Die Revisionen

Die Revisionen des Zeichnungskopfs stehen nicht in den Eigenschaften, sondern im Fenster **Datei › Versionen…**: Dort wählst du mit Haken, welche Versionen die Revisionstabelle zeigt, und änderst ihren Text (Kapitel 17, „Die Revisionen im Zeichnungskopf“). Der Knopf **Versionen…** unten in den Eigenschaften führt dorthin. ShapePilot trägt beim Anlegen, Prüfen und Freigeben auch Änderung, Erstellt durch, Geprüft von, Genehmigt von und die drei Daten dazu selbst ein.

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

Ein Zeichnungskopf ist ein Shape mit Feldern, die sich aus den Eigenschaften der Zeichnung und der Seite füllen. Die Schablone **Rahmen und Zeichnungsköpfe** enthält drei:

- **Zeichnungskopf ISO 7200** – das Schriftfeld nach DIN EN ISO 7200, 180 mm breit, mit Abteilung, Technischer Referenz, Dokumentenart und -status, Erstellt durch, Genehmigt von, Titel, Untertitel, Eigentümer, Zeichnungsnummer, Änderung, Ausgabedatum, Sprache, Klassifizierung, Maßstab und Blatt,
- **Zeichnungskopf A3** – ein flacher Kopf für A3 quer, 295 × 15 mm, mit Revisionstabelle, Logo, Erstellt, Geprüft und Freigabe mit Datum, dreizeiligem Titel, Nummer, Datei, Klassifizierung und Blatt,
- **Zeichnungskopf A2–A0** – für die großen Formate, 295 × 45 mm, mit denselben Feldern wie der Kopf für A3, aber größerer Schrift und acht statt drei Revisionszeilen.

Brauchst du nur eine Kopf- und eine Fußzeile, nimm statt eines Zeichnungskopfs den Rahmen **Druckrand**.

### Was steht wo im Zeichnungskopf A3

{{head}}

| Nr. | Feld | Kommt aus |
|---|---|---|
| 1 | Revisionstabelle | die Versionen mit Haken im Fenster **Versionen**, von unten nach oben gefüllt |
| 2 | Logo | Eigenschaften › Logo, mittig über der Organisation; ohne Organisation im ganzen Feld |
| 3 | Text unter dem Logo | Organisation |
| 4 | Erstellt | Erstellt durch, mit eigenem Datum |
| 5 | Geprüft | Geprüft von, mit eigenem Datum |
| 6 | Freigabe | Genehmigt von, mit eigenem Datum |
| 7 | Titel | drei Zeilen: Projekt, Titel und Seitenname |
| 8 | Dok.-Nr. | Zeichnungsnummer |
| 9 | Datei | Dateiname |
| 10 | Klassifizierung | Klassifizierung |
| 11 | Blatt | Seitennummer der Seite |
| 12 | von | Seitenanzahl der Zeichnung |

Im **Zeichnungskopf A2–A0** steht dasselbe; Logo und Organisation sitzen dort über Erstellt, Geprüft und Freigabe.

### So geht's: Auswählen, was ein Feld zeigt

1. Fahre mit der Maus über ein Feld des Zeichnungskopfs. Rechts im Feld erscheint ein kleiner Pfeil. Bei sehr kleiner Darstellung zoomst du vorher näher heran.
2. Klicke auf den Pfeil und wähle in der Liste eine Eigenschaft, ein eigenes Feld, den Dateinamen, einen Wert der Seite, **Fester Text** oder **Leer**. Die Beschriftung des Felds ändert sich mit; bei **Leer** verschwindet sie.
3. Mit **Zeile hinzufügen** zeigt ein Feld mehrere Angaben untereinander, etwa Projekt, Titel und Seitenname.

Die Auswahl gilt für denselben Zeichnungskopf auf allen Seiten. Soll sie nur für die aktuelle Seite gelten, hakst du vorher **Nur auf dieser Seite** an. Der Pfeil erscheint nur auf dem Bildschirm und nicht in geschützten Zeichnungen oder in alten Versionen.

In der Revisionstabelle öffnet der Pfeil das Fenster **Versionen**. Dort wählst du mit Haken, welche Versionen die Tabelle zeigt. Eine Zeile gehört immer ganz zu einer Version: Nummer, Revisionstext, Datum und Name füllen sich gemeinsam und lassen sich im Kopf nicht einzeln ändern.

### Texte passen sich ein

Ist ein Text zu lang oder zu hoch für sein Feld, zeigt und druckt ShapePilot ihn so viel kleiner, dass er hineinpasst. Größer als eingestellt wird er nie. Das gilt für alle Texte in angedockten Zeichnungsköpfen, auch in eigenen.

### So geht's: Zeichnungskopf auf alle Seiten

1. Ziehe den Zeichnungskopf auf die Seite.
2. Er dockt sich an die Ecke unten rechts des Rahmens an. Die Ecke stellst du in **Objekteigenschaften › Verhalten › An Rahmenecke andocken** ein: aus, unten rechts, unten links, oben rechts oder oben links.
3. Wähle im Kontextmenü des Zeichnungskopfs **Kopf auf alle Seiten**. Alle anderen Seiten bekommen eine Kopie an derselben Ecke.

Ein angedockter Zeichnungskopf bleibt an seiner Ecke, wenn sich Format oder Ausrichtung der Seite ändern, und neue Seiten übernehmen ihn. Ist er zu breit für die Seite, etwa der Kopf für A3 auf A4, zeigt ShapePilot ihn samt seinen Texten so viel kleiner, dass er in den Rahmen passt. Auf größerem Papier hat er wieder seine eigene Größe. Auf A4 hoch werden die Texte des A3-Kopfs etwa ein Drittel kleiner; der Kopf nach ISO 7200 passt dort ohne Verkleinern.

### Eigene Zeichnungsköpfe

Ein eigener Zeichnungskopf ist ein gewöhnlicher Master mit Feldern (Kapitel 7):

1. Kopiere einen der mitgelieferten Zeichnungsköpfe in eine eigene Schablone (**In eigene Schablone kopieren und bearbeiten**, Kapitel 4) oder zeichne einen neuen.
2. Öffne ihn mit **Master bearbeiten** und ändere Linien, Texte und Felder. Felder für die Eigenschaften der Zeichnung findest du unter **Einfügen › Text › Feld… › Zeichnungseigenschaften**, die Revisionstabelle über die Funktion REVISION (Anhang B). Solche Felder bekommen den Auswahlpfeil von selbst.
3. Für das Logo fügst du mit **Einfügen › Grafik › Logo-Platzhalter** einen Platzhalter ein. Er zeigt das Logo der Zeichnung eingepasst und mittig; hat die Zeichnung kein Logo, bleibt er leer und wird nicht gedruckt. Liegt ein Text über seinem unteren Rand, rückt das Logo darüber.
4. Speichere den Master und die Schablone.

> **Für Visio-Umsteiger:** In Visio liegen Rahmen und Schriftfeld meist auf einer Hintergrundseite. In ShapePilot gehören sie zur Seite selbst und passen sich ihrem Format an. Beim Export nach Visio legt ShapePilot den Rahmen auf eine Hintergrundseite.
