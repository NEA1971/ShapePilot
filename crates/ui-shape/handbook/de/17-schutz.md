# Schutz mit Kennwort und persönlicher Schlüssel

## Datei › Schützen…

Das Fenster **Datei › Schützen…** hat drei Teile.

### Kennwort zum Öffnen

Mit einem **Kennwort zum Öffnen** speichert ShapePilot die Zeichnung verschlüsselt – mitsamt allen Versionen. Ohne das Kennwort lässt sich die Datei nicht öffnen und nicht lesen. Beim Öffnen fragt ShapePilot nach dem Kennwort; auch die automatisch gesicherte Fassung (Kapitel 1) ist verschlüsselt.

1. **Neues Kennwort** und **Wiederholen** eingeben.
2. **Setzen** klicken (bei einem schon gesetzten Kennwort **Ändern**).

**Entfernen** hebt die Verschlüsselung wieder auf. Eine Zeichnung mit Dateinamen wird sofort gespeichert; eine neue Zeichnung beim ersten Speichern.

### Kennwort zum Schützen

Das **Kennwort zum Schützen** braucht es, um

- den Zeichnungsschutz abzuschalten (Kapitel 8),
- den Schutz von Shapes zu ändern (**Objekteigenschaften › Schutz**) und
- die Rollenprüfung abzuschalten (Kapitel 16).

Zum Ändern oder Entfernen gibst du unter **Aktuelles Kennwort** das bisherige ein.

### Rollenprüfung

Der Haken **Prüfer und Freigeber müssen andere Personen sein** schaltet die Rollenprüfung (Kapitel 16) ein und aus. Abschalten braucht das aktuelle Kennwort zum Schützen, wenn eins gesetzt ist.

> **Tipp:** ShapePilot speichert nie ein Kennwort, nur einen Prüfwert. Ein vergessenes Kennwort lässt sich deshalb nicht wiederherstellen – auch nicht von ShapePilot.

## Export und Vorlagen

Beim Export als PDF, nach Visio oder draw.io und beim Speichern als Vorlage entsteht eine Datei ohne Schutz. Bei einer verschlüsselten Zeichnung fragt ShapePilot vorher einmal nach.

## Persönlicher Schlüssel

Zum Prüfen und Freigeben brauchst du einen **persönlichen Schlüssel**. Er unterschreibt deine Prüfungen und Freigaben, sodass später nachweisbar ist, wer sie gemacht hat.

**Extras › Einstellungen… › Allgemein › Unterschrift › Schlüssel verwalten…** öffnet das Fenster dazu:

- **Schlüssel anlegen:** Name, Kennwort und Wiederholung eingeben. Der Name ist mit dem Namen aus dem Betriebssystem vorbelegt; er steht in jeder Unterschrift und lässt sich später nicht ändern.
- **Fingerabdruck:** eine kurze Kennung des Schlüssels, etwa zum Vergleichen mit Kollegen.
- **Kennwort ändern:** aktuelles Kennwort, neues Kennwort, Wiederholung.
- **Exportieren…** speichert den Schlüssel als Datei (.spkey), geschützt mit seinem Kennwort – etwa um ihn auf einen anderen Rechner mitzunehmen.
- **Importieren…** übernimmt einen exportierten Schlüssel; einen vorhandenen ersetzt ShapePilot erst nach Rückfrage.

Der Schlüssel liegt im ShapePilot-Einstellungsordner. Bei jeder Unterschrift fragt ShapePilot nach seinem Kennwort, damit niemand an einem offenen Rechner in deinem Namen unterschreibt.

> **Tipp:** Hast du das Kennwort des Schlüssels vergessen, legst du einen neuen an. Deine bisherigen Unterschriften bleiben gültig.
