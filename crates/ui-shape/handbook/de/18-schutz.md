# Schutz mit Kennwort, persönlicher Schlüssel und Firmenausweis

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
- die Rollenprüfung abzuschalten (Kapitel 17).

Zum Ändern oder Entfernen gibst du unter **Aktuelles Kennwort** das bisherige ein.

### Rollenprüfung

Der Haken **Prüfer und Freigeber müssen andere Personen sein** schaltet die Rollenprüfung (Kapitel 17) ein und aus. Abschalten braucht das aktuelle Kennwort zum Schützen, wenn eins gesetzt ist.

> **Tipp:** ShapePilot speichert nie ein Kennwort, nur einen Prüfwert. Ein vergessenes Kennwort lässt sich deshalb nicht wiederherstellen – auch nicht von ShapePilot.

## Export und Vorlagen

Beim Export als PDF, nach Visio oder draw.io und beim Speichern als Vorlage entsteht eine Datei ohne Schutz. Bei einer verschlüsselten Zeichnung fragt ShapePilot vorher einmal nach.

## Persönlicher Schlüssel

Zum Prüfen und Freigeben brauchst du einen **persönlichen Schlüssel** oder – unter Windows – einen **Firmenausweis** (siehe unten). Er unterschreibt deine Prüfungen und Freigaben, sodass später nachweisbar ist, wer sie gemacht hat.

**Datei › Einstellungen… › Allgemein › Name und Unterschrift › Schlüssel verwalten…** öffnet das Fenster dazu:

- **Schlüssel anlegen:** Name, Kennwort und Wiederholung eingeben. Der Name ist mit dem Namen aus dem Betriebssystem vorbelegt; er steht in jeder Unterschrift und lässt sich später nicht ändern.
- **Fingerabdruck:** eine kurze Kennung des Schlüssels, etwa zum Vergleichen mit Kollegen.
- **Kennwort ändern:** aktuelles Kennwort, neues Kennwort, Wiederholung.
- **Exportieren…** speichert den Schlüssel als Datei (.spkey), geschützt mit seinem Kennwort – etwa um ihn auf einen anderen Rechner mitzunehmen.
- **Importieren…** übernimmt einen exportierten Schlüssel; einen vorhandenen ersetzt ShapePilot erst nach Rückfrage.

Der Schlüssel liegt im ShapePilot-Einstellungsordner. Bei jeder Unterschrift fragt ShapePilot nach seinem Kennwort, damit niemand an einem offenen Rechner in deinem Namen unterschreibt.

> **Tipp:** Hast du das Kennwort des Schlüssels vergessen, legst du einen neuen an. Deine bisherigen Unterschriften bleiben gültig.

## Firmenausweis

Unter Windows kannst du statt mit dem persönlichen Schlüssel auch mit deinem **Firmenausweis** unterschreiben – mit dem Ausweis im Kartenleser oder mit einem virtuellen Ausweis. ShapePilot nimmt dafür die Zertifikate aus der Windows-Zertifikatsverwaltung (**Eigene Zertifikate**), die

- heute gültig sind,
- zum Unterschreiben bestimmt sind (Verwendung „Digitale Signatur“) und
- einen privaten Schlüssel haben.

Beim Anlegen, Prüfen und Freigeben fragt ShapePilot, womit du unterschreibst: **Persönlicher Schlüssel** oder **Ausweis** mit Name, Aussteller und Ablaufdatum. Die Wahl merkt sich ShapePilot für das nächste Mal. Beim Ausweis fragt nicht ShapePilot nach der PIN, sondern die Software des Ausweises (Windows-Sicherheit oder das Fenster des Herstellers) – ShapePilot bekommt die PIN nie zu sehen.

Steckt ein Kollege seinen Ausweis bei dir ein, erscheint auch sein Zertifikat zur Auswahl; so kann er an deinem Rechner prüfen oder freigeben.

Das Zertifikat wird mit der Unterschrift in der Zeichnung gespeichert. Ausweis-Unterschriften lassen sich deshalb überall prüfen, auch unter Linux und ohne Ausweis; nur unterschreiben geht mit dem Ausweis bisher nur unter Windows. Als Name steht bei der Unterschrift der Name aus dem Zertifikat.

> **Tipp:** Was eine Unterschrift enthält, zeigt im Versionsfenster **Details…** (Kapitel 17).

> **Hinweis:** Ein Firmenausweis ist meist auf die Firma ausgestellt. Nutze ihn nur so, wie es die Regeln deiner Firma erlauben – für private Zeichnungen gibt es den persönlichen Schlüssel oder gar keine Unterschrift.
