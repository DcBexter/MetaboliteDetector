## Neu in 0.6.3

- **Setup für alle Benutzer (Windows):** Es fragt nicht mehr nach dem Ordner, das Programm kommt immer in den Programmordner von Windows. Bestehende Installationen bleiben, wo sie sind. Wer nur für das eigene Konto installiert, wählt den Ordner weiter selbst.
- **Updates:** Suchen und Laden enden sofort mit „Abbrechen“ oder Esc. In kleinen Fenstern bleiben alle Knöpfe sichtbar, nur der Text rollt.
- **Alles sortieren:** Bei Ordnern, Dateien, Dateitypen und Duplikaten sortiert jetzt jede Spalte. Im Terminal wechselt die Taste t die Spalte, und ein großes T dreht die Reihenfolge um.
- **Esc bricht ab:** Einlesen, Vergleichen und Löschen enden damit wie mit dem Knopf „Abbrechen“.
- **Duplikate sicherer löschen:** Kurz vor dem Löschen sieht das Programm nach, ob die Datei, die bleiben soll, noch da und unverändert ist. Sonst bleiben auch die anderen.
- **Duplikate suchen:** Das braucht weniger Speicher, und das Fenster stockt nicht mehr, wenn ein Ordner neu eingelesen wurde.
- **Bildschirmleser und Tastatur:** Fenster, Fortschritt und Spaltenköpfe haben einen Namen, Ergebnisse werden angesagt. Ein Rahmen oder eine farbige Linie zeigt, welcher Spaltenkopf oder welche Trennlinie gerade gewählt ist. Auf farbigen Knöpfen ist der Rahmen deutlicher.
- **Schmale Terminals:** Namen von Laufwerken und Ordnern bleiben lesbar, Meldungen enden nicht mehr mitten im Wort.
- **Cloud-Dateien und Verknüpfungen (Windows):** Das Programm erkennt sie jetzt auch dann immer, wenn es mit Administratorrechten ein ganzes Laufwerk einliest.
- **Kein endloses Warten:** Geht im Hintergrund etwas schief, sagt die Ansicht das und bleibt bedienbar.
- **Ungewöhnliche Namen:** Zeilenumbrüche und unsichtbare Zeichen für die Schreibrichtung erscheinen im Fenster als Ersatzzeichen.
- **Pakete installieren (Linux):** Wer die Frage nach dem Passwort schließt, bekommt keine Fehlermeldung mehr.
- **Einstellungen:** Sind sie ein Link auf eine Datei, die gerade fehlt, bleibt der Link beim Speichern erhalten.
- **Bildschirmleser:** Bei Kästchen, Knöpfen und Auswahlpunkten neben einer Beschriftung wird jetzt beides vorgelesen, die Beschriftung und der eigene Text. Ein Knopf, der ein Tastenkürzel zeigt, nennt also auch das Kürzel.

## New in 0.6.3

- **Setup for all users (Windows):** It no longer asks for the folder, the program always goes into the program folder of Windows. Existing installations stay where they are. If you install only for your own account, you still choose the folder.
- **Updates:** Searching and downloading stop at once with “Cancel” or Esc. In small windows all buttons stay visible, only the text scrolls.
- **Sort everything:** For folders, files, file types and duplicates every column can now be sorted. In the terminal the key t changes the column, and a capital T reverses the order.
- **Esc cancels:** It stops reading, comparing and deleting, just like the “Cancel” button.
- **Delete duplicates more safely:** Right before deleting, the program checks that the file you keep is still there and unchanged. If not, the others stay as well.
- **Look for duplicates:** This needs less memory, and the window no longer stalls after a folder was read again.
- **Screen readers and keyboard:** Windows, progress and column titles have a name, results are announced. A frame or a coloured line shows which column title or dividing line is chosen at the moment. On coloured buttons the frame is easier to see.
- **Narrow terminals:** Names of drives and folders stay readable, messages no longer end in the middle of a word.
- **Cloud files and links (Windows):** The program now always recognises them, also when it reads a whole drive with administrator rights.
- **No endless waiting:** If something goes wrong in the background, the view says so and still reacts.
- **Unusual names:** Line breaks and invisible characters for the writing direction appear as a substitute character in the window.
- **Installing packages (Linux):** Closing the question for the password no longer leads to an error message.
- **Settings:** If they are a link to a file that is missing at the moment, the link is kept when saving.
- **Screen readers:** For checkboxes, buttons and options beside a label, both are now read aloud: the label and their own text. So a button that shows a shortcut also says which one it is.

## Für Entwickler

- rust-bausteine v0.5.0.

## Neu in 0.6.2

- **Vorlesen unter Linux:** Fehlerhafte Nachrichten anderer Programme trennen nicht mehr die Verbindung zum Bildschirmvorleser und belegen nicht mehr übermäßig viel Speicher.
- Kleine Verbesserungen im Hintergrund

## New in 0.6.2

- **Screen readers on Linux:** Faulty messages from other programs no longer cut the connection to the screen reader or use up large amounts of memory.
- Small improvements behind the scenes

## Für Entwickler

- rust-bausteine v0.4.19.
- `zbus` 5.19.2 und `zvariant` 5.15.2 gegen RUSTSEC-2026-0740 und RUSTSEC-2026-0741.

## Neu in 0.6.1

- **Vorlesen unter Linux:** Eine ungewöhnliche Nachricht eines anderen Programms trennt nicht mehr die Verbindung zum Bildschirmvorleser.
- **Gesperrte Ordner in Linux:** Verrät ein Ordner nur die Namen seiner Dateien, gilt er selbst als nicht lesbar. Bisher zählte jede Datei darin als eigener Ordner.
- **Duplikate gezielter suchen:** Die Suche lässt sich auf den gewählten Ordner beschränken, und die Funde lassen sich nach jeder Spalte sortieren.
- **Duplikate schneller markieren:** Im Fenster gibt es dafür ein Menü: alle bis auf die neueste oder die älteste, oder alle in einem bestimmten Ordner. Von jeder Datei bleibt eine übrig. Darüber steht, wie viele Dateien zu viel sind.
- **Gesperrte Ordner:** Die Ansicht sagt, wie viele Ordner sich nicht lesen ließen.
- **Löschfrage im Terminal:** Ein Ja zählt erst, wenn die ganze Frage zu sehen war. Ist das Terminal dafür zu klein, steht das da.
- **Netzlaufwerke:** Antwortet eines nicht, bleibt das Programm beim Einlesen trotzdem bedienbar.
- Wird beim Löschen inzwischen bekannt, dass von weiteren Duplikaten keines übrig bliebe, kommt die Frage noch einmal.

## New in 0.6.1

- **Screen readers on Linux:** An unusual message from another program no longer cuts the connection to the screen reader.
- **Locked folders on Linux:** If a folder only tells the names of its files, the folder itself counts as not readable. So far every file in it counted as a folder of its own.
- **Look for duplicates where it matters:** The search can be limited to the chosen folder, and what it finds can be sorted by every column.
- **Mark duplicates faster:** The window has a menu for it: all but the newest or the oldest, or all in a certain folder. One of each file stays. Above the list you see how many files are superfluous.
- **Locked folders:** The view says how many folders could not be read.
- **Question before deleting in the terminal:** A yes only counts once the whole question was on the screen. If the terminal is too small for that, it says so.
- **Network drives:** If one does not answer, the program still reacts while reading it.
- If it turns out in the meantime that none would be left of further duplicates, the question comes once more.

## Für Entwickler

- rust-bausteine v0.4.17.
- `zbus` 5.19.1 gegen RUSTSEC-2026-0724.

## Neu in 0.6.0

- **Tabellen sortieren:** Auch die Biomarker-Statistik und die Batch-Tabelle sortieren jetzt per Klick auf den Spaltenkopf: aufsteigend, absteigend, aus. Fehlende Werte stehen immer am Ende. In der Statistik ersetzt das das Kästchen „nach p sortieren“.

## New in 0.6.0

- **Sort tables:** The biomarker statistics and the batch table now sort by a click on the column heading, too: ascending, descending, off. Missing values always stand last. In the statistics this replaces the checkbox "sort by p".

## Neu in 0.5.0

- Kleine Verbesserungen im Hintergrund
- **Updates über das Setup:** Wurde das Programm in Windows mit dem Setup installiert, bringt ein Update jetzt alles mit, auch neue Menüpunkte und Verknüpfungen, und in den Windows-Einstellungen steht die richtige Version. Ihre Antworten von der ersten Installation gelten weiter. Gefragt wird nur, wenn eine Option neu dazukommt.
- **Für alle Benutzer:** Das Setup fragt beim ersten Mal, ob es nur für Sie oder für alle Benutzer dieses Computers installiert. Für alle braucht es Administratorrechte, auch bei jedem Update.

## New in 0.5.0

- Small improvements behind the scenes
- **Updates through the setup:** If the program was installed with the setup on Windows, an update now brings everything along, including new menu items and shortcuts, and the Windows settings show the right version. Your answers from the first installation still apply. You are only asked when there is a new option.
- **For all users:** The first time, the setup asks whether to install just for you or for all users of this computer. For all users it needs administrator rights, also for every update.

## Für Entwickler

- rust-bausteine v0.4.15. The library now updates a program its setup installed, also for all users; only the way from an MSI to the setup stays our own.

## Neu in 0.4.1

- Kleine Verbesserungen im Hintergrund

## New in 0.4.1

- Small improvements behind the scenes

## Für Entwickler

- rust-bausteine v0.4.13.

## Neu in 0.4.0

- **Menü „Ansicht“:** Die Häkchen sind deutlich zu erkennen. Was eingeblendet ist, hat ein farbig gefülltes Kästchen.
- **Fenster „Über“:** In kleinen Programmfenstern stehen die Knöpfe zum Schließen und zum Suchen nach Updates immer unten im Blick. Nur der Text darüber wird gescrollt.
- **Menüs:** Häkchen und Punkte sind deutlich zu erkennen. Was eingeschaltet ist, ist farbig gefüllt.
- **Dialoge mit der Tastatur:** Ein Dialog öffnet im ersten Eingabefeld oder auf seinem Hauptknopf, und die Eingabetaste drückt ihn. Fragt er, ob etwas endgültig gelöscht werden soll, liegt sie auf „Abbrechen“. Danach ist man wieder bei dem Knopf, von dem man kam.
- **Menüs mit der Tastatur:** Nach Eingabetaste oder Esc geht es mit Tab beim Menü weiter statt oben im Fenster.
- **Besser zu sehen und zu hören:** Eine geöffnete Auswahl behält ihren Rand, in Menüs ist Ausgewähltes deutlich hervorgehoben, der Balken beim Herunterladen zeigt auch, wie weit es noch ist, und Bildschirmleser nennen auch Kästchen in Zeilen ohne Beschriftung.
- **Klarere Hinweise beim Update:** Ist die Seite gestört, von der die Updates kommen, steht das jetzt da, statt nach der Internetverbindung zu fragen. Bricht eine Suche oder ein Update unerwartet ab, sagt das Fenster es verständlich.
- **Fenster „Über“, „Was ist neu?“ und „Andere Version installieren“:** Sie zeigen immer einen Scrollbalken, wenn es noch mehr zu sehen gibt, und ragen in sehr kleinen Programmfenstern nicht mehr über den Rand.
- **Einstellungen:** Sie werden auch dann gespeichert, wenn mehrere Fenster zugleich speichern und der Rechner stark ausgelastet ist.
- **Update bei mehreren Fenstern:** Lässt es sich nicht einspielen, weil noch ein anderes Fenster des Programms offen ist, steht das jetzt da, mit dem nächsten Schritt. Installieren zwei Fenster gleichzeitig, kommen sie sich nicht mehr in die Quere.
- **Update und Virenscanner:** Hält ein Virenscanner die neue Version kurz fest, wartet das Update, statt abzubrechen. Klappt es am Ende nicht, kommt die bisherige Version zurück, und wenn selbst das nicht geht, sagt das Fenster, dass man das Programm neu herunterladen muss.
- **„Über“ und „Was ist neu?“:** Sie bleiben offen, wenn man sie mit gehaltener Eingabetaste aus dem Menü öffnet. Schließt man sie mit der Tastatur, geht es dort weiter, wo man vorher war.
- **Update-Fenster mit der Tastatur:** Wer „Was ist neu?“ mit der Eingabetaste schließt und sie noch einmal drückt, installiert nicht mehr versehentlich die neue Version, deren Fenster gerade erschienen ist. Geht dieses Fenster nach dem Start auf, während man noch tippt, löst das ebenfalls nichts mehr aus: Außer Esc wirkt darin erst dann eine Taste, wenn man eine Sekunde lang nichts gedrückt hat.
- **Tastatur besser zu sehen:** Knöpfe und Kästchen, die man mit Tab oder den Pfeiltasten erreicht hat, haben jetzt einen deutlichen Rand, ebenso Einträge in aufgeklappten Auswahllisten und „Lizenztext anzeigen“ im Fenster „Über“. Links werden wie bisher unterstrichen.

## New in 0.4.0

- **Menu "View":** The check marks are easy to see. What is shown has a box filled with colour.
- **The window "About":** In small program windows the buttons to close it and to look for updates always stay in sight at the bottom. Only the text above them scrolls.
- **Menus:** Check marks and dots are easy to see. What is on is filled with colour.
- **Dialogs with the keyboard:** A dialog opens in its first field or on its main button, and Enter presses that button. When it asks whether to delete something for good, Enter means "Cancel". Afterwards you are back at the button you came from.
- **Menus with the keyboard:** After Enter or Esc, Tab goes on from the menu instead of from the top of the window.
- **Easier to see and hear:** An open choice keeps its border, what is selected in a menu stands out clearly, the bar of a download also shows how far it still has to go, and screen readers also name checkboxes in rows without a label.
- **Clearer messages when updating:** When the site the updates come from has a problem, the notice now says so instead of asking about the internet connection. If a search or an update breaks off unexpectedly, the window says so in plain words.
- **The windows "About", "What is new?" and "Install another version":** They always show a scroll bar when there is more to see, and in very small program windows they no longer reach beyond the edge.
- **Settings:** They are saved even when several windows save at once on a very busy computer.
- **Updating with several windows:** If an update cannot be installed because another window of the program is still open, the message now says so and names the next step. Two windows installing at the same time no longer get in each other's way.
- **Updates and virus scanners:** If a virus scanner holds the new version for a moment, the update waits instead of giving up. If it does not work out in the end, the version before comes back, and if even that fails, the window says that the program has to be downloaded again.
- **"About" and "What is new?":** They stay open when opened from the menu with Enter held down. Closed with the keyboard, they take you back to where you were.
- **Update windows with the keyboard:** Closing "What is new?" with Enter and pressing it once more no longer installs by accident the new version whose window has just appeared. If that window comes up after the start while you are still typing, this no longer sets anything off either: apart from Esc, no key works in it until you have pressed nothing for a second.
- **Keyboard easier to follow:** Buttons and checkboxes you reach with Tab or the arrow keys now have a clear border, and so do entries in open choice lists and "Show the licence text" in the window "About". Links are underlined as before.

## Für Entwickler

- Release: Der PR mit den gesammelten Neuerungen wird wieder von selbst gemergt, und jede Datei bekommt einen signierten Nachweis, aus welchem Lauf sie stammt.

## Neu in 0.3.2

- **Über:** Als Autoren des Originalprogramms von 2009 stehen dort jetzt nur noch die im Zitat genannten, Karsten Hiller et al.

## New in 0.3.2

- **About:** The authors of the original program of 2009 are now only those named in the citation, Karsten Hiller et al.

## Neu in 0.3.1

- **Schneller bei vielen Läufen:** Läufe öffnen sich schneller und mit weniger Arbeitsspeicher. Auch die Batch-Tabelle, Plots mit vielen Läufen und der Export der MIDs sind deutlich schneller.
- **Besser lesbar:** Hinweise, Warnungen, Trefferfarben und Kästchen heben sich hell und dunkel deutlicher ab. Namen und m/z-Werte in den Plots sind größer und überdecken sich nicht mehr, und die Zahlen an den Achsen sind nicht mehr blass.
- **Laufliste:** Sie zeigt mehr Läufe auf einmal.
- **Lange Listen und Namen:** Tab geht jetzt durch alle Substanzen im Bibliothekseditor und alle Läufe der Replikatgruppen, nicht nur durch die sichtbaren. Lange Substanznamen bleiben in ihrer Zeile; der ganze Name steht im Hinweis. Das Gruppenfeld bleibt auch bei langen Dateinamen erreichbar.
- **Sicheres Speichern:** Geht beim Speichern etwas schief, bleibt die bisherige Datei fast immer erhalten.
- **Beschädigte Dateien:** Das Programm sagt, was nicht stimmt, statt sich zu beenden.
- **Pfeiltasten:** Ist ein Feld oder Knopf ausgewählt, wechseln sie nicht mehr nebenbei den Scan oder die Komponente. Mit Escape gelten sie wieder für den Plot.
- **Isotopomerverteilung (MID):** Die MID-Bestimmung lässt sich jetzt auch dann sofort abbrechen, wenn ein Fragment sehr viele Ionen hat. Wo kein Mittelwert möglich ist, steht ein Strich statt 0.0000.
- **CSV für Excel:** Auch in der Ergebnisliste und der Statistik wird ein Name, der mit = beginnt, nicht mehr als Formel gelesen.
- **Datenschutz:** Importierte Bibliotheken merken sich nur den Dateinamen ihrer Quelle, nicht mehr den Ordner. Das Handbuch erklärt, was das Programm speichert und wann es ins Internet geht.
- **`md-cli`:** Alte Ergebnisse werden erst nach dem Scan ersetzt und Eingabedateien nie überschrieben. Ist kein Lauf lesbar, entsteht keine leere Tabelle mehr. Neu ist `--version`, und unter Windows geht `*.cdf`.

## New in 0.3.1

- **Faster with many runs:** Runs open faster and need less memory. The batch table, plots with many runs and the export of MIDs are much faster too.
- **Easier to read:** Hints, warnings, hit colours and checkboxes stand out more clearly in light and dark. Names and m/z values in the plots are larger and no longer cover each other, and the numbers on the axes are no longer faint.
- **List of runs:** It shows more runs at once.
- **Long lists and names:** Tab now goes through all substances in the library editor and all runs of the replicate groups, not only the visible ones. Long substance names stay in their row; hovering shows the whole name. The group field stays within reach even with long file names.
- **Safe saving:** If something goes wrong while saving, the previous file is almost always kept.
- **Damaged files:** The program says what is wrong instead of closing.
- **Arrow keys:** While a field or button is selected, they no longer change the scan or the component as well. Escape gives them back to the plot.
- **Mass isotopomer distributions (MID):** MID determination can now be cancelled at once even when a fragment has very many ions. Where no mean is possible, there is a dash instead of 0.0000.
- **CSV for Excel:** In the result list and the statistics too, a name that starts with = is no longer read as a formula.
- **Privacy:** Imported libraries keep only the file name of their source, no longer the folder. The manual explains what the program saves and when it goes online.
- **`md-cli`:** Old results are replaced only after the scan, and input files are never overwritten. If no run can be read, there is no empty table any more. New is `--version`, and `*.cdf` works on Windows.

## Neu in 0.3.0

- **Was ist neu:** Die Neuerungen aller Versionen stehen jetzt in einem großen Fenster im Programm. Ein Link darunter führt zu den Versionen im Internet.

## New in 0.3.0

- **What is new:** What changed in every version is now shown in a large window inside the program. A link below it leads to the versions on the web.

## Für Entwickler

- Der Menüpunkt „Was ist neu?“ öffnet das Fenster aus `rust_bausteine::update` statt der Seite auf GitHub.

## Neu in 0.2.6

- **Kleine Fenster:** Passt ein Menü nicht ins Fenster, verdeckt es die Menüleiste nicht mehr. Mausrad und Pfeiltasten rollen bis zum letzten Eintrag.
- Kleine Verbesserungen im Hintergrund

## New in 0.2.6

- **Small windows:** A menu that does not fit into the window no longer covers the menu bar. The mouse wheel and the arrow keys scroll to its last entry.
- Small improvements behind the scenes

## Neu in 0.2.5

- **Schneller da, weniger Arbeitsspeicher:** Das Fenster öffnet sich schneller, und das Programm braucht deutlich weniger Arbeitsspeicher.
- **Titelleiste:** Sie behält unter Windows ihre Farbe, auch wenn sich in Windows eine Einstellung ändert.
- Kleine Verbesserungen im Hintergrund
- **Updates:** Reißt die Verbindung ab, meldet das Programm es nach 15 Sekunden, statt bis zu einer halben Stunde zu warten.
- **Neuerungen:** Die Stichworte im Update-Fenster sind fett und so schneller zu finden.
- **Vorlesen:** Wird das Fenster mit allen Versionen vorgelesen, nennt jeder Knopf seine Version.
- **Kleine Fenster:** Die Knöpfe im Über-Fenster werden nicht mehr abgeschnitten, und die Tabulatortaste rollt dort zu allem, was sie erreicht.
- **Ränder:** Leere Kästchen, Felder und Knöpfe heben sich deutlicher vom Hintergrund ab.
- **Fedora, openSUSE und Arch:** Dateinamen in weiteren Schriften, etwa Georgisch, erscheinen auch dort, wenn DejaVu installiert ist.
- **Kästchen in Menüs:** Leere Kästchen und Auswahlpunkte sind in Menüs wieder zu sehen.

## New in 0.2.5

- **Opens faster, less memory:** The window opens faster, and the program needs much less memory.
- **Title bar:** On Windows it keeps its colour, even when a setting changes in Windows.
- Small improvements behind the scenes
- **Updates:** When the connection breaks off, the program says so after 15 seconds instead of waiting for up to half an hour.
- **What is new:** The key words in the update window are bold and quicker to find.
- **Screen readers:** In the window with all versions, every button says which version it installs.
- **Small windows:** The buttons of the About window are no longer cut off, and the Tab key scrolls to everything it reaches there.
- **Borders:** Empty checkboxes, fields and buttons stand out more clearly from the background.
- **Fedora, openSUSE and Arch:** File names in further scripts such as Georgian show there too when DejaVu is installed.
- **Checkboxes in menus:** Empty checkboxes and option buttons can be seen in menus again.

## Für Entwickler

- Der gemeinsame Ablauf und die Bibliothek sind auf rust-bausteine 0.4.6.
- Nummer und Neuerungen vergibt der gemeinsame Ablauf beim Release.

## New in 0.2.4

- **Update with progress:** While a new version loads, you see how far it is, and you can cancel.
- **Setup instead of an MSI:** The installer is now `MetaboliteDetector-Setup.exe`. An installed app changes over by itself with its next updates.
- **Earlier versions at hand:** **Help → Install another version…** goes straight to the list.
- **Notice about new versions:** When there is a new version, a window about it opens once after the start.
- **Statistics window:** It no longer grows by itself, and the sample table no longer covers other rows.

## New in 0.2.3

- **New logo:** The app now has its own icon: in the window, the taskbar, on the desktop, in the Start menu and in the list of installed apps. The About window shows it too.

## New in 0.2.2

- **See why an update is worth it:** The update window now lists what changed since your version.
- **Never miss an update:** If there is a new version, a button appears in the menu bar and stays until you install it.
- **Go back if needed:** **Help → Check for updates…** can also install an earlier version. If you installed the app with the `.msi` file, you can go back to 0.2.2 at the earliest. If a new version does not start, the portable app and the Linux app bring back the previous one by themselves.
- **Works behind company networks:** The update search now accepts the certificates of proxies and virus scanners.
- **About window:** It now has links for reporting a problem, for all licences and for the paper to cite.
