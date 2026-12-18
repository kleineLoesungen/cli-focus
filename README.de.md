# Focus

*[English](README.md) · Deutsch*

**Weniger Liste, mehr erledigt.** Ein kleiner Helfer fürs Terminal auf macOS
und Linux, der jeden Morgen eine Frage beantwortet: *Was ist heute dran?*

**Webseite:** [kleineloesungen.github.io/cli-focus](https://kleineloesungen.github.io/cli-focus/) – ein kurzer
Rundgang mit echten Ausgaben. Sie gibt es auf Deutsch und Englisch; sie folgt
der Sprache deines Browsers, oben lässt sie sich umschalten.

## Die Idee

* Du schreibst Aufgaben auf, wie sie dir einfallen: ein Satz, fertig.
* Focus erkennt selbst, was **dringend** ist (Termin bis übermorgen oder
  verstrichen) und was **wichtig** ist (Thema über der Linie, siehe unten).
* Auf **heute** stehen höchstens **drei** offene Aufgaben, und **wichtig**
  sind höchstens **drei** Themen. Mehr nicht, damit Wählen nötig bleibt. (Beide
  Zahlen lassen sich in `focus einrichten` ändern, von 1 bis 9.)

Du vergibst keine Prioritäten und schätzt keine Stunden.

## Schnellstart

```bash
brew install kleineLoesungen/tap/focus   # oder siehe „Installieren, aktualisieren, entfernen“
focus einrichten                         # Sprache, Ort der Datei, Kurzbefehl f
focus + Folien vorbereiten #arbeit freitag   # etwas aufschreiben
focus                                    # was heute dran ist
```

Alle Befehle: `focus hilfe`. Diese Anleitung im Terminal: `focus anleitung`.

---

## Typische Situationen

### Morgens: Was ist heute dran?

```
focus
```
```
 Donnerstag, 26. November                                  1 von 3 erledigt
 ──────────────────────────────────────────────────────────────────────────

 HEUTE
     ✓ Angebot an Kunden schicken                                 #arbeit
   2 ▶ Präsentation vorbereiten                    fällig morgen  #arbeit
   4 · Laufschuhe kaufen                                          #gesundheit

 DRINGEND, ABER NICHT WICHTIG   → schnell erledigen oder abgeben
   6 · Reisekosten abrechnen                       fällig morgen  #haus

 4 weitere offen · 2 warten auf andere
 2 liegen schon lange → focus aufräumen
```

Die Zahl ist die **Nummer** der Aufgabe, ▶ zeigt, womit du anfängst. Morgens
stellt Focus die Liste selbst zusammen (dringend und wichtig zuerst); tauschen
kannst du jederzeit.

```
focus heute 5            Aufgabe 5 auf heute
focus heute 5 statt 2    tauschen, wenn heute voll ist
focus später 2           wieder von heute herunter
focus fertig 2           abhaken – dann ist wieder ein Platz frei
```

Bevor eine Aufgabe auf heute kommt, prüft Focus, ob Wichtigeres offen ist. Die
Rangfolge: wichtig und dringend, wichtig, dringend, nichts davon. Steht etwas
weiter oben, nennt Focus die Anzahl, zeigt bis zu drei davon und fragt, ob
diese Aufgabe trotzdem deinem Fokus entspricht:

```
 Aufgabe 4 ist weder wichtig noch dringend.
 Es gibt 3 wichtigere Aufgaben (1 wichtig und dringend, 1 wichtig, 1 dringend):
     1  Steuer abgeben · #arbeit · fällig morgen (Freitag 27.11.)
     2  Website-Texte · #arbeit
     3  Reisekosten abrechnen · ohne Thema · fällig morgen (Freitag 27.11.)
 Entspricht Aufgabe 4 trotzdem deinem Fokus für heute? [j/N]
```

Enter heißt nein. Was im selben Befehl mitkommt (`focus heute 1 2 4`), zählt
nicht als wichtiger. Ohne Terminal zum Fragen, etwa im Browser, legt Focus die
Aufgabe trotzdem auf heute und nennt die Nummern als Hinweis.

### Dir fällt etwas ein

```
focus + Präsentation vorbereiten #arbeit morgen
```
```
 ✓ Aufgabe 1: Präsentation vorbereiten · #arbeit · fällig morgen (Freitag 27.11.)
```

`#thema` und `@person` sind freiwillig, der Termin auch. Er steht **am Ende**
(`heute`, `morgen`, `freitag`, `3.12.`, `in 2 wochen`, `nächste woche`). Ist
etwas **heute** fällig, kommt es gleich auf die Liste für heute, solange dort
Platz ist.

Was regelmäßig ansteht, bekommt eine **Wiederholung** am Ende:

```
focus + Wochenplan schreiben #arbeit jeden montag
focus + Pflanzen gießen alle 2 wochen am freitag
```

Hakst du sie ab, legt Focus gleich die nächste an. Verpasst du einen Termin,
rückt sie zum nächsten weiter, statt sich zu stapeln. Ändern geht mit
`focus ändern 4 alle 4 wochen montag`, beenden mit `ohne wiederholung` oder
`focus streichen 4`.

Bei Zeichen wie `'` oder `?` im Text: nur `focus +` tippen, dann fragt Focus.

### Mehr dazu merken: Notizen und Links

```
focus notiz 5 https://figma.com/file/abc
focus notiz 5 Ansprechpartner Max, Budget steht im Angebot
focus 5
```
```
 5  Website-Relaunch
     #arbeit · fällig 12.12. · seit heute

   5.1  https://figma.com/file/abc
   5.2  Ansprechpartner Max, Budget steht im Angebot
```

Eine Notiz ist eine Zeile Text oder ein Link. `focus notiz 5.2 …` ersetzt
die zweite, `focus notiz 5.2 löschen` löscht sie. `focus notiz 5` allein geht
die Notizen durch: Ziffer wählt eine, dann [ä] ändern oder [l] löschen, [n]
legt eine neue an. Die Tab-Taste zeigt nach `focus notiz 5.` die Notizen mit
Text, du musst dir die Nummern also nicht merken. `focus öffnen 5` öffnet den
Link im Browser (bei mehreren fragt Focus, welchen).

Themen haben auch Notizen: `focus notiz #arbeit Wiki: https://…`. Sie stehen
dann in `focus #arbeit` unten.

In den Listen siehst du nur ein Zeichen hinter dem Text, ↗ bei einem Link,
✎ bei anderen Notizen. In der Datei stehen die Notizen eingerückt unter ihrer
Aufgabe oder ihrem Thema, auf der Seite fürs Handy auch. Sie bleiben, wenn du die
Aufgabe änderst, auf heute legst oder archivierst, und kommen bei einer
Wiederholung mit.

### Etwas hat sich geändert

```
focus ändern 4 #haus @tom freitag     Thema, Person, Termin
focus ändern 4 Keller und Dachboden   neuer Text, der Rest bleibt
focus ändern 4 ohne termin            auch: ohne thema (#ohne), ohne @anna, ohne wiederholung
```

### In Ruhe planen

Wer morgens nicht fünf Ansichten durchsehen will, bevor feststeht, was heute
dran ist:

```
focus planen
```
```
 Plan für heute                                              Heute: 0 von 3
 ──────────────────────────────────────────────────────────────────────────
 1 überfällig · 2 bald fällig · 4 wichtig ohne Eile · 1 zum Nachhaken

 WICHTIG UND DRINGEND
  Heute
     1  Steuer abgeben · #arbeit · 2 Tage überfällig · seit 9 Tagen
  Morgen
     5  Angebot prüfen · #arbeit · fällig morgen · seit 3 Tagen

 WICHTIG, OHNE EILE
  Nächste 7 Tage
     3  Konzept · #arbeit · fällig Freitag · seit 2 Tagen
  Ohne Termin
     4  Strategie skizzieren · #arbeit · seit 5 Tagen
 …

 Auf heute legen: focus heute <Nr>
```

Oben steht in einer Zeile, wie es aussieht. Darunter die Kandidaten in der
Rangfolge von oben: wichtig und dringend, wichtig ohne Eile, dringend, und
zuletzt, was bei anderen liegt und fällig ist oder schon lange liegt. In jeder
Gruppe sortiert nach Fälligkeit: heute (oder schon vorbei), morgen, übermorgen,
die nächsten 7 Tage, ohne Termin. Was erst später fällig ist, zeigt Focus nicht,
nur wie viele es sind. Was weder wichtig noch dringend ist, schlägt
`focus planen` nicht vor. Im Browser sieht es genauso aus.

### Jetzt loslegen

```
focus jetzt
```

Der Bildschirm zeigt nur noch die Aufgabe mit ▶ und eine 25-Minuten-Uhr.
`f` fertig, `p` Pause, `s` später, `q` zurück.

### Der Überblick über alles

```
focus alles
```
```
                       DRINGEND                    NICHT DRINGEND
           ┌──────────────────────────────┬──────────────────────────────┐
   WICHTIG │  2 ▶ Präsentation vo… morgen │  5   Website-Texte    12.12. │
           │                              │  3   Urlaub abstimme…        │
           │                              │  4 ▶ Laufschuhe kauf…        │
           │                      TUN · 1 │                   PLANEN · 3 │
           ├──────────────────────────────┼──────────────────────────────┤
 UNWICHTIG │  6   Reisekosten abr… morgen │  7   Keller ausmist… 18 Tage │
           │                              │ 10   Mama zurückruf…         │
           │     SCHNELL ODER ABGEBEN · 1 │               STREICHEN? · 2 │
           └──────────────────────────────┴──────────────────────────────┘
 7 offen, ▶ 2 davon stehen auf heute · 2 liegen bei anderen: focus personen
```

Alle offenen Aufgaben stehen da, die Zahl je Feld unten rechts, darunter die
Summe. Was bei anderen liegt, zeigt `focus warten`.

**Planen** ist die wertvollste Ecke: Das drängelt nie und geht darum am
leichtesten unter. Was unter **Streichen?** 30 Tage ohne Termin liegt, räumt
Focus selbst ins Archiv.

### Was steht wann an?

```
focus termine
```
```
 Termine                                                      5 mit Termin
 ──────────────────────────────────────────────────────────────────────────

 ÜBERFÄLLIG
   1 ▶ Steuer abgeben                             2 Tage überfällig  #arbeit

 MORGEN   Montag 30.11.
   7 · Präsentation vorbereiten                                      #arbeit
   6 · Reisekosten abrechnen

 MITTWOCH   2.12.
   9 · Fotos schicken                                     bei @anna

 SPÄTER
   8 · Trikots bestellen                                     12.12.  #verein

 ▶ steht auf heute · 3 ohne Termin: focus alles
 für heute auswählen: focus planen
```

Alles mit Termin nach Tagen: Überfälliges, die nächsten sieben Tage einzeln,
dann der Rest. Was bei anderen liegt, steht mit dabei, ↻ markiert, was sich
wiederholt.

### Versehentlich abgehakt?

```
focus archiv
```
```
 ERLEDIGT
   2 ✓ Pflanzen gießen                                             heute  #haus

 GESTRICHEN
   3 × Reisekosten abrechnen                                       gestern

 Zurückholen: focus zurück <Nr> · nach 14 Tagen löscht Focus endgültig
```

`focus zurück 2` holt die Aufgabe zurück, auf heute, wenn sie dort stand.
Erledigtes und Gestrichenes behält seine Nummer, solange es im Archiv steht,
und ist nach **14 Tagen endgültig weg**. Früher geht auch: `focus archiv löschen 2`
löscht Aufgabe 2 endgültig, `focus archiv löschen alle` alles, im Terminal wie
im Browser. Notizen gehen mit, und `focus zurück` holt sie nicht mehr.

### Woran hänge ich in einem Thema?

```
focus #arbeit
```
```
 #arbeit   wichtig
   2 ▶ Präsentation vorbereiten                 fällig morgen
   5 · Website-Texte                            fällig 12.12.

 LIEGT BEI ANDEREN
   8 · Vertrag prüfen                                 bei @tom  seit 12 Tagen

 In den letzten 7 Tagen erledigt: Angebot an Kunden schicken
```

Was noch kein Thema hat, zeigt `focus #ohne`. Ein Thema gibst du mit
`focus ändern 3 #haus`; `focus ändern 3 #ohne` nimmt es wieder weg. `#ohne`
heißt überall „kein Thema“, deshalb legt Focus nie ein Thema „Ohne“ an.

### Komme ich bei dem voran, was mir wichtig ist?

```
focus themen
```
```
 DEINE THEMEN    offen    letzte 7 Tage
    #arbeit          3    ○ ○ ○ ○ ○ ○ ●
    #familie         2    ○ ○ ○ ○ ○ ○ ○
    #gesundheit      1    ○ ○ ○ ○ ○ ○ ○
 ─── wichtig ────────────────────────────────
    #haus            2    ○ ○ ○ ○ ○ ○ ○
    #ohne            1    ohne Thema
```

Ein Punkt je Tag, rechts ist heute. Über der Linie stehen höchstens drei
Themen (oder so viele, wie du in `focus einrichten` eingestellt hast); die
ersten, die du anlegst, landen dort von selbst. Eine Reihenfolge haben sie
nicht: wichtig ist wichtig.

Welche wichtig sind, änderst du mit `focus themen ordnen`. Das zeigt alle
Themen mit Nummer, offenen Aufgaben und welche gerade wichtig sind:

```
 Themen ordnen                                              3 von 3 wichtig
 ──────────────────────────────────────────────────────────────────────────

    1  #arbeit        3 offen   wichtig
    2  #familie       2 offen   wichtig
    3  #gesundheit    1 offen   wichtig
    4  #haus          2 offen

 Wichtige wählen: focus themen ordnen 1 2 3
 Eins tauschen:   focus themen ordnen 4 statt 1
```

Die Nummern gehen nach dem Alphabet und ändern sich nicht, wenn du ordnest.
Im Terminal fragt Focus gleich nach; im Browser schreibst du den Befehl dazu.

```
focus themen ordnen 1 3 4              genau diese sind wichtig, alle anderen nicht
focus themen ordnen 4 statt 1          #haus wird wichtig, #arbeit nicht mehr
focus themen umbenennen arbiet arbeit  überall; gibt es „arbeit“ schon, wird es eins
```

### Du triffst Anna

```
focus @anna
```
```
 @anna
   3 · Urlaub abstimmen @anna                                   #familie

 WARTE AUF @anna
   9 · Fotos vom Wochenende schicken                            seit 5 Tagen
```

`focus personen` listet alle, bei denen gerade etwas offen ist.

### Ein Termin steht an: eine Liste

Für den Jour fixe am Dienstag sammelst du, was du ansprechen willst:

```
focus liste jourfixe bis dienstag
```
```
 ✓ Liste jourfixe angelegt, bis Dienstag 1.12.

 ZUM AUFNEHMEN   von alt nach neu
   2 · Angebot an Müller schicken                       fällig heute  #arbeit
   8 · Vertrag prüfen                    fällig morgen · bei @tom  seit 12 Tagen
  14 · Budget fürs nächste Jahr                                       #arbeit

 Nummern für die Liste (Enter: später): 2 8 14
```

Alle offenen Aufgaben, die älteste oben. Die Nummern tippst du direkt ein, oder
später mit `focus liste jourfixe 2 8 14`. `focus liste jourfixe` zeigt die
Liste, geordnet in offen, warte auf, erledigt und gestrichen.
`focus liste jourfixe ohne 8` nimmt eine Aufgabe wieder heraus. Am Tag nach dem
Termin verschwindet die Liste von selbst, die Aufgaben bleiben. `focus liste`
zeigt alle Listen, `focus liste jourfixe löschen` löscht eine vorher. Der Name ist
ein Wort.

### Worauf warte ich noch?

```
focus abgeben 8 @tom     Aufgabe 8 liegt jetzt bei @tom
focus warten
```
```
 WARTE AUF   → nachhaken: focus aufräumen
   8 · Vertrag prüfen                    fällig morgen · bei @tom  seit 12 Tagen
   9 · Urlaubsfotos schicken                            bei @anna  seit 5 Tagen
```

Das am längsten Liegende steht oben, mit Termin, wenn es einen hat. Kommt
etwas erledigt zurück:
`focus fertig 8`.

### Wo war das noch?

```
focus suche angebot
```
```
 GEFUNDEN: ANGEBOT
   4 · Angebot prüfen ✎                               fällig Freitag  #arbeit
```

Focus sucht in Text, Thema, Personen und Notizen. Mehrere Wörter müssen alle
vorkommen, Groß- und Kleinschreibung ist egal, und `pruefen` findet auch
`prüfen`. Was im Archiv passt, steht blass darunter.

Auch Notizen an Themen werden gefunden, sie stehen oben. Damit taugen sie als
kleiner Spickzettel je Thema: Zugänge, Adressen, Abläufe, die du immer wieder
nachschlägst. Der Themenname zählt dabei mit:

```
focus notiz #arbeit VPN: vpn.firma.de, Profil „Büro“
focus suche arbeit vpn
```
```
 NOTIZEN AN THEMEN
   #arbeit.1  VPN: vpn.firma.de, Profil „Büro“
```

Alle Notizen eines Themas zeigt `focus #arbeit`, einen Link darin öffnet
`focus öffnen #arbeit.1`.

### Unterwegs: nachsehen und aufschreiben

```
focus unterwegs ~/Dropbox/Focus
```

Ab jetzt schreibt Focus bei jedem Aufruf zwei Dateien in diesen Ordner:
`Focus.html` zum Ansehen und `Focus-neu.md` für das, was dir unterwegs
einfällt. Welcher Dienst den Ordner zum Handy bringt, ist dir überlassen:
iCloud Drive, Google Drive, Dropbox, OneDrive, Nextcloud, Syncthing – Focus
schreibt nur Dateien. Ein Android-Handy kommt nicht an iCloud Drive; für
iPhone und Android zusammen eignet sich ein anderer Dienst. Lieber `.txt` für
Neues? `focus unterwegs ~/Dropbox/Focus/Focus-neu.txt`.

**Ansehen.** `Focus.html` zeigt den Stand im Stil von `focus web`: was heute
dran ist, was bald fällig ist, worauf du wartest und alles Offene nach Themen,
mit Notizen und Links zum Antippen. Termine stehen mit Datum da statt
„morgen“, weil man sie vielleicht erst später liest. Hell oder dunkel, wie das
Handy eingestellt ist. Die Seite kommt ohne Skript aus, deshalb zeigt sie auch
die Vorschau der Dateien-App; am iPhone etwa mit einem Kurzbefehl, der die
Datei abruft und in der Übersicht zeigt, unter Android im Browser.

**Aufschreiben.** In `Focus-neu.md` steht nur ein kurzer Hinweis und der
Abschnitt „Neu“:

```
# Focus · Neues

Eine Zeile je Aufgabe unter „Neu“, wie bei „focus +“ …

## Neu
- Trikots bestellen #verein freitag
Idee für den Talentpfad
```

Eine Zeile je Aufgabe, wie bei `focus +`. Beim nächsten Aufruf holt Focus die
Zeilen ab, legt sie als Aufgaben an und leert den Abschnitt; bis dahin stehen
sie auf der Seite unter „Noch nicht übernommen“. Weil „Neu“ am Ende steht,
reicht es, eine Zeile an die Datei anzuhängen. Das können Kurzbefehle auf dem
iPhone und Automatisierungs-Apps unter Android, also auch per Sprache, ohne
die Datei zu öffnen. Abhaken und ändern geht am Computer.

Deine `Focus.md` bleibt, wo sie ist: Beide Dateien sind nur Kopien.
`focus unterwegs` zeigt, wo sie liegen, `focus unterwegs aus` schaltet sie ab.

**Ohne Sync-Ordner: ein Link.** Statt eines Ordners nimmt `focus unterwegs`
auch einen Nextcloud-Freigabelink oder einen WebDAV-Ordner:

```
focus unterwegs https://cloud.example.org/s/AbC123
```

Gib dafür in Nextcloud (ab Version 29) einen Ordner per Link frei, mit
Bearbeiten und am besten mit Passwort. Focus fragt nach dem Passwort, prüft den
Link und nennt die beiden Adressen fürs Handy. Ein Kurzbefehl ruft die Seite
mit „Inhalte von URL abrufen“ ab. Neues hängt er an, indem er die Datei für
Neues holt, die Zeile anfügt und sie mit PUT zurückschreibt; bei einem
Freigabelink mit dem Benutzer `anonymous`, dem Passwort der Freigabe und dem
Header `X-Requested-With: XMLHttpRequest`. Für einen anderen WebDAV-Server
gibst du die Adresse des Ordners an; Focus fragt dann nach Benutzer und
Passwort, am besten einem App-Passwort.

Focus gleicht nach jedem Aufruf im Hintergrund ab, du wartest also nie auf das
Netz. Was du am Handy aufschreibst, holt ein Abgleich, der nächste Aufruf
übernimmt es; `focus unterwegs abgleichen` erledigt beides sofort. Ging ein
Abgleich schief, etwa ohne Netz, sagt Focus es beim nächsten Aufruf. Das
Passwort steht in den Einstellungen, die dann nur für dich lesbar sind. Für den
Link braucht Focus `curl`, das auf macOS und fast jedem Linux schon da ist.

### Einmal pro Woche: aufräumen

```
focus aufräumen
```

Focus geht durch, was **überfällig** ist (ab dem Tag nach dem Termin) und was
seit zwei Wochen liegt (oder seit einer Woche bei jemand anderem). Eine Taste
je Aufgabe:

```
 Steuer abgeben · kein Thema · seit gestern fällig · seit gestern
 [h] heute  [n] neuer Termin  [w] diese Woche  [t] Thema geben
 [b] behalten  [f] erledigt  [x] streichen
```

Bei Abgegebenem gibt es zusätzlich `[n] nachhaken` (legt „Bei Tom nachhaken: …“
auf heute) und `[z] zurück zu mir`.

Zum Schluss kommt das Archiv, wenn etwas drinsteht: Focus listet Erledigtes und
Gestrichenes und fragt `Unwiderruflich löschen? [a] alle · [e] einzeln · Enter
behält alle`. `[a]` löscht alle, `[e]` geht sie einzeln durch: `[l]` löscht,
Enter behält, `q` hört auf. Die Frage kommt auch, wenn du vorher mit `q`
aufgehört hast. Ohne Terminal, etwa im Browser, zeigt `focus aufräumen` das
Archiv mit den Befehlen zum Löschen.

---

## Alle Befehle

| Befehl | |
|---|---|
| `focus` | was heute dran ist |
| `focus + Text #thema @person termin` | aufschreiben |
| `focus heute 4` · `später 4` · `fertig 4` | Liste für heute |
| `focus ändern 4 …` | Text, Thema, Person, Termin ändern |
| `focus 4` · `notiz 4 …` · `notiz 4.2 …` · `öffnen 4` | eine Aufgabe mit Notizen · Notiz dazu · ändern · Link öffnen |
| `focus streichen 4` | weg damit (14 Tage im Archiv) |
| `focus archiv` · `focus zurück 4` | Erledigtes ansehen · zurückholen |
| `focus archiv löschen 4` · `archiv löschen alle` | eine · alle endgültig löschen |
| `focus jetzt` | nur eine Aufgabe, mit Uhr |
| `focus alles` | die vier Felder |
| `focus termine` | alles mit Termin, nach Tagen |
| `focus planen` | Kandidaten für heute, nach Fälligkeit |
| `focus #arbeit` · `focus themen` | ein Thema · alle Themen |
| `focus #ohne` | Aufgaben ohne Thema |
| `focus themen ordnen` · `ordnen 4 statt 1` | wichtige Themen wählen · eins tauschen |
| `focus themen umbenennen a b` | Thema umbenennen oder zusammenlegen |
| `focus @anna` · `focus personen` | eine Person · alle Personen |
| `focus abgeben 4 @tom` · `focus warten` | abgeben · was bei anderen liegt |
| `focus suche wort …` | Aufgaben und Notizen an Themen finden, auch im Archiv |
| `focus aufräumen` | Liegengebliebenes durchgehen |
| `focus liste name bis termin` · `liste name 3 7` · `liste name ohne 7` | Aufgaben für einen Termin sammeln · aufnehmen · herausnehmen |
| `focus datei` | die Aufgabendatei im Texteditor öffnen |
| `focus datei verschieben ort` | die Aufgabendatei an einen anderen Ort legen |
| `focus unterwegs ordner` · `unterwegs link` · `unterwegs abgleichen` · `unterwegs aus` | Seite fürs Handy zum Ansehen, Datei für Neues |
| `focus web` | Focus im Browser-Tab |
| `focus hilfe` | die kurze Übersicht |
| `focus anleitung` · `anleitung unterwegs` | diese Anleitung, oder nur der passende Abschnitt |

Englische Befehle gehen immer mit (`focus today 4`, `focus done 4`, `tomorrow`,
`every monday`), auch wenn Focus Deutsch spricht.

Statt `focus` geht auch `f` (siehe Einrichten). Die **Tab-Taste** ergänzt
Befehle, Nummern samt Text, `#themen`, `@personen`, Termine und Wiederholungen
– zweimal Tab zeigt die Liste, nach Gruppen geordnet:

```
focus fertig ⇥⇥
Heute
7   Reisekosten  · heute
1   Präsentation vorbereiten  · morgen
#arbeit · wichtig
2   Website-Texte  · 12.12.
Ohne Thema
5   Mama zurückrufen
Bei anderen
6   Fotos schicken  · bei @anna
```

Wo das nächste Wort frei ist, etwa der Name einer neuen Liste nach
`focus liste`, zeigt Tab stattdessen einen Hinweis:
`neue Liste: focus liste <Name> bis <Termin>`.

Beim Aufschreiben und Ändern zeigt Tab die Termine mit dem Tag daneben und
führt Schritt für Schritt durch längere Angaben:

```
focus + Bericht ⇥⇥
Termine
heute           Do 26.11.
morgen          Fr 27.11.
…
in              in 3 tagen · in 2 wochen · in 1 monat
Wiederholungen
jeden           jeden montag
alle            alle 2 wochen freitag

focus + Bericht alle 2 wochen ⇥⇥
montag          ab Mo 30.11.
…
```

---

## Deine Daten

Alles steht in einer Textdatei, anfangs `Dokumente/Focus.md`. Du kannst sie mit
jedem Editor lesen und ändern (`focus datei`); eine neue Zeile `- Fahrrad
reparieren #haus` reicht, den Rest ergänzt Focus. Eingerückte Zeilen darunter
sind Notizen zu dieser Aufgabe. Listen stehen am Ende unter `## Listen`, eine
Zeile pro Liste. Erledigtes und Gestrichenes
löscht Focus nach 14 Tagen. Kein Konto, keine Cloud – außer dein Mac sichert
den Ordner Dokumente in iCloud, oder du legst die Datei selbst in einen
Sync-Ordner oder schaltest `focus unterwegs` ein.

Woanders hin geht sie mit `focus datei verschieben ~/Planung` (ein Ordner
bekommt `Focus.md`, eine `.md`-Datei bleibt, wie sie heißt). Focus zieht die
Datei um und merkt sich den Ort. Liegt dort schon eine Aufgabendatei, fragt
Focus, ob es die nehmen soll, und überschreibt nichts. Die Orte stehen in
`~/.config/focus/einstellungen`; `focus einrichten` fragt auch danach.

## Einstellungen

`focus einrichten` schreibt sie nach `~/.config/focus/einstellungen` (oder
`$XDG_CONFIG_HOME/focus/einstellungen`), eine Zeile je Wert. Du kannst die
Datei auch von Hand ändern; Zeilen, die Focus nicht kennt, bleiben stehen.

| Schlüssel | Bedeutung | Beispiel |
|---|---|---|
| `datei` | die Aufgabendatei | `~/Dokumente/Focus.md` |
| `unterwegs` | Ordner oder Link fürs Handy (`focus unterwegs`) | `~/Dropbox/Focus` |
| `unterwegs-benutzer`, `unterwegs-passwort` | Zugang für einen WebDAV-Link (die Datei ist dann nur für dich lesbar) | – |
| `sprache` | `de` oder `en` | `de` |
| `heute` | höchstens so viele offene Aufgaben auf heute (1–9) | `3` |
| `wichtig` | höchstens so viele wichtige Themen (1–9) | `3` |
| `wochenende` | Samstag und Sonntag zählen bei „fällig in … Tagen“ mit | `ja` |
| `leeren` | vor jedem Befehl das Fenster leeren | `nein` |

Umgebungsvariablen, vor allem zum Ausprobieren:

| Variable | Bedeutung |
|---|---|
| `FOCUS_DATEI` | stattdessen diese Aufgabendatei |
| `FOCUS_EINSTELLUNGEN` | stattdessen diese Einstellungsdatei |
| `FOCUS_SPRACHE` / `FOCUS_LANG` | `de` oder `en` für diesen Aufruf |
| `FOCUS_UNTERWEGS` | Ordner für die Handy-Dateien bei diesem Aufruf (leer oder `aus`: keiner) |
| `FOCUS_BROWSER` | Programm, das Links öffnet |
| `FOCUS_HEUTE` | so tun, als wäre heute dieses Datum (`2026-11-26`) |
| `NO_COLOR` | keine Farben |

## Im Browser: `focus web`

Wer ohnehin viel im Browser arbeitet: `focus web` öffnet Focus als Tab, im
selben Look wie im Terminal. Oben steht immer die Liste für heute, darunter
die Antwort auf deinen letzten Befehl, ganz unten tippst du wie gewohnt
(`+ Bericht #arbeit freitag`, ein `focus` vorne darf mit). Dazu:

- **Anklicken:** Eine Aufgabennummer zeigt die Aufgabe mit ihren Notizen,
  `#thema` alles im Thema, `@person` alles mit der Person. Ein Link öffnet
  sich in einem neuen Tab.
- **Tab-Taste** ergänzt wie in der Shell, **↑** holt frühere Befehle.
- Kommst du zurück in den Tab, ist die Liste aktuell, auch nach Änderungen im
  Terminal.
- **Übersicht anpassen:** „▾ Übersicht“ oben links klappt die Liste ein, die
  Linie darunter ändert beim Ziehen ihre Höhe (Doppelklick klappt auch ein).
- **Hell oder dunkel:** Der Knopf oben rechts schaltet zwischen auto (wie das
  System), hell und dunkel. Der Browser merkt sich beides.
- Im Hintergrund fällt ein leiser Zeichenregen aus Ziffern und Focus-Zeichen.
  `regen` in der Eingabe schaltet ihn aus und wieder an. Wer am Mac „Bewegung
  reduzieren“ eingestellt hat, bekommt ihn nicht.

Der Tab läuft, solange `focus web` im Terminal läuft (Strg+C beendet). Focus
hört nur auf `127.0.0.1:4711`, ist also nur auf deinem Mac erreichbar; ein
anderer Port geht mit `focus web 4712`. Was im Terminal nachfragt (Notizen
durchgehen, Themen ordnen, aufräumen), geht im Browser nicht; dort sagt Focus,
wie es mit einem Befehl geht.

## Was Focus absichtlich nicht kann

Keine Prioritätsstufen, keine Unteraufgaben (eine Liste sammelt nur für einen
Termin und geht danach wieder), kein Adressbuch, keine
Mitteilungen, kein Teilen mit anderen (die Seite fürs Handy ist für dich). Und kein viertes wichtiges Thema. Alles davon wäre
etwas, das gepflegt werden will.

---

## Installieren, aktualisieren, entfernen

Focus läuft auf macOS (Apple Silicon und Intel) und Linux.

**Mit Homebrew** (macOS und Linux):

```bash
brew install kleineLoesungen/tap/focus
```

**Ohne Homebrew** lädt ein Skript das passende Programm von GitHub nach
`~/.cargo/bin`:

```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/kleineLoesungen/cli-focus/releases/latest/download/focus-installer.sh | sh
```

**Aus dem Quelltext:** Mit [Rust](https://rustup.rs) im Projektordner
`cargo install --path .`.

Danach einmal:

```bash
focus einrichten
```

`focus einrichten` fragt zuerst nach der Sprache (Englisch oder Deutsch; neue
Installationen starten auf Englisch, bestehende mit deutscher Aufgabendatei
bleiben Deutsch), dann, wo deine Aufgaben liegen sollen, ob Focus
etwas fürs Handy schreiben soll, wie viele Aufgaben auf heute und wie viele wichtige
Themen es geben darf (1 bis 9, ohne Angabe 3), ob Samstag und Sonntag bei
„fällig in … Tagen“ mitzählen (ohne sie ist am Freitag eine Aufgabe für Montag
schon dringend), ob `f` als Kurzbefehl gehen soll, ob jedes neue
Terminalfenster die Liste für heute zeigt, ob die Tab-Taste ergänzen soll
(zsh) und ob Focus das Fenster vor jedem Befehl leeren soll. Es schreibt dafür
einen markierten Block in deine `.zshrc` und die Einstellungen in
`~/.config/focus/einstellungen`. In zsh stehen `focus` und `f` dort mit
`noglob`, damit Links mit `?` oder `*` nicht an zsh scheitern („no matches
found“).

**Ein Fenster nur für Focus:** Mit `leeren = ja` in den Einstellungen leert
Focus vor jedem Befehl den sichtbaren Bereich. Oben steht grau der Befehl
(`› focus + Bericht morgen`), darunter die Antwort. Der Verlauf bleibt,
Hochscrollen oder `⌘↑` zeigt das Alte. Leitest du die Ausgabe um
(`focus | grep …`), wird nichts geleert.

Einen Ordner kannst du aus dem Finder ins
Terminal ziehen, statt den Pfad zu tippen.

**Unter Linux** schreibt `focus einrichten` bei bash in die `.bashrc`. Die
Tab-Ergänzung gibt es nur für zsh. Links und `focus datei` öffnet Focus mit
`xdg-open`, beim Deinstallieren landen die Aufgaben auf Wunsch im Papierkorb
des Desktops (`~/.local/share/Trash`).

**Aktualisieren:** `brew upgrade focus`, das Skript noch einmal, oder
`cargo install --path .` – je nachdem, wie du installiert hast. Deine Aufgaben
bleiben.

**Von „fokus“ auf „focus“:** Früher hießen Programm und Datei `fokus` und
`Fokus.md`. Focus benutzt eine vorhandene `Dokumente/Fokus.md` und die
Einstellungen aus `~/.config/fokus/` einfach weiter. Danach einmal
`focus einrichten`, damit der Block in der `.zshrc` und der Kurzbefehl `f` auf
das neue Programm zeigen, und das alte entfernen: `cargo uninstall fokus`.

**Entfernen:** `focus deinstallieren`. Es zeigt erst, was es tut, und fragt
nach. Deine Aufgaben bleiben, außer du sagst ausdrücklich ja – dann kommen sie
in den Papierkorb. Die Einstellungen löscht es mit, die Dateien fürs Handy nicht.

Zum Ausprobieren mit einer Spieldatei: `export FOCUS_DATEI=/tmp/spiel.md`.
Solange die gilt, lässt Focus deine Dateien fürs Handy in Ruhe (außer du setzt
auch `FOCUS_UNTERWEGS`).

## Entwicklung

```bash
cargo test                                   # Unit-Tests und tests/cli.rs
cargo clippy --all-targets -- -D warnings
cargo fmt
```

| Pfad | |
|---|---|
| `src/main.rs` | Befehlszeile: welcher Befehl was tut |
| `src/store.rs` | Aufgabendatei lesen und schreiben, Regeln für dringend und wichtig |
| `src/ops.rs` | Änderungen an Aufgaben und Themen |
| `src/view.rs` | alle Ansichten als Text |
| `src/i18n.rs` | Sprachen: `tr!("Deutsch", "English")`, Befehlsnamen |
| `src/away.rs`, `src/link.rs` | Dateien fürs Handy, Abgleich über Freigabelink oder WebDAV |
| `src/web.rs`, `src/web.html` | `focus web`; HTTP-Schnittstelle in `openapi.yaml` |
| `tests/` | Tests des fertigen Programms |
| `docs/index.html` | Produktseite; Entscheidungen in `docs/adr/` |

Abhängigkeiten: [jiff](https://crates.io/crates/jiff) für Datum und lokale
Zeitzone, [crossterm](https://crates.io/crates/crossterm) fürs Terminal,
[unicode-width](https://crates.io/crates/unicode-width) für Spaltenbreiten.

Änderungen stehen in [CHANGELOG.md](CHANGELOG.md); Versionen folgen Semantic
Versioning. Eine neue Version erscheint mit einem Tag: `version` in
`Cargo.toml` und `openapi.yaml` erhöhen, den Changelog-Eintrag ergänzen und
mergen, dann `git tag v0.3.4 && git push origin v0.3.4`. Tag und Version
müssen gleich sein, sonst bricht der Release ab. GitHub baut dann die
Programme für macOS und Linux, hängt sie mit einer SBOM (CycloneDX) an ein
Release und aktualisiert die Homebrew-Formel.

## Lizenz

GPL-3.0, siehe [LICENSE](LICENSE).
