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
