# Versionen, Prüfung und Freigabe

Wozu Versionen, Prüfung und Freigabe gut sind und wie ein Ablauf aussieht, erklärt Kapitel 16. Dieses Kapitel beschreibt das Versionsfenster im Einzelnen.

ShapePilot hält ältere Stände einer Zeichnung als **Versionen** in der Zeichnungsdatei fest. Eine Version kann geprüft und freigegeben werden; wer das wann getan hat, steht bei der Version. So lässt sich nachweisen, welcher Stand von wem erstellt, geprüft und freigegeben wurde – etwa für Projekte nach CENELEC.

Versionen gibt es nur in Zeichnungen, nicht in Vorlagen und Schablonen. Beim Export (PDF, Visio, draw.io) geht immer nur der aktuelle Stand mit.

## Das Fenster Versionen

**Datei › Versionen…** öffnet das Fenster. Oben steht die neueste Version und ob die Zeichnung seitdem geändert wurde. Darunter die Liste, die neueste oben:

| Spalte | Inhalt |
|---|---|
| Version | die Nummer; Freigaben fett |
| Angelegt | wer die Version angelegt hat und wann |
| Kommentar | die Kommentare zu Anlegen, Prüfen und Freigeben |
| Geprüft | wer geprüft hat und wann |
| Freigegeben | wer freigegeben hat und wann |
| Unterschrift | **gültig**, **ungültig** oder **ohne** (siehe unten) |
| Hinweise | z. B. „Prüfer ist Autor“ |

Das Fenster kann offen bleiben, während du weiterzeichnest.

## Nummern

- Eine neue Zeichnung beginnt mit **0.1**. Jede weitere Version zählt hinter dem Punkt: 0.2, 0.3 …
- Vor der ersten Freigabe tragen die Nummern den Zusatz **Entwurf** (in englischen Zeichnungen **draft**), etwa „0.3 Entwurf“.
- Eine **Freigabe** bekommt die nächste ganze Zahl: 1.0. Danach geht es mit 1.1, 1.2 … weiter, die nächste Freigabe wird 2.0.
- Eine einmal vergebene Nummer kommt nie wieder vor, auch wenn die Version gelöscht wird.

Das Feld **Änderung** der Zeichnungseigenschaften (die Revision) zeigt immer die neueste Nummer; Zeichnungsköpfe mit diesem Feld sind damit von selbst aktuell (siehe „So geht's: Versionsangaben im Zeichnungskopf“).

## Version anlegen

1. Einen **Kommentar** schreiben, was sich geändert hat (empfohlen).
2. **in die Revisionsliste** anhaken, wenn die Version eine Zeile in der Revisionsliste bekommen soll (für Entwürfe sonst aus).
3. **Version anlegen** klicken.

ShapePilot speichert die Zeichnung und hält den Stand als neue Version fest. Hast du einen persönlichen Schlüssel oder steckt unter Windows ein Firmenausweis, fragt ShapePilot, womit du unterschreibst (Kapitel 18), und unterschreibt die Version; mit **Ohne Unterschrift** entsteht sie unsigniert. Eine Zeichnung ohne Dateinamen wird vorher unter einem Namen gespeichert. Ist das Feld **Autor** der Zeichnung leer, trägt ShapePilot deinen Namen ein.

> **Tipp:** Unveränderte Seiten und Bilder liegen nur einmal in der Datei, auch wenn viele Versionen sie enthalten. Die Datei wächst also vor allem um das, was sich geändert hat.

## Prüfen

**Prüfen** markiert die neueste Version als geprüft – mit deinem Namen, dem Zeitpunkt und dem Kommentar – und unterschreibt sie – mit deinem persönlichen Schlüssel (ShapePilot fragt nach dessen Kennwort) oder unter Windows mit deinem Firmenausweis (die Software des Ausweises fragt nach der PIN). Ohne Schlüssel oder Ausweis geht Prüfen nicht. Das Feld **Geprüft** der Zeichnung bekommt deinen Namen. Geprüft werden kann nur die neueste Version und nur einmal.

## Freigeben

**Freigeben** gibt die geprüfte neueste Version frei. Das geht nur, wenn

- die neueste Version geprüft ist und
- die Zeichnung seit dieser Version nicht geändert wurde.

Wurde nach der Prüfung noch etwas geändert, legst du eine neue Version an und lässt sie prüfen. Auch Freigeben braucht den persönlichen Schlüssel oder den Firmenausweis und unterschreibt die Freigabe. Die Freigabe wird eine eigene Version mit der nächsten ganzen Nummer; sie enthält genau den geprüften Stand. Das Feld **Freigabe** der Zeichnung bekommt deinen Namen, und – solange **in die Revisionsliste** neben **Freigeben** angehakt ist – die Revisionsliste eine Zeile mit Nummer, Kommentar, Datum und Name.

## Zurückweisen

Passt eine Version nicht, gibst du sie mit **Zurückweisen** zurück, statt sie zu prüfen oder freizugeben:

- **Vor der Prüfung** weist der Prüfer zurück: die Version hat Fehler.
- **Nach der Prüfung** weist der Freigeber zurück: er verweigert die Freigabe.

Zurückweisen braucht eine **Begründung** im Kommentarfeld – ohne Kommentar fragt ShapePilot gar nicht erst nach Kennwort oder PIN. Es wird wie das Prüfen mit Schlüssel oder Ausweis unterschrieben. Die Rollenprüfung gilt auch hier: Der Autor weist seine eigene Version nicht zurück, der Prüfer verweigert nicht selbst die Freigabe.

Eine Zurückweisung ist für diese Version **endgültig**: Sie lässt sich danach weder prüfen noch freigeben. Im Versionsfenster steht rot „zurückgewiesen: Name, Zeitpunkt“ – vor der Prüfung in der Spalte **Geprüft**, danach in der Spalte **Freigegeben** –, die Begründung steht in der Spalte **Kommentar**. In den Zeichnungskopf und die Revisionsliste kommt nichts. Der Autor ändert die Zeichnung, legt eine neue Version an, und der Ablauf beginnt von vorn.

## Wer was getan hat

Wer prüft und freigibt, steht mit dem Namen seines **persönlichen Schlüssels** bzw. dem Namen aus dem Zertifikat seines **Firmenausweises** bei der Version (Kapitel 18). ShapePilot erkennt die Personen am Schlüssel und am Namen, nicht am Anmeldenamen des Rechners; der Anmeldename wird zusätzlich festgehalten. Beim Namen zählen die Wörter, nicht ihre Reihenfolge: „Kiesel Dieter“ auf dem Ausweis und „Dieter Kiesel“ beim persönlichen Schlüssel sind dieselbe Person, ebenso zwei Ausweise derselben Person (etwa ein Ausweis und ein virtueller Ausweis). Unten im Versionsfenster steht, unter welchem Namen und mit welchem Schlüssel du gerade arbeitest.

### Rollenprüfung

Solange die **Rollenprüfung** an ist (Vorgabe), lässt ShapePilot nicht zu, dass

- der Autor einer Version sie auch prüft, oder
- der Prüfer sie auch freigibt.

Für kleine Projekte ohne zweite Person lässt sie sich unter **Datei › Schützen…** abschalten (mit dem Kennwort zum Schützen, wenn eins gesetzt ist). Dann vermerkt ShapePilot gleiche Personen nur in der Spalte **Hinweise**. Jedes Ab- und Einschalten steht mit Name und Zeitpunkt unten im Versionsfenster.

### Unterschriften

Eine Unterschrift deckt den Inhalt der Version und alles ab, was bei der Unterschrift steht (Name, Zeitpunkt, Kommentar). Die Spalte **Unterschrift** zeigt:

| Anzeige | Bedeutung |
|---|---|
| gültig | alle Unterschriften der Version passen zum Inhalt |
| ungültig | Inhalt oder Angaben wurden nach der Unterschrift verändert – etwa von Hand außerhalb von ShapePilot |
| ohne | die Version ist nicht unterschrieben (z. B. aus der Zeit vor Version 1.19) |

Ist eine der Unterschriften mit einem Firmenausweis gemacht, steht **(Ausweis)** dahinter.

Passt beim Öffnen einer Zeichnung eine Unterschrift nicht mehr, warnt ShapePilot und nennt die Versionen.

### Details der Unterschriften

**Details…** (oder ein Doppelklick auf die Unterschrift) öffnet für die gewählte Version ein Fenster, wie es auch PDF-Programme bieten. Für jede Unterschrift (erstellt, geprüft, freigegeben) steht dort:

- Unterzeichner, Zeitpunkt und Anmeldename,
- das Prüfergebnis: gültig, wenn die Zeichnung seitdem unverändert ist,
- beim Firmenausweis das Zertifikat: ausgestellt für, Aussteller, Seriennummer, Gültigkeit, ob es beim Unterschreiben gültig war, ob es inzwischen abgelaufen ist, und – unter Windows – ob der Aussteller vertrauenswürdig ist,
- beim persönlichen Schlüssel dessen Fingerabdruck.

Ein inzwischen abgelaufenes Zertifikat macht die Unterschrift nicht ungültig, wenn es beim Unterschreiben gültig war. Ob ein Zertifikat gesperrt wurde, fragt ShapePilot nicht online ab.

## Ansehen, wiederherstellen, löschen

Wer Zeichnungen nur prüfen und freigeben soll, braucht dafür nicht das ganze Programm: Kapitel 19 beschreibt den ShapePilot Viewer.

Für die in der Liste gewählte Version:

- **Ansehen** öffnet sie in einem eigenen Fenster, das nur zum Ansehen da ist (siehe „Die Ansicht einer Version“). Die Zeichnung selbst bleibt unberührt.
- **Wiederherstellen** macht die Version wieder zur neuesten, so wie es auch SharePoint macht: Der jetzige Stand wird vorher selbst eine Version (wenn er sich von der neuesten unterscheidet), dann kommt der alte Stand als neue Version mit der nächsten Nummer zurück. Die Revisionsliste bleibt, wie sie ist.
- **Löschen** entfernt die Version. Freigaben lassen sich nicht löschen.
- **Ältere Entwürfe löschen** entfernt alle Entwürfe vor der gewählten Version; Freigaben bleiben.

Vor Wiederherstellen und Löschen fragt ShapePilot nach.

## Die Ansicht einer Version

Eine mit **Ansehen** geöffnete Version erscheint in einem eigenen Fenster, das nur zum Ansehen da ist. Ein **oranger Rahmen** um das ganze Fenster und das orange Band oben zeigen das an. Das Band nennt die Zeichnung und die Version und darunter, wer sie erstellt, geprüft und freigegeben hat und wann – jeweils mit dem Stand der Unterschrift: **unterschrieben**, **unterschrieben (Ausweis)**, **Unterschrift ungültig** oder **ohne Unterschrift**.

Statt Ribbon, Menüs und Seitenleisten gibt es nur eine schmale Leiste:

| Schaltfläche | Was sie tut |
|---|---|
| Vergrößern, Verkleinern, Ganze Seite, Seitenbreite | die Ansicht ändern |
| Drucken… | die Version drucken |
| Als PDF, Visio- oder draw.io-Zeichnung exportieren… | die Version als Datei ausgeben |
| Speichern unter… | die Version als eigene ShapePilot-Datei ablegen (ohne Versionsverlauf); das Fenster bleibt danach eine Ansicht |
| Schließen | das Fenster schließen |

Unten bleiben die Seitenreiter zum Blättern und die Zoomanzeige. Mit gedrückter linker Maustaste verschiebst du die Ansicht, mit dem Mausrad zoomst du. Ein Klick auf ein Shape umrahmt es orange und zeigt rechts seinen Namen, Text und seine **Shape-Daten** – nur zum Lesen. Ändern, Verschieben, Löschen oder Zeichnen geht in diesem Fenster nicht.

## So geht's: Versionsangaben im Zeichnungskopf

Die Versionsangaben kommen über die **Eigenschaften der Zeichnung** (Kapitel 10) in den Zeichnungskopf. ShapePilot füllt diese Eigenschaften selbst:

| Wann | Eigenschaft | Was eingetragen wird |
|---|---|---|
| Version anlegen | Änderung | die neue Nummer, z. B. „0.2 Entwurf“ |
| Version anlegen | Erstellt durch | dein Name – nur wenn das Feld noch leer ist |
| Prüfen | Geprüft von | der Name des Prüfers |
| Freigeben | Änderung | die Nummer der Freigabe, z. B. „1.0“ |
| Freigeben | Genehmigt von | der Name des Freigebers |
| mit Haken **in die Revisionsliste** | Revisionsliste | eine Zeile mit Nummer, Kommentar, Datum und Name |

Der Haken **in die Revisionsliste** ist beim Freigeben vorgegeben, beim Anlegen eines Entwurfs nicht. So steht in der Revisionstabelle üblicherweise nur jede Freigabe, im Feld **Änderung** aber immer der neueste Stand.

Damit diese Angaben auf der Zeichnung erscheinen, gibt es drei Wege:

1. **Mitgelieferter Zeichnungskopf:** Die Köpfe der Schablone **Rahmen und Zeichnungsköpfe** (Kapitel 10) zeigen Erstellt durch, Änderung und – beim Kopf nach ISO 7200 – Genehmigt von schon an. Ziehe den Kopf auf die Seite, fertig.
2. **Eigener Zeichnungskopf:** Füge in einen eigenen Kopf mit **Einfügen › Text › Feld… › Zeichnungseigenschaften** die Felder **Änderung**, **Erstellt durch**, **Geprüft von** und **Genehmigt von** ein. Die Revisionstabelle zeigt die Funktion REVISION (Anhang B) mit der Zahl der Zeilen, die du ihr angibst; ob die neueste oben oder unten steht, stellst du in **Datei › Eigenschaften… › Revisionsliste** ein.
3. **Kopf- oder Fußzeile des Rahmens:** Dort setzt du die Platzhalter {revision} (Änderung), {author} (Erstellt durch), {checker} (Geprüft von) und {approved} (Genehmigt von) ein, etwa „Rev. {revision} · erstellt {author} · geprüft {checker} · freigegeben {approved}“.

Ein Beispiel mit einem Kopf, der Änderung, Erstellt durch, Geprüft von, Genehmigt von und eine Revisionstabelle zeigt:

| Nach … | Änderung | Erstellt durch | Geprüft von | Genehmigt von | Revisionstabelle |
|---|---|---|---|---|---|
| Version anlegen (Anna) | 0.1 Entwurf | Anna | – | – | leer |
| Prüfen (Bert) | 0.1 Entwurf | Anna | Bert | – | leer |
| Freigeben (Carl) | 1.0 | Anna | Bert | Carl | 1.0 – Kommentar – Datum – Carl |
| Version anlegen (Anna) | 1.1 | Anna | Bert | Carl | wie vorher |

Nach der Freigabe stehen bei Geprüft von und Genehmigt von noch die Namen der letzten Prüfung und Freigabe, bis die nächste Version geprüft und freigegeben ist. Die Felder kannst du in **Datei › Eigenschaften…** jederzeit auch von Hand ändern; die Versionen selbst und ihre Unterschriften bleiben davon unberührt.

> **Tipp:** Die Werte im Zeichnungskopf zählen nicht als Änderung der Zeichnung. Dass sich beim Prüfen das Feld Geprüft von füllt, verhindert die Freigabe also nicht.

## Sicherungskopie

Unabhängig von den Versionen legt ShapePilot beim Speichern weiter eine Sicherungskopie der vorherigen Fassung an, wenn das in den Einstellungen eingeschaltet ist (Kapitel 15).
