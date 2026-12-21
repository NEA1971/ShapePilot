# Gruppen

Eine Gruppe fasst mehrere Shapes zu einem zusammen. Sie lässt sich verschieben, drehen, in der Größe ändern und kopieren wie ein einzelnes Shape, und ihre Mitglieder bleiben dabei in ihrer Lage zueinander. Gruppen können selbst wieder Gruppen enthalten. Viele Master in den Schablonen sind Gruppen, etwa ein Server aus Gehäuse, Laufwerken und Beschriftung.

## Gruppieren und Gruppierung aufheben

- **Shape › Gruppieren › Gruppieren** ([Strg]+[G]) fasst die markierten Shapes zu einer Gruppe zusammen.
- **Gruppierung aufheben** ([Strg]+[U]) löst die markierte Gruppe wieder in ihre Mitglieder auf.
- **Zu Gruppe hinzufügen** nimmt markierte Shapes in eine Gruppe auf. Markiere dafür die Gruppe und die Shapes, die dazukommen sollen.
- **Aus Gruppe entfernen** nimmt markierte Mitglieder aus ihrer Gruppe heraus. Bleibt nur ein Mitglied übrig, löst sich die Gruppe von selbst auf.

## Mitglieder auswählen

Wie ein Klick auf eine Gruppe wirkt, legt ihr Verhalten fest (**Objekteigenschaften › Verhalten › Gruppe**):

| Einstellung | Erster Klick | Zweiter Klick |
|---|---|---|
| Gruppe zuerst auswählen (Standard) | die Gruppe | das Mitglied unter dem Mauszeiger; jeder weitere Klick geht eine Ebene tiefer |
| Mitglieder zuerst auswählen | das Mitglied | – |
| Nur die Gruppe auswählen | die Gruppe | die Gruppe |

Ist ein Mitglied ausgewählt, ist die Gruppe gestrichelt umrahmt, das Mitglied zeigt seine eigenen Griffe. Es lässt sich verschieben, in der Größe ändern, drehen, formatieren, beschriften und löschen; mit [Umschalt] oder [Strg] nimmst du weitere Mitglieder derselben Gruppe dazu. Der Rahmen der Gruppe passt sich danach den Mitgliedern an.

Mit **Text der Gruppe bearbeitbar** legst du fest, ob ein Doppelklick auf die Gruppe deren eigenen Text öffnet.

> **Für Visio-Umsteiger:** Die Einstellungen entsprechen dem Gruppenverhalten im Visio-Dialog **Verhalten**. Sie werden mit Visio-Zeichnungen ausgetauscht.

## Gruppe öffnen

Bei Gruppen mit vielen oder kleinen Mitgliedern ist das Auswählen per Klick mühsam. **Shape › Gruppieren › Gruppe öffnen** öffnet die markierte Gruppe an Ort und Stelle:

- Der Rest der Seite wird blass und lässt sich nicht anklicken.
- Alle Mitglieder lassen sich einzeln markieren und bearbeiten, auch durch Aufziehen eines Rechtecks.
- Neu gezeichnete oder eingefügte Shapes kommen in die Gruppe.
- [Esc], ein Klick daneben oder **Gruppe schließen** schließt die Gruppe wieder; ihr Rahmen passt sich den Mitgliedern an.

Gruppe öffnen steht auch im Kontextmenü. Soll ein Doppelklick die Gruppe öffnen, stellst du das in **Objekteigenschaften › Doppelklick** ein (Kapitel 7).

> **Tipp:** Willst du in einer Gruppe nur einen Text ändern, genügt meist ein Klick auf die Gruppe, ein zweiter auf das Mitglied und [F2].

## Interaktionsstil

Unter **Objekteigenschaften › Verhalten › Interaktionsstil** legst du fest, welche Griffe ein Shape oder eine Gruppe zeigt:

- **nach Art des Shapes** (Standard): Linien zwei Endgriffe, Flächen acht Griffe.
- **Linie:** zwei Endgriffe; die Gruppe verhält sich wie eine Linie, etwa für Pfeile aus mehreren Teilen.
- **Kasten:** acht Griffe am Rahmen.

Ohne Haken bei **Markierungsgriffe anzeigen** zeigt das Shape keine Griffe, etwa wenn es nicht in der Größe geändert werden soll.
