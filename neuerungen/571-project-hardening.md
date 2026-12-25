## Neu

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

## New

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
