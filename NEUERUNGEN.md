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
