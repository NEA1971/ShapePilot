# Einführung: Versionen, Prüfung und Freigabe

Dieses Kapitel erklärt in einfachen Worten, wozu ShapePilot Versionen, Prüfung und Freigabe anbietet und wie ein Ablauf aussieht. Es ist für alle gedacht, die technische Zeichnungen erstellen, ohne sich mit Qualitätsprozessen wie CENELEC zu beschäftigen. Welche Schaltfläche was macht, steht in Kapitel 17; Kennwörter, Schlüssel und Firmenausweis in Kapitel 18.

> **Gut zu wissen:** Das alles ist freiwillig. Wer nur zeichnet, speichert wie gewohnt und braucht weder Versionen noch Prüfung noch Unterschriften. Erst wenn du es brauchst, öffnest du **Datei › Versionen…**.

## Wozu das Ganze?

In vielen Projekten – etwa bei Bahn, Energie oder Anlagenbau nach den CENELEC-Normen – reicht es nicht, dass eine Zeichnung stimmt. Es muss auch **nachweisbar** sein,

- **welcher Stand** einer Zeichnung gilt,
- **wer** ihn erstellt hat,
- dass ihn **eine andere Person geprüft** hat und
- dass eine dritte (oder zumindest eine andere) Person ihn **freigegeben** hat.

Dahinter steht das **Vier-Augen-Prinzip**: Wer etwas gezeichnet hat, übersieht die eigenen Fehler leicht. Deshalb schaut eine zweite Person darauf, bevor der Stand gilt. Und wer prüft, gibt nicht selbst frei – so bleibt jede Rolle unabhängig.

Früher stand das als Unterschrift auf dem Papierplan. ShapePilot hält es in der Zeichnungsdatei fest: jede Version mit Namen, Datum, Kommentar und auf Wunsch einer digitalen Unterschrift, die nicht unbemerkt verändert werden kann.

## Die drei Rollen

| Rolle | Wer | Was sie tut |
|---|---|---|
| Autor (Erstellt durch) | wer zeichnet | erstellt die Zeichnung und legt Versionen an |
| Prüfer (Geprüft von) | eine andere Person, die sich auskennt | prüft einen Stand fachlich und bestätigt ihn mit **Prüfen** |
| Freigeber (Genehmigt von) | meist Projekt- oder Teilprojektleitung | gibt den geprüften Stand mit **Freigeben** zur Verwendung frei |

Eine Person kann in verschiedenen Zeichnungen verschiedene Rollen haben. Nur für ein und dieselbe Version achtet ShapePilot darauf, dass der Autor nicht prüft und der Prüfer nicht freigibt (die **Rollenprüfung**, Kapitel 17). Für kleine Projekte ohne zweite Person lässt sie sich abschalten.

## Was die Nummern bedeuten

| Nummer | Bedeutung |
|---|---|
| 0.1 Entwurf, 0.2 Entwurf … | Arbeitsstände vor der ersten Freigabe |
| 1.0 | die erste Freigabe – dieser Stand gilt |
| 1.1, 1.2 … | Änderungen nach der Freigabe, noch nicht wieder freigegeben |
| 2.0 | die zweite Freigabe |

Die Zahl vor dem Punkt zählt also die Freigaben, die Zahl dahinter die Arbeitsstände seit der letzten Freigabe. Eine Nummer wird nie zweimal vergeben.

## Ein Beispiel von Anfang bis Ende

Anna zeichnet einen Übersichtsplan, Bert prüft ihn, Carl ist Projektleiter und gibt frei.

1. **Anna zeichnet** und speichert wie gewohnt. Ist ein erster brauchbarer Stand da, öffnet sie **Datei › Versionen…**, schreibt als Kommentar „Erster Entwurf“ und klickt **Version anlegen**. Es entsteht **0.1 Entwurf**; im Zeichnungskopf steht bei **Änderung** jetzt „0.1 Entwurf“ und bei **Erstellt durch** „Anna“.
2. **Anna zeichnet weiter.** Vor der Prüfung legt sie noch einmal eine Version an: **0.2 Entwurf**, Kommentar „Zur Prüfung“. Dann schickt sie Bert die Datei oder legt sie in den Projektordner.
3. **Bert prüft.** Er öffnet die Datei, sieht sich den Stand an und klickt im Versionsfenster **Prüfen**, mit dem Kommentar „Geprüft, keine Einwände“. ShapePilot fragt nach seinem Schlüssel-Kennwort oder der PIN seines Firmenausweises und unterschreibt. Bei Version 0.2 steht jetzt „Geprüft: Bert“, im Zeichnungskopf bei **Geprüft von** ebenfalls.
4. **Carl gibt frei.** Er öffnet die Datei und klickt **Freigeben**. Das geht nur, weil 0.2 geprüft ist und seitdem nichts geändert wurde. Es entsteht die Version **1.0**; im Zeichnungskopf steht bei **Änderung** „1.0“ und bei **Genehmigt von** „Carl“. Ist **in die Revisionsliste** angehakt, bekommt die Revisionstabelle eine Zeile mit „1.0“, Carls Kommentar, dem Datum und seinem Namen.
5. **Später ändert Anna etwas.** Sie legt eine neue Version an: **1.1**. Damit ist klar: Es gibt Änderungen nach der Freigabe 1.0, die noch nicht geprüft sind. Für die nächste Freigabe (2.0) braucht es wieder Prüfen und Freigeben.

Findet Bert Fehler, prüft er nicht, sondern klickt **Zurückweisen** und schreibt als Kommentar, was fehlt – etwa „Bemaßung im Feld C3 fehlt“. Version 0.2 ist damit erledigt; Anna korrigiert, legt **0.3 Entwurf** an, und Bert prüft diese. Genauso kann Carl eine geprüfte Version zurückweisen, wenn er die Freigabe verweigert.

Ändert Anna nach Berts Prüfung noch etwas, ohne eine neue Version anzulegen, lässt ShapePilot keine Freigabe zu: Freigegeben wird immer genau der geprüfte Stand. Anna legt dann eine neue Version an, und Bert prüft noch einmal.

## Unterschriften – kurz erklärt

Beim Prüfen und Freigeben unterschreibt ShapePilot digital. Dazu brauchst du entweder

- einen **persönlichen Schlüssel** – eine kleine Datei auf deinem Rechner, geschützt mit deinem eigenen Kennwort (Kapitel 18), oder
- unter Windows deinen **Firmenausweis** – die PIN fragt dann die Software des Ausweises ab.

Die Unterschrift deckt den Inhalt der Version und die Angaben dazu ab. Ändert jemand später – etwa außerhalb von ShapePilot – auch nur eine Kleinigkeit an dieser Version, zeigt das Versionsfenster die Unterschrift als **ungültig** an. Steht dort **gültig**, ist der Stand genau so, wie er unterschrieben wurde. **Details…** zeigt, wer wann womit unterschrieben hat.

## Häufige Fragen

**Ich arbeite allein. Brauche ich das?** Nein. Du kannst trotzdem Versionen anlegen, um ältere Stände aufzuheben und wiederherzustellen – ohne Prüfung und ohne Unterschrift. Willst du selbst prüfen und freigeben, schaltest du die Rollenprüfung unter **Datei › Schützen…** ab; ShapePilot vermerkt das dann bei der Version.

**Ich habe nach der Prüfung noch etwas geändert.** Lege eine neue Version an und lass sie noch einmal prüfen. Eine Freigabe geht nur für den Stand, der geprüft wurde.

**Der Prüfer findet Fehler – was nun?** Er weist die Version mit Begründung zurück (Kapitel 17, „Zurückweisen“). Der Autor korrigiert und legt eine neue Version an.

**Wer prüfen soll, hat ShapePilot nicht.** Für Prüfer und Freigeber außerhalb des Teams gibt es den kostenlosen **ShapePilot Viewer** (Kapitel 19): ansehen, prüfen, zurückweisen, freigeben – ohne zeichnen zu lernen.

**Der Prüfer ist im Urlaub.** Jede andere Person mit Schlüssel oder Firmenausweis kann prüfen – nur eben nicht der Autor selbst.

**Kann ich eine Freigabe zurücknehmen?** Eine Freigabe lässt sich nicht löschen; das wäre kein Nachweis mehr. Du legst eine neue Version an, lässt sie prüfen und gibst sie frei.

**Wie sieht sich jemand einen alten Stand an?** Im Versionsfenster die Version wählen und **Ansehen** klicken. Sie öffnet sich in einem eigenen Fenster mit orangem Rahmen, nur zum Ansehen, Drucken und Exportieren (Kapitel 17).

**Gehen die Versionen beim Export verloren?** Beim Export als PDF, nach Visio oder draw.io geht nur der aktuelle Stand mit. Die Versionen und Unterschriften bleiben in der ShapePilot-Datei. Gib deshalb für Prüfung und Freigabe die ShapePilot-Datei weiter.

**Wie kommen die Angaben in den Zeichnungskopf?** ShapePilot trägt sie selbst in die Eigenschaften der Zeichnung ein, und die Zeichnungsköpfe zeigen sie an. Wie das im Einzelnen geht, steht in Kapitel 17 unter „So geht's: Versionsangaben im Zeichnungskopf“.

## Kleines Glossar

| Begriff | Bedeutung |
|---|---|
| Version | ein festgehaltener Stand der Zeichnung in der Datei |
| Entwurf | Version vor der ersten Freigabe (0.x) |
| Prüfung | eine andere Person bestätigt den Stand fachlich |
| Freigabe | der geprüfte Stand wird zur Verwendung freigegeben (1.0, 2.0 …) |
| Revision | Änderungsstand; die Revisionsliste zählt die Stände im Zeichnungskopf auf |
| Zurückweisen | eine Version mit Begründung zurückgeben, statt sie zu prüfen oder freizugeben |
| Rollenprüfung | ShapePilot verhindert, dass der Autor prüft oder der Prüfer freigibt |
| Digitale Unterschrift | macht nachweisbar, wer unterschrieben hat und dass seitdem nichts verändert wurde |
| Persönlicher Schlüssel | deine Unterschrift als Datei, geschützt mit deinem Kennwort |
| Zertifikat | der elektronische Ausweis auf dem Firmenausweis, ausgestellt von der Firma |
| CENELEC | europäisches Normungskomitee für Elektrotechnik; seine Normen verlangen u. a. nachweisbare Prüfung und Freigabe |
