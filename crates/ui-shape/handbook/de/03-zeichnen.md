# Zeichnen und Bearbeiten

## Die Werkzeuge

Was ein Klick auf die Seite bewirkt, hängt vom aktiven Werkzeug ab. Die Werkzeuge stehen im Menüband unter **Start › Werkzeuge** und **Start › Zeichnen**, im klassischen Menü in der Symbolleiste.

| Werkzeug | Taste | Wozu |
|---|---|---|
| Zeigertool | [Strg]+[1] | Shapes markieren, verschieben, in der Größe ändern, drehen |
| Text | [Strg]+[2] | Textfeld per Klick oder Aufziehen setzen |
| Verbinder | [Strg]+[3] | Verbinder zwischen Shapes ziehen (Kapitel 6) |
| Bleistift | [Strg]+[4] | Linien und Bögen je nach Mausbewegung |
| Freihand | [Strg]+[5] | freie, geglättete Kurve |
| Linie | [Strg]+[6] | gerade Linie |
| Bogen | [Strg]+[7] | Kreisbogen durch drei Punkte |
| Rechteck | [Strg]+[8] | Rechteck, mit [Umschalt] ein Quadrat |
| Ellipse | [Strg]+[9] | Ellipse, mit [Umschalt] ein Kreis |
| Polylinie | – | Linienzug Punkt für Punkt |
| Verbindungspunkt | [Strg]+[Umschalt]+[1] | Verbindungspunkte setzen und verschieben (Kapitel 6) |
| Zuschneiden | [Strg]+[Umschalt]+[2] | Bild zuschneiden |
| Stempel | [Strg]+[Umschalt]+[3] | ein Schablonen-Shape mit jedem Klick erneut setzen (Kapitel 4) |
| Textblock | [Strg]+[Umschalt]+[4] | Textblock eines Shapes verschieben und drehen (Kapitel 7) |
| Form bearbeiten | [Strg]+[Umschalt]+[5] | Eckpunkte verschieben, einfügen, löschen |
| Drehwerkzeug | – | um einen frei gewählten Punkt drehen |

[Esc] beendet jedes Werkzeug und schaltet zum Zeigertool zurück. Nach dem Zeichnen eines Shapes kehrt ShapePilot von sich aus zum Zeigertool zurück. Wer lieber mehrere Rechtecke hintereinander zeichnet, schaltet unter **Datei › Einstellungen… › Allgemein › Maus und Werkzeuge** die Option **Zeichenwerkzeug nach dem Zeichnen aktiv lassen (wie CAD)** ein.

## Formen zeichnen

### Rechteck und Ellipse

Ziehe mit gedrückter Maustaste von einer Ecke zur gegenüberliegenden. Mit gedrückter [Umschalt]-Taste entstehen ein Quadrat bzw. ein Kreis.

### Linie

Ziehe vom Anfangs- zum Endpunkt. Mit [Umschalt] rastet die Linie in 45°-Schritten ein, also waagerecht, senkrecht oder diagonal.

### Bogen

Klicke den Anfang, dann das Ende, dann einen Punkt, durch den der Bogen laufen soll.

### Polylinie

Jeder Klick setzt einen Punkt. Ein Doppelklick oder [Enter] beendet den Linienzug; ein Klick auf den ersten Punkt schließt ihn zu einer Fläche. Die [Rücktaste] nimmt den letzten Punkt zurück.

### Freihand und Bleistift

- **Freihand:** Zeichne mit gedrückter Maustaste; ShapePilot glättet die Kurve. Endet die Linie an ihrem Anfang, entsteht eine Fläche.
- **Bleistift:** Ziehst du gerade, entsteht eine Linie, ziehst du gebogen, ein Bogen. Setzt du am Ende der letzten Linie wieder an, zeichnest du daran weiter.

> **Für Visio-Umsteiger:** Bleistift, Freihand, Linie, Bogen, Rechteck und Ellipse verhalten sich wie die gleichnamigen Werkzeuge in Visio (**Start › Tools**). Neu ist die Polylinie für Linienzüge mit genau gesetzten Punkten.

## Markieren

Mit dem Zeigertool:

- **Klick** auf ein Shape markiert es; ein Klick auf eine leere Stelle hebt die Markierung auf.
- **[Umschalt]+Klick** oder **[Strg]+Klick** nimmt weitere Shapes dazu oder wieder heraus.
- **Aufziehen** eines Rechtecks auf leerer Fläche markiert alle Shapes, die ganz darin liegen.
- **[Strg]+[A]** markiert alle Shapes der Seite.

Markierte Shapes zeigen ihren Rahmen mit Griffen: acht Griffe bei Flächen, zwei Endgriffe bei Linien, oben einen runden Drehgriff. Welche Griffe ein Shape zeigt, lässt sich unter **Objekteigenschaften › Verhalten › Interaktionsstil** einstellen.

Steht die Maus über einem Shape mit einem Hilfetext (Objekteigenschaften › Spezial), erscheint dieser als Hinweis.

## Verschieben, kopieren, Größe ändern, drehen

### Verschieben

Ziehe das Shape mit der Maus. Die [Pfeiltasten] schieben markierte Shapes um einen Rasterschritt, mit [Umschalt] um ein Zehntel davon. Ortho ([F8]) hält Bewegungen waagerecht oder senkrecht.

### Kopieren

- **[Strg]+Ziehen** legt eine Kopie ab; am Mauszeiger erscheint ein Plus.
- **Duplizieren** ([Strg]+[D]) legt eine Kopie leicht versetzt daneben.
- **Kopieren** ([Strg]+[C]) und **Einfügen** ([Strg]+[V]) gehen auch zwischen verschiedenen ShapePilot-Fenstern. **Hier einfügen** im Kontextmenü setzt die Kopie dort ab, wo du rechts geklickt hast.
- **Einfügen** nimmt auch Text oder ein Bild aus anderen Programmen auf.

### Größe ändern

Ziehe an einem Griff. Mit [Umschalt] bleibt das Seitenverhältnis erhalten. Bei Bildern ist es umgekehrt: Sie behalten ihr Seitenverhältnis von selbst, mit [Umschalt] lassen sie sich frei verzerren.

### Drehen

- Ziehe den runden Drehgriff. Ohne Taste dreht das Shape stufenlos, mit [Umschalt] in festen Schritten (Vorgabe 15°, einstellbar unter **Datei › Einstellungen… › Zeichnen › Drehen**).
- **Shape › Drehen und Kippen** dreht um 90° nach rechts ([Strg]+[R]) oder links ([Strg]+[L]), um 180° oder mit **Drehen um Winkel…** um einen eingegebenen Winkel, etwa 37,5° – wahlweise um die Mitte der Auswahl oder um einen Punkt.
- Das **Drehwerkzeug** dreht um einen frei gewählten Punkt: Klick setzt den Drehpunkt, Ziehen dreht die Auswahl.
- **Horizontal spiegeln** ([Strg]+[H]) und **Vertikal spiegeln** ([Strg]+[J]) kippen das Shape.

Positive Winkel drehen in ShapePilot immer gegen den Uhrzeigersinn, wie in Visio und in der Mathematik.

### Löschen

[Entf] löscht die markierten Shapes. Geschützte Shapes (Objekteigenschaften › Schutz) bleiben stehen; die Statuszeile meldet das.

## Größe und Position genau eingeben

Das Fenster **Größe und Position** (**Ansicht › Fenster** oder Kontextmenü **Größe und Position…**) zeigt X, Y, Breite, Höhe und Winkel des markierten Shapes und nimmt Eingaben an.

- **Bezugspunkt:** Das kleine Bild mit neun Punkten legt fest, auf welchen Punkt des Shapes sich X und Y beziehen – eine Ecke, eine Kantenmitte oder die Mitte. Er bleibt auch beim Ändern der Größe stehen.
- **Rechnen in den Feldern:** Die Felder verstehen Einheiten und Rechnungen. „25 mm + 1 in“ ergibt 50,4 mm, „+10“ zählt 10 dazu, „`*1,1`“ vergrößert um 10 %, „/2“ halbiert.
- **Seitenverhältnis beibehalten:** Ändert sich die Breite, ändert sich die Höhe im gleichen Verhältnis.
- **Skalieren:** ändert Breite und Höhe um einen Prozentsatz; Linienstärke und Schrift bleiben. **Als Basisgröße übernehmen** macht die jetzige Größe zu 100 %.
- **Linien:** zeigen statt Breite und Höhe ihre **Länge** und den **Winkel zur x-Achse**. Wer lieber Anfangs- und Endpunkt eingibt, schaltet unter **Datei › Einstellungen… › Zeichnen › Größe & Position** auf X1/Y1/X2/Y2 um.
- **Textblock:** Lage und Größe des Textblocks innerhalb des Shapes.
- **Mehrere Shapes:** Sind mehrere markiert, stehen unterschiedliche Werte als „–“. Eine Eingabe gilt dann für alle.
- **Formeln:** Beginnt eine Eingabe mit „=“, wird sie eine Formel, zum Beispiel „`=Width*2`“ für die Höhe. Das kleine **fx** neben dem Feld zeigt eine vorhandene Formel und öffnet einen Formel-Editor (Kapitel 11).

> **Tipp:** Die Maßeinheit der Felder richtet sich nach der Seite (**Format › Seite einrichten › Einheiten**). Eine andere Einheit kannst du trotzdem jederzeit eintippen, sie wird umgerechnet.

## Zeichenhilfen

### Raster und Lineale

**Ansicht › Anzeigen** blendet Lineale und Raster ([F7]) ein und aus. **Datei › Einstellungen… › Zeichnung** stellt unter **Raster** und **Lineale** ein:

- **Raster:** variabel (passt sich dem Zoom an, wahlweise fein, normal oder grob) oder mit festem Abstand; als Linien oder Punkte; Farbe, Deckkraft und Hauptlinien.
- **Fangen am Raster:** wie angezeigt oder in einem festen Abstand, unabhängig von der Anzeige.
- **Lineale:** Unterteilung und Nullpunkt.

Den **Nullpunkt** der Lineale setzt du auch mit der Maus: [Strg]+Ziehen aus der Ecke oben links zwischen den Linealen. Ein Doppelklick dort setzt ihn zurück.

### Führungslinien und Führungskreuze

Ziehe aus einem Lineal auf die Seite: Es entsteht eine waagerechte oder senkrechte **Führungslinie**. Shapes fangen und kleben daran; verschiebst du die Führungslinie, gehen geklebte Shapes mit. Aus der Ecke zwischen den Linealen ziehst du ein **Führungskreuz**, also zwei Führungslinien auf einmal. Zum Löschen ziehst du die Linie zurück aus der Seite oder wählst im Kontextmenü **Führungslinie löschen**. Führungslinien werden nicht gedruckt.

### Konstruktionslinien

Konstruktionslinien sind unendlich lange Hilfslinien in beliebiger Richtung, wie im CAD. Sie stehen unter **Start › Konstruktionslinien**:

| Befehl | Eingabe |
|---|---|
| Konstruktionslinie (2 Punkte) | zwei Punkte |
| Punkt und Winkel | ein Punkt und ein Winkel |
| Waagerecht / Senkrecht | ein Punkt |
| Parallel im Abstand | eine Bezugslinie und ein Abstand; die Seite bestimmt der Mauszeiger |
| Winkelhalbierende | zwei Linien; die Halbierende liegt auf der Seite des Mauszeigers |

Punkte lassen sich anklicken (mit Fangen) oder eintippen: „100;50“ für einen Punkt in absoluten Koordinaten, „@10;0“ für einen Punkt relativ zum vorigen, „<45“ für eine Richtung in Grad. [Enter] übernimmt die Eingabe. Winkel zählen ab „nach rechts“ gegen den Uhrzeigersinn.

Konstruktionslinien verschiebst du durch Ziehen; ein Doppelklick öffnet ihre Eigenschaften (Durchgangspunkt und Winkel); [Entf] löscht sie. **Ansicht › Anzeigen › Konstruktionslinien** blendet alle aus, das Fenster **Linienliste** zeigt alle Führungs- und Konstruktionslinien der Seite zum Bearbeiten. Konstruktionslinien werden nicht gedruckt.

### Fangen und Kleben

**Fangen** lässt den Mauszeiger auf besonderen Punkten einrasten, **Kleben** verbindet Shapes und Verbinder dauerhaft mit dem Ziel, sodass sie mitgehen. Beides stellst du unter **Datei › Einstellungen… › Zeichnen › Fangen** ein; das Zahnrad in der Statusleiste führt direkt dorthin. Die wichtigsten Schalter stehen in der Statusleiste selbst:

- **Fangen** ([F3]) schaltet das Fangen insgesamt ein oder aus.
- **Fangen an:**
  - **Linealteilungen**, **Raster** ([F9]), **Führungslinien**, **Konstruktionslinien**
  - **Shape-Geometrie:** überall auf Kanten und Kurven, dazu ihre Mitten und die Mitte des Shapes
  - **Eckpunkte** und **Schnittpunkte** von Kanten und Linien
  - **Ausrichtungsrahmen:** Seiten und Ecken des Rechtecks um ein Shape; bei gedrehten Shapes ist es mitgedreht
  - **Shape-Griffe:** die acht Größengriffe, auch bei Shapes, die nicht markiert sind
  - **Verbindungspunkte**
  - **Shape-Erweiterungen:** Hilfslinien, die von Shapes ausgehen (nächster Abschnitt)
- **Kleben an:** Führungslinien und Verbindungspunkte, dazu für Verbinderenden Shape-Geometrie, Shape-Griffe und Eckpunkte (Kapitel 6). Lässt du ein Verbinderende auf der Fläche eines Shapes los, klebt es am ganzen Shape.
- **Fangstärke:** wie nah der Zeiger einem Punkt kommen muss, damit er einrastet.

Punkte gehen immer vor Kanten. Liegt an einer Kante eine Rasterlinie in der Nähe, rastet der Zeiger dort ein, wo sie die Kante kreuzt. Neben dem Zeiger steht, woran er gefangen ist, zum Beispiel „Kante“ oder „Mittelpunkt“, und die Koordinate in der Statusleiste wird rot.

### Shape-Erweiterungen

**Shape-Erweiterungen** sind gestrichelte Hilfslinien, die von Shapes in der Nähe des Mauszeigers ausgehen. Sie erscheinen nur, während du zeichnest oder etwas ziehst, und nur, wenn der Zeiger ihnen nahe kommt. Der Schalter steht in der Statusleiste; ein Rechtsklick darauf zeigt die einzelnen Arten:

| Art | Hilfslinie oder Punkt |
|---|---|
| Tangente an Kurven | dorthin, wo die gezeichnete Linie einen Kreis, eine Ellipse oder einen Bogen berührt; außerdem geradeaus über die Enden eines Bogens hinaus |
| Segment-Endpunkt, Segment-Mittelpunkt | Enden und Mitten von Linien und Kanten |
| Lineare Verlängerung | Linien und Kanten über ihr Ende hinaus |
| Verlängerung Ausrichtungsrahmen | die Seiten des Rechtecks um ein Shape |
| Mittelachsen | die beiden Achsen durch die Mitte eines Shapes |
| Waagerechte, Senkrechte Linie am Endpunkt | durch Enden und Ecken |
| Ellipsen-Mittelpunkt | Mitte von Ellipsen, Kreisen und Bögen |
| Isometrische Hilfslinien | vom Anfang der gezeichneten Linie in festen Winkeln |

Kommen sich zwei Hilfslinien nahe, rastet der Zeiger an ihrem Kreuzungspunkt ein. So setzt du zum Beispiel ein Shape genau unter das eine und neben das andere. Lineare Verlängerung und Mittelachsen sind von Anfang an gewählt; der Schalter selbst ist nach der Installation aus.

Die Winkel der isometrischen Hilfslinien stehen unter **Datei › Einstellungen… › Zeichnen › Fangen**: zu Beginn 30°, 90° und 150°, höchstens zehn.

### Ortho und Winkelfang

- **Ortho** ([F8]): Linien und Polylinien zeichnen, Linienenden ziehen und Shapes verschieben nur waagerecht oder senkrecht.
- **Winkelfang** ([F10]): dasselbe in festen Winkelschritten – 5°, 15°, 30°, 45° oder 90°; die Schrittweite wählst du per Rechtsklick auf den Schalter in der Statusleiste.

Sind beide an, gilt Ortho. Rastet der Mauszeiger an einem Punkt eines Shapes ein, geht das vor: So triffst du eine Ecke auch dann genau, wenn sie nicht auf gleicher Höhe liegt. Kanten und Hilfslinien ändern die Richtung dagegen nicht. Rechtecke, Ellipsen und Bögen ändern beide Schalter nicht. Die [Umschalt]-Taste wirkt unabhängig davon wie bisher.

## Ausrichten, Verteilen und Vervielfältigen

### Ausrichten und Verteilen

**Shape › Ausrichten und Verteilen › Ausrichten** richtet die markierten Shapes an ihrer linken, mittleren oder rechten Kante bzw. oben, in der Mitte oder unten aus. **Verteilen** setzt sie mit gleichen Abständen nebeneinander oder übereinander; dafür sind mindestens drei Shapes nötig.

### In Serie kopieren

**Start › Zwischenablage › In Serie kopieren…** legt Kopien der markierten Shapes an:

- **Raster:** Zeilen, Spalten und der Abstand von Kopie zu Kopie; die Zeilen gehen nach unten.
- **Kreis:** Anzahl (mit dem Original), Gesamtwinkel und Mittelpunkt, auf Wunsch mit mitgedrehten Kopien. Bei 360° verteilen sich die Kopien rundum.

### Reihe

**Shape › Ausrichten und Verteilen › Reihe…** kann mehr und zeigt das Ergebnis vorab auf der Seite:

- **Rechteckig:** Spalten × Zeilen mit Abständen, auch schräg (Winkel der Reihe).
- **Polar:** um einen Mittelpunkt, den du auf der Seite wählst; Anzahl, Gesamtwinkel oder Winkel zwischen zwei Objekten, Objekte mitdrehen.
- **Entlang Pfad:** entlang einer Linie, Kurve oder Form, die du anklickst; gleichmäßig verteilt oder in festem Abstand, auf Wunsch an der Kurve ausgerichtet.

Dabei wählst du, ob **Kopien der Auswahl** entstehen (vervielfältigen) oder ob die markierten Objekte selbst **nur angeordnet** werden.

> **Tipp:** **In Serie kopieren** ist der schnelle Weg für einfache Raster und Kreise. **Reihe…** orientiert sich an der Reihe in CAD-Programmen und kann mehr, etwa Kopien entlang einer Kurve.

## Formen verändern

### Form bearbeiten

**Shape › Operationen › Form bearbeiten** ([Strg]+[Umschalt]+[5]) zeigt die Eckpunkte eines Shapes. Punkte ziehst du mit der Maus; ein Rechtsklick auf eine Kante fügt einen Punkt ein, [Entf] löscht den rot markierten. Den markierten Punkt kannst du auch genau setzen: „X;Y“ für absolute Koordinaten oder „@dX;dY“ relativ zur bisherigen Lage. **Ecken runden…** rundet die Ecke am markierten Punkt ab. Ellipsen, Kreise und reine Texte haben keine einzelnen Punkte. Bei einer Gruppe klickst du zuerst das Mitglied an, dessen Punkte du bearbeiten willst.

### Ecken abrunden

**Format › Shape-Format › Ecken…** rundet alle Ecken der markierten Shapes mit einem Radius ab.

### Operationen

Die Operationen unter **Shape › Operationen** bilden aus mehreren Shapes neue Formen. In derselben Gruppe liegen die Werkzeuge, die einzelne Linien und Ecken bearbeiten (siehe „Linien und Ecken genau bearbeiten“). Das zuerst markierte Shape bestimmt das Format des Ergebnisses.

| Operation | Ergebnis |
|---|---|
| Vereinigen | eine Fläche aus allen markierten |
| Kombinieren | ein Shape; Überlappungen bleiben ausgespart (Löcher) |
| Fragmentieren | alle Teilflächen der Überlappungen als einzelne Shapes |
| Schnittmenge | nur die Fläche, die alle gemeinsam haben |
| Subtrahieren | das zuerst markierte minus alle übrigen |
| Verbinden | einzelne Linien zu einem Linienzug |
| **Zerschneiden** | Flächen entlang einer Linie in geschlossene Teile zerlegt, Linien an ihren Schnittpunkten in Stücke |
| Form schließen | ein offener Linienzug wird zur Fläche |

Linien, deren Enden weniger als 0,5 mm auseinanderliegen, gelten dabei als geschlossene Fläche.

### So geht's: Eine Fläche durchschneiden

1. Lege eine Linie oder eine Konstruktionslinie quer über das Shape.
2. Klicke die Linie an und mit [Umschalt] zusätzlich das Shape.
3. Wähle **Zerschneiden**. Aus dem Shape werden geschlossene Teile mit Füllung, Muster und Linie; ein Text bleibt beim größten Teil. Eine Konstruktionslinie bleibt stehen, eine normale Linie wird ebenfalls zerlegt.
4. Lösche den Teil, den du nicht brauchst.

Geht die Linie nicht ganz durch das Shape, bleibt es ganz. Gibt es keinen Schnittpunkt, ändert sich nichts, und die Statusleiste sagt es.

> **Für Visio-Umsteiger:** Die Operationen entsprechen den Shape-Vorgängen in Visio (Registerkarte **Entwicklertools**). „Zerschneiden“ heißt dort „Zuschneiden“; in ShapePilot ist „Zuschneiden“ das Werkzeug für Bilder. Statt „Offset“ nimmst du „Parallel versetzen“.

## Bemaßung

Maße zeigen die wirkliche Größe nach dem Maßstab der Seite. Sie hängen an den Shapes, an denen du sie gesetzt hast, und ändern sich mit ihnen.

Die Werkzeuge stehen unter **Extras › Bemaßung**.

### So geht's: Ein Maß setzen

1. Wähle **Extras › Bemaßung › Waagerecht/senkrecht**.
2. Klicke die beiden Punkte an. Sie rasten an Ecken, Mitten und Mittelpunkten der Shapes ein.
3. Klicke die Lage der Maßlinie an, oder tippe ihren Abstand in mm auf dem Blatt und drücke [Enter]. Er zählt vom näheren der beiden Punkte, auf der Seite des Mauszeigers.

Liegt die Maßlinie über oder unter den Punkten, wird waagerecht gemessen, links oder rechts daneben senkrecht. Das Werkzeug bleibt für das nächste Maß an; [Esc] beginnt von vorn, ein zweites [Esc] beendet es.

### Die Maßarten

| Maß | Klicks |
|---|---|
| **Waagerecht/senkrecht** | zwei Punkte, Lage der Maßlinie |
| **Ausgerichtet** | zwei Punkte, Lage der Maßlinie; gemessen wird der direkte Abstand |
| **Kettenmaß** | wie oben, danach je Klick ein weiteres Maß auf derselben Maßlinie |
| **Bezugsmaß** | wie oben, danach je Klick ein weiteres Maß vom ersten Punkt aus, Linie über Linie |
| **Winkel** | Scheitelpunkt, je ein Punkt auf den beiden Schenkeln, Lage des Bogens |
| Radius, Durchmesser | Kreis oder Bogen, Lage des Maßes |

### Maße ändern

- **Verschieben:** Ziehst du an einem Maß, wandert nur die Maßlinie; die gemessenen Punkte bleiben.
- **Shape ändern:** Verschiebst, drehst oder vergrößerst du ein Shape, geht das Maß mit. Löschst du es, bleibt das Maß stehen und zeigt auf dem Bildschirm eine orange, durchgestrichene Kette.
- **Texte:** Ein Doppelklick auf das Maß öffnet das Fenster **Bemaßung**. Dort gibst du einen Text davor oder danach ein, zum Beispiel „ca.“ (ein Leerzeichen dazwischen tippst du mit), oder einen **eigenen Wert**. Ein eigener Wert folgt der Zeichnung nicht mehr und trägt deshalb auf dem Bildschirm einen orangen Stift.
- **Zerlegen:** **Gruppierung aufheben** macht aus dem Maß einzelne Linien und Text.

### Aussehen

**Extras › Bemaßung › Maße einstellen…** legt Schrift, Farbe, Linienstärke, Enden (Pfeile oder Schrägstriche), Einheit, Nachkommastellen und Hilfslinien für alle Maße der Zeichnung fest. Vorgabe sind Millimeter ohne Nachkommastellen und gefüllte Pfeile. Mit **Eigenes Aussehen** weicht ein einzelnes Maß davon ab. Ob ein Komma oder ein Punkt steht, richtet sich nach der Zeichnungssprache.

Maße liegen auf der Ebene **Bemaßung**, die ShapePilot beim ersten Maß anlegt. So blendest du alle gemeinsam aus. Gedruckt und ins PDF übernommen werden sie wie andere Shapes; nach Visio und draw.io gehen sie als Linien und Text.

## Linien und Ecken genau bearbeiten

Unter **Shape › Operationen** liegen fünf Werkzeuge für genaues Arbeiten. Unter dem Mauszeiger siehst du vor dem Klick, was geschieht: Rot fällt weg, Blau kommt dazu. Jedes Werkzeug bleibt an, bis du [Esc] drückst; jeder Klick lässt sich einzeln rückgängig machen.

| Werkzeug | Klicks |
|---|---|
| **Parallel versetzen** | Linie oder Umriss, dann die Seite für die Kopie |
| **Stutzen** | das Stück, das weg soll |
| **Dehnen** | die Linie nahe dem Ende, das länger werden soll |
| **Abrunden** | eine Ecke, oder nacheinander zwei Linien |
| **Fasen** | eine Ecke, oder nacheinander zwei Linien |

Abstand, Radius und Länge tippst du oben in der Leiste ein, in wirklicher Größe nach dem Maßstab der Seite und in der Einheit der Bemaßung. Der Wert bleibt für die nächsten Klicks stehen.

### So geht's: Eine Linie stutzen

1. Wähle **Shape › Operationen › Stutzen**.
2. Zeige auf das Stück, das weg soll. Es wird rot, bis zur nächsten Kreuzung auf beiden Seiten.
3. Klicke. Mit gedrückter Umschalttaste dehnst du, statt zu stutzen.

Als Grenze gelten alle sichtbaren Shapes, auch in Gruppen, und sichtbare Konstruktionslinien. Verbinder und Maße zählen nicht. Ein gestutztes Rechteck oder ein gestutzter Kreis wird zur offenen Linie: Der Text fällt weg, die Füllung ist nicht mehr zu sehen. ShapePilot weist dich darauf hin.

### Abrunden und Fasen

Klickst du zwei Linien an, werden sie bis zur gemeinsamen Ecke gekürzt oder verlängert und zu einem Linienzug verbunden. Es bleibt jeweils die Seite, die du anklickst.

Der Bogen oder die Schräge gehört zur Ecke. Klickst du sie mit einem anderen Wert noch einmal an, ändert sie sich; mit 0 wird die Ecke wieder spitz. Beim Vergrößern des Shapes bleibt der Radius gleich. Ein Rechteck wird dabei zum Vieleck, behält aber Text, Füllung und Shape-Daten.

Beim Fasen gilt eine Länge für beide Seiten, an rechten Winkeln ergibt das 45°. Für ungleiche Seiten gibst du zwei Längen ein, zum Beispiel „5; 10“. Die erste gilt für die zuerst angeklickte Linie.

### Was nicht geändert wird

Gesperrte Shapes und Ebenen, Verbinder, Maße sowie Shapes, deren Größe oder Lage aus einer Formel kommt, bleiben unberührt. Shapes in einer Gruppe bearbeitest du, wenn du die Gruppe vorher öffnest (Kapitel 5).

> **Stutzen oder Zerschneiden?** „Stutzen“ entfernt das Stück, das du anklickst. „Zerschneiden“ arbeitet auf der ganzen Auswahl und behält alles: Es zerlegt Flächen entlang einer Linie in geschlossene Teile und Linien an allen Schnittpunkten in Einzelstücke.

## Befehlszeile

In der Befehlszeile rufst du Befehle beim Namen auf und tippst Punkte und Längen ein, wie in einem CAD-Programm. Sie liegt über der Statusleiste und ist anfangs aus. Einschalten lässt sie sich mit **Extras › CAD › Befehlszeile**; {k:cmdline.focus} blendet sie ein und setzt den Textcursor hinein. Solange du nicht in der Zeile stehst, wirkt die Tastatur wie sonst auch.

### So geht's: Einen Linienzug mit genauen Maßen zeichnen

1. Klicke in die Befehlszeile und tippe `L`. Darüber erscheinen Vorschläge mit Kurzform und Erklärung; [Pfeil oben] und [Pfeil unten] wählen aus, [Tab] schreibt den Namen aus.
2. Drücke [Enter]. Die Zeile fragt nach dem ersten Punkt. Klicke auf das Blatt oder tippe `100;50` und [Enter].
3. Zeige mit der Maus nach rechts, tippe `500` und [Enter]: Die Linie wird 500 lang.
4. Tippe `@0;300` und [Enter] für eine Linie senkrecht nach oben.
5. [Enter] in der leeren Zeile beendet den Befehl, `S` schließt die Linien zum Anfang.

### Punkte und Längen

| Eingabe | Bedeutung |
|---|---|
| `100;50` | fester Punkt, gemessen vom Nullpunkt der Lineale |
| `@10;0` | 10 rechts vom vorigen Punkt; nach links und unten mit Minus |
| `@50<45` | 50 vom vorigen Punkt in Richtung 45° |
| `50<45` | 50 vom Nullpunkt in Richtung 45° |
| `500` | Länge in Richtung der Maus |
| `<45` | legt nur die Richtung fest; danach die Länge tippen oder klicken |
| `1,2 m` | andere Einheit: mm, cm, m oder Zoll |

Das Komma ist das Dezimalzeichen, zwischen X und Y steht ein Strichpunkt. Alle Werte gelten in wirklicher Größe nach dem Maßstab und in der Einheit der Seite. Nur der Abstand einer Maßlinie zählt in mm auf dem Blatt. Winkel zählen von „nach rechts“ gegen den Uhrzeigersinn. Ortho ([F8]) und Winkelfang ([F10]) wirken auch hier, das Fangen an Punkten eines Shapes geht vor.

### Bedienung

- **Auswahl in eckigen Klammern:** Bei „[Schließen/Zurück]“ genügt der Anfangsbuchstabe, oder du klickst das Wort an.
- **[Enter] in der leeren Zeile** beendet den laufenden Befehl. Läuft keiner, wiederholt es den letzten.
- **[Esc]** bricht den Befehl ab. Schon gezeichnete Linien bleiben, ein angefangener Linienzug fällt weg.
- **[Pfeil oben]** in der leeren Zeile holt frühere Eingaben zurück.
- **Markierte Shapes:** Verschieben, Kopieren, Drehen, Spiegeln, Skalieren und Löschen gelten für das, was markiert ist. Ist nichts markiert, fragt die Zeile danach: Shapes auf dem Blatt markieren, dann [Enter].
- **Meldungen:** Der kleine Pfeil rechts zeigt die letzten Eingaben und Meldungen über der Zeile.

### Die Befehle

Es gelten immer deutsche und englische Namen, groß oder klein geschrieben. Bedeutet eine Kurzform in beiden Sprachen etwas anderes, gilt die Sprache der Oberfläche.

| Name | Kurz | Englisch | Zweck |
|---|---|---|---|
| `LINIE` | `L` | `LINE, L` | Linien Punkt für Punkt, jede ein eigenes Shape |
| `PLINIE` | `PL` | `PLINE, PL` | ein Linienzug als ein Shape |
| `RECHTECK` | `RE` | `RECTANG, REC` | zwei gegenüberliegende Ecken |
| `KREIS` | `K` | `CIRCLE, C` | Mittelpunkt, dann Radius oder Durchmesser |
| `BOGEN` | `B` | `ARC, A` | Anfangspunkt, ein Punkt auf dem Bogen, Endpunkt |
| `ELLIPSE` | `EL` | `ELLIPSE, EL` | Mittelpunkt, Ende einer Achse, halbe Länge der anderen |
| `TEXT` | `T` | `TEXT, T` | Mitte des Textes, dann schreibst du auf dem Blatt |
| `VERSCHIEBEN` | `S` | `MOVE, M` | Basispunkt und Zielpunkt |
| `KOPIEREN` | `KO` | `COPY, CO` | Basispunkt, dann beliebig viele Zielpunkte |
| `DREHEN` | `DH` | `ROTATE, RO` | Drehpunkt und Winkel, auf Wunsch als Kopie |
| `SPIEGELN` | `SP` | `MIRROR, MI` | zwei Punkte der Spiegelachse, Original behalten oder löschen |
| `SKALIEREN` | `V` | `SCALE, SC` | Basispunkt und Faktor; mit „Bezug“ aus alter und neuer Länge |
| `LÖSCHEN` | `LÖ` | `ERASE, E` | die markierten Shapes |
| `VERSETZEN` | `VS` | `OFFSET, O` | parallele Kopie in einem Abstand |
| `STUTZEN` | `SU` | `TRIM, TR` | ein Stück bis zur nächsten Kreuzung entfernen |
| `DEHNEN` | `DE` | `EXTEND, EX` | ein Ende bis zum nächsten Shape verlängern |
| `ABRUNDEN` | `AB` | `FILLET, F` | eine Ecke mit Radius |
| `FASEN` | `FA` | `CHAMFER, CHA` | eine Ecke abschrägen |
| `VERBINDEN` | `VB` | `JOIN, J` | markierte Linien zu einem Linienzug |
| `BEMASSUNG` | `BEM` | `DIMLINEAR, DIM` | Maß waagerecht oder senkrecht |
| `BEMAUSGERICHTET` | `BAU` | `DIMALIGNED, DAL` | Maß entlang zweier Punkte |
| `BEMWINKEL` | `BWI` | `DIMANGULAR, DAN` | Winkelmaß |
| `BEMRADIUS` | `BRA` | `DIMRADIUS, DRA` | Radius |
| `BEMDURCHMESSER` | `BDU` | `DIMDIAMETER, DDI` | Durchmesser |
| `BEMWEITER` | `BWE` | `DIMCONTINUE, DCO` | Kettenmaß |
| `BEMBASISLINIE` | `BBA` | `DIMBASELINE, DBA` | Bezugsmaß |
| `KONSTRUKTIONSLINIE` | `KL` | `XLINE, XL` | endlose Linie durch zwei Punkte |
| `REIHE` | `RH` | `ARRAY, AR` | öffnet das Fenster für Reihen |
| `GRUPPE` | `G` | `GROUP, G` | gruppiert die markierten Shapes |
| `ZOOM` | `Z` | `ZOOM, Z` | Prozentwert, ganze Seite, Breite oder Fenster |
| `ZURÜCK` | `ZU` | `UNDO, U` | nimmt den letzten Schritt zurück |
| `WIEDERHOLEN` | `WI` | `REDO` | stellt ihn wieder her |

Auch jeder andere ShapePilot-Befehl startet über seinen Namen, zum Beispiel `Seite einrichten` oder `Raster`. Er tut dann dasselbe wie sein Knopf im Menüband.

## Format übertragen

**Start › Zwischenablage › Format übertragen** übernimmt Linie, Füllung und Text des markierten Shapes; ein Klick auf ein anderes Shape überträgt das Format, weitere Klicks auf weitere Shapes ebenso. [Esc] beendet.

## Bilder

**Einfügen › Grafik › Bild…** fügt ein Bild ein (PNG, JPEG, GIF, BMP, WebP oder TIFF). Bilder behalten beim Ziehen an den Ecken ihr Seitenverhältnis; mit [Umschalt] lassen sie sich verzerren.

**Zuschneiden** ([Strg]+[Umschalt]+[2]) blendet Teile eines Bildes aus: Die Griffe verschieben die Ränder, [Enter] übernimmt, [Esc] bricht ab. **Zuschnitt zurücksetzen** und **Originalgröße** stehen in den Objekteigenschaften unter **Bild**.

Vektorgrafiken im Format EMF oder WMF, wie sie aus Visio-Zeichnungen kommen, zeigt ShapePilot als Zeichnung aus Linien, Flächen und Text – auf dem Bildschirm, im Druck und im PDF. Was ShapePilot darin nicht versteht, wird weggelassen; am Bild steht dann auf dem Bildschirm der Hinweis „teilweise dargestellt“.

## CAD-Zeichnungen einfügen

ShapePilot liest DXF- und DWG-Dateien, wie sie AutoCAD und viele andere CAD-Programme schreiben. Den umgekehrten Weg beschreibt Kapitel 14.

### So geht's: Eine DXF- oder DWG-Datei einfügen

1. Wähle **Einfügen › Grafik › CAD-Zeichnung…** und dann die Datei, oder ziehe die Datei auf das Blatt.
2. Ein Fenster zeigt die Zeichnung auf deinem Blatt. Stelle Maßstab, Art und Ebenen ein; die Vorschau geht mit.
3. Klicke auf **Einfügen**. Die Zeichnung liegt in der Mitte des Blattes, beim Ziehen dort, wo du losgelassen hast, und ist markiert.

### Was du einstellen kannst

| Einstellung | Bedeutung |
|---|---|
| **Inhalt** | der Modellbereich oder eines der Layouts der Datei |
| **bearbeitbare Shapes** | Linien, Bögen, Texte und Flächen werden einzelne Shapes, auf Wunsch alle in einer Gruppe |
| **festes Bild** | ein einziges Shape, scharf in jeder Größe und im Druck; besser bei sehr großen Zeichnungen |
| **Eine Einheit der Datei ist** | erscheint, damit du prüfen kannst, ob die Datei in mm, cm oder m gezeichnet ist |
| **Maßstab** | der Maßstab der Seite, auf das Blatt eingepasst oder ein eigener |
| **alles schwarz** | alle Farben werden schwarz; sonst wird nur Weiß zu Schwarz |
| **Ebenen** | nur die angehakten kommen mit; in der Datei ausgeblendete sind anfangs abgewählt |

Ab 5000 Objekten empfiehlt das Fenster das feste Bild, weil ShapePilot damit schneller bleibt.

### Was aus der CAD-Zeichnung wird

- **Ebenen** werden Ebenen gleichen Namens. Gibt es eine solche schon, kommen die Shapes dorthin.
- **Blöcke** werden Gruppen mit dem Namen des Blocks, ihre **Attribute** Shape-Daten.
- **Maße** werden ShapePilot-Maße, wenn die Zeichnung im Maßstab der Seite eingefügt wird und ShapePilot die Maßart kennt. Treffen ihre Punkte Ecken, Mitten oder Mittelpunkte der eingefügten Shapes, hängen sie daran und gehen mit. Alle anderen werden Linien und Text. Von Hand eingetragene Maßzahlen bleiben erhalten.
- **Endlose Linien** werden Konstruktionslinien der Seite.

3D-Körper, Bilder, die nur neben der CAD-Datei liegen, und Verweise auf andere Zeichnungen fehlen. Eine Meldung nach dem Einfügen nennt, was ausgelassen wurde. Fehlt eine CAD-Schrift auf deinem Rechner, sehen Texte etwas anders aus.

> **Gut zu wissen:** Die Datei bleibt nicht verknüpft. Ändert sie sich später, fügst du sie neu ein. [Strg]+[Z] nimmt die Shapes zurück; neu angelegte Ebenen und Konstruktionslinien bleiben stehen.
