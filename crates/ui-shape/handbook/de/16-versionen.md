# Versionen, Prüfung und Freigabe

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
| Hinweise | z. B. „Prüfer ist Autor“ |

Das Fenster kann offen bleiben, während du weiterzeichnest.

## Nummern

- Eine neue Zeichnung beginnt mit **0.1**. Jede weitere Version zählt hinter dem Punkt: 0.2, 0.3 …
- Vor der ersten Freigabe tragen die Nummern den Zusatz **Entwurf** (in englischen Zeichnungen **draft**), etwa „0.3 Entwurf“.
- Eine **Freigabe** bekommt die nächste ganze Zahl: 1.0. Danach geht es mit 1.1, 1.2 … weiter, die nächste Freigabe wird 2.0.
- Eine einmal vergebene Nummer kommt nie wieder vor, auch wenn die Version gelöscht wird.

Das Feld **Revision** der Zeichnungseigenschaften zeigt immer die neueste Nummer; Zeichnungsköpfe mit diesem Feld sind damit von selbst aktuell.

## Version anlegen

1. Einen **Kommentar** schreiben, was sich geändert hat (empfohlen).
2. **in die Revisionsliste** anhaken, wenn die Version eine Zeile in der Revisionsliste bekommen soll (für Entwürfe sonst aus).
3. **Version anlegen** klicken.

ShapePilot speichert die Zeichnung und hält den Stand als neue Version fest. Eine Zeichnung ohne Dateinamen wird vorher unter einem Namen gespeichert. Ist das Feld **Autor** der Zeichnung leer, trägt ShapePilot deinen Namen ein.

> **Tipp:** Unveränderte Seiten und Bilder liegen nur einmal in der Datei, auch wenn viele Versionen sie enthalten. Die Datei wächst also vor allem um das, was sich geändert hat.

## Prüfen

**Prüfen** markiert die neueste Version als geprüft – mit deinem Namen, dem Zeitpunkt und dem Kommentar. Das Feld **Geprüft** der Zeichnung bekommt deinen Namen. Geprüft werden kann nur die neueste Version und nur einmal.

## Freigeben

**Freigeben** gibt die geprüfte neueste Version frei. Das geht nur, wenn

- die neueste Version geprüft ist und
- die Zeichnung seit dieser Version nicht geändert wurde.

Wurde nach der Prüfung noch etwas geändert, legst du eine neue Version an und lässt sie prüfen. Die Freigabe wird eine eigene Version mit der nächsten ganzen Nummer; sie enthält genau den geprüften Stand. Das Feld **Freigabe** der Zeichnung bekommt deinen Namen, und – solange **in die Revisionsliste** neben **Freigeben** angehakt ist – die Revisionsliste eine Zeile mit Nummer, Kommentar, Datum und Name.

## Wer was getan hat

Die Namen kommen vom Betriebssystem: der Anmeldename und, wo das System ihn kennt, der volle Name. Unten im Fenster steht, unter welchem Namen du gerade arbeitest.

Ist der Prüfer derselbe wie der Autor der Version oder der Freigeber derselbe wie der Prüfer, lässt ShapePilot das zu, hält aber einen **Hinweis** bei der Version fest (Spalte **Hinweise**).

> **Tipp:** Die Namen sind noch nicht geschützt – wer an einem fremden Rechner sitzt oder die Datei von Hand ändert, könnte sie verfälschen. Ein Schutz der Freigabe folgt mit einer späteren Version.

## Ansehen, wiederherstellen, löschen

Für die in der Liste gewählte Version:

- **Ansehen** öffnet sie als Kopie in einem eigenen Fenster. Die Kopie hat keinen Dateinamen; **Speichern** legt eine neue Datei an, die Zeichnung selbst bleibt unberührt.
- **Wiederherstellen** macht die Version wieder zur neuesten, so wie es auch SharePoint macht: Der jetzige Stand wird vorher selbst eine Version (wenn er sich von der neuesten unterscheidet), dann kommt der alte Stand als neue Version mit der nächsten Nummer zurück. Die Revisionsliste bleibt, wie sie ist.
- **Löschen** entfernt die Version. Freigaben lassen sich nicht löschen.
- **Ältere Entwürfe löschen** entfernt alle Entwürfe vor der gewählten Version; Freigaben bleiben.

Vor Wiederherstellen und Löschen fragt ShapePilot nach.

## Sicherungskopie

Unabhängig von den Versionen legt ShapePilot beim Speichern weiter eine Sicherungskopie der vorherigen Fassung an, wenn das in den Einstellungen eingeschaltet ist (Kapitel 15).
