# ShapePilot Viewer

Der **ShapePilot Viewer** ist ein eigenes, kleines Programm für alle, die ShapePilot-Zeichnungen nur ansehen, prüfen und freigeben – etwa Prüfer beim Kunden, Projektleiter oder Kollegen aus anderen Abteilungen. Er zeigt die Zeichnung genau so, wie sie in ShapePilot aussieht, samt Versionsverlauf und Unterschriften, und lässt sich ohne Einarbeitung bedienen. Zeichnen oder ändern kann man damit nichts.

> **Gut zu wissen:** Der Viewer arbeitet mit der Originaldatei (.spdx). Ein PDF-Export würde den Versionsverlauf und die Unterschriften verlieren – deshalb bekommen Prüfer die ShapePilot-Datei und dazu den Viewer.

## Installieren

Den Viewer gibt es auf der Release-Seite von ShapePilot als eigene Dateien:

| Datei | Für |
|---|---|
| ShapePilot-Viewer-…-windows-x64-setup.exe | Windows, mit Installation und Startmenü-Eintrag |
| ShapePilot-Viewer-…-windows-x64-portable.zip | Windows ohne Installation: auspacken und shapepilot-viewer.exe starten |
| ShapePilot-Viewer-…-linux-x86_64.AppImage | Linux: ausführbar machen und starten |

Ist ShapePilot auf dem Rechner schon installiert, öffnet ein Doppelklick auf eine .spdx-Datei weiter ShapePilot; den Viewer findest du dann im Kontextmenü unter **Öffnen mit**. Ohne ShapePilot öffnet der Viewer die Zeichnungen selbst.

## Das Fenster

Der Viewer hat einen **orangen Rahmen** – wie die Ansicht einer Version in ShapePilot (Kapitel 17). Von oben nach unten:

- das **Menü** mit **Datei** (Öffnen, Zuletzt verwendet, Drucken, Exporte, Speichern unter, Beenden), **Extras** (Sprache, Schlüssel verwalten) und **Hilfe** (Handbuch, Info),
- das **orange Band** mit dem Dateinamen und dem Stand: ob die Zeichnung der neuesten Version entspricht, und wer diese erstellt, geprüft, freigegeben oder zurückgewiesen hat,
- die **Leiste** zum Zoomen, Drucken und Exportieren,
- links die **Versionen**, rechts beim Klick auf ein Shape dessen **Shape-Daten**, in der Mitte die Zeichnung, unten Seitenreiter und Zoom.

Eine Zeichnung öffnest du mit **Datei › Öffnen…** (Strg+O), über **Zuletzt verwendet** oder indem du die .spdx-Datei ins Fenster ziehst. Die Ansicht verschiebst du mit gedrückter linker Maustaste, mit dem Mausrad zoomst du.

## Prüfen, zurückweisen, freigeben

Links stehen alle Versionen der Zeichnung, die neueste oben, mit Spalten wie im Versionsfenster von ShapePilot. Darunter das Kommentarfeld und die Schaltflächen:

| Schaltfläche | Was sie tut |
|---|---|
| Prüfen | bestätigt die neueste Version als geprüft |
| Zurückweisen | gibt die neueste Version mit Begründung zurück (vor oder nach der Prüfung) |
| Freigeben | gibt die geprüfte neueste Version frei (sie wird 1.0, 2.0 …) |
| Ansehen | öffnet eine ältere Version in einem eigenen Fenster |
| Details… | zeigt die Unterschriften einer Version |

So prüfst du eine Zeichnung:

1. Öffne die Datei. Im Band steht „Stand der Version 0.2 Entwurf“ – was du siehst, ist genau diese Version.
2. Sieh dir alle Seiten an; ein Klick auf ein Shape zeigt rechts seine Daten.
3. Passt alles, schreibe bei Bedarf einen Kommentar und klicke **Prüfen**. Passt etwas nicht, schreibe die Begründung ins Kommentarfeld und klicke **Zurückweisen**.
4. Der Viewer fragt nach dem Kennwort deines persönlichen Schlüssels oder – unter Windows mit Firmenausweis – die Software des Ausweises nach der PIN.
5. Der Viewer speichert die Datei sofort. Schicke sie dem Autor zurück oder lege sie wieder in den Projektordner.

Freigeben geht genauso, nur mit **Freigeben** – und nur, wenn die Version vorher von jemand anderem geprüft wurde.

Steht im Band „nach Version … weiter bearbeitet“, hat der Autor nach der letzten Version noch gezeichnet. Dann sind Prüfen, Zurückweisen und Freigeben gesperrt, denn unterschrieben wird nur, was du auch siehst. Bitte den Autor, eine neue Version anzulegen.

Ist die Datei gerade in ShapePilot oder einem anderen Viewer geöffnet, öffnet der Viewer sie nicht – sonst könnten sich zwei Änderungen überschreiben.

## Ein Schlüssel zum Unterschreiben

Wer prüft oder freigibt, unterschreibt. Dafür brauchst du einen **persönlichen Schlüssel** oder unter Windows einen **Firmenausweis** (Kapitel 18).

1. Wähle **Extras › Schlüssel verwalten…**.
2. Gib deinen Namen ein, so wie er bei den Versionen stehen soll, und zweimal ein Kennwort.
3. Klicke **Schlüssel anlegen**.

Der Schlüssel gilt für ShapePilot und den Viewer auf diesem Rechner gemeinsam. Mit **Exportieren** und **Importieren** nimmst du ihn auf einen anderen Rechner mit. Das Kennwort lässt sich nicht wiederherstellen; geht es verloren, legst du einen neuen Schlüssel an – deine bisherigen Unterschriften bleiben gültig.

## Verschlüsselte Zeichnungen

Ist eine Zeichnung mit einem **Kennwort zum Öffnen** geschützt (Kapitel 18), fragt der Viewer beim Öffnen danach. Das Kennwort bekommst du vom Autor.

## Was der Viewer nicht kann

Zeichnen, Ändern, Versionen anlegen, wiederherstellen oder löschen und den Schutz einstellen gehen nur in ShapePilot. Anmerkungen direkt in die Zeichnung zu schreiben („Redlining“) ist für eine spätere Version geplant; bis dahin steht die Begründung im Kommentar.
