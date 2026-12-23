# Berichte

Ein Bericht zieht die Shape-Daten einer Zeichnung zu einer Tabelle zusammen: als Liste aller Geräte mit ihren Daten oder als Stückliste mit Anzahl und Summen je Typ. Berichte werden mit der Zeichnung gespeichert und lassen sich jederzeit neu erzeugen, wenn sich die Zeichnung geändert hat.

## Einen Bericht anlegen

**Daten › Auswertung › Bericht…** öffnet das Fenster **Berichte**. Links stehen die Berichte der Zeichnung, rechts die Einstellungen des gewählten Berichts. **Neu** legt einen Bericht an; den Namen änderst du oben.

### Welche Shapes?

- **Bereich:** **Ganze Zeichnung**, **Aktuelle Seite** oder **Markierung**.
- **Nur Master:** nur Kopien eines bestimmten Masters, etwa nur „Videokamera“.
- **Nur Ebene:** nur Shapes auf einer bestimmten Ebene.
- **Nur wenn Feld:** nur Shapes, bei denen ein Datenfeld einen bestimmten Wert hat, etwa Status = „geplant“.

### Welche Spalten?

Unter **Spalten** kreuzt du an, was in der Tabelle stehen soll: **Seite**, **ID**, **Name**, **Master**, **Ebenen** und jedes Datenfeld, das in der Zeichnung vorkommt. Die Spalten erscheinen in der Reihenfolge dieser Liste.

### Liste oder Stückliste?

**Zusammenfassen nach** bestimmt die Form der Tabelle:

- **nicht – eine Zeile je Shape:** eine Liste, jedes Shape eine Zeile.
- **eine der gewählten Spalten**, etwa Master oder Typ: eine Zeile je Wert mit der **Anzahl** und den Summen aller Zahlenspalten. So entsteht eine Stückliste, etwa „Videokamera – 12 Stück – Leistung 84 W“.

## Bericht ausgeben

- **Als Tabelle aufs Blatt** legt den Bericht als Tabelle auf die aktuelle Seite. Steht die Tabelle dieses Berichts dort schon, wird sie an ihrer Stelle erneuert – so bleibt eine Stückliste auf dem Plan mit einem Klick aktuell.
- **Als Datei…** speichert den Bericht als Excel-Tabelle (.xlsx), LibreOffice-Tabelle (.ods) oder CSV-Datei.

### So geht's: eine Stückliste auf dem Plan

1. Gib allen Geräten ein Datenfeld „Typ“ und, falls gewünscht, „Leistung“ (Kapitel 11). Bei Shapes aus Mastern genügt der Master.
2. Öffne **Daten › Auswertung › Bericht…** und lege mit **Neu** einen Bericht „Stückliste“ an.
3. Wähle **Bereich: Ganze Zeichnung**, unter **Spalten** „Typ“ und „Leistung“.
4. Wähle **Zusammenfassen nach: Typ**.
5. Klicke **Als Tabelle aufs Blatt** und verschiebe die Tabelle an ihren Platz.
6. Nach Änderungen an der Zeichnung öffnest du den Bericht wieder und klickst erneut **Als Tabelle aufs Blatt**.

> **Tipp:** Einzelne Werte wie die Gesamtzahl der Kameras zeigst du auch ohne Bericht direkt im Text, mit einem Feld und einer Formel wie COUNT("Videokamera") oder SUMPROP("Leistung") (Kapitel 7 und 11). Solche Felder aktualisieren sich von selbst.

> **Für Visio-Umsteiger:** Das entspricht den Shape-Berichten in Visio (**Überprüfen › Shape-Berichte**). Verknüpfungen mit Datenbanken und Tabellendateien beschreibt Kapitel 11 unter „Externe Daten“.
