# undertone

A small window that plays background noise and shows its spectrum. The noise is made as it plays, so it isn't a recording that loops.

- **Brown:** Brown falls 6 dB per octave. Deep cuts more treble and Bright adds some back.
- **Colors:** Pink falls 3 dB per octave, White is flat, Blue rises 3 and Violet 6. Green is loudest around 500 Hz.
- **Nature:** Waves swells and falls every 10 to 20 seconds, Rain has drops over a steady hiss, Wind comes in gusts, and Stream bubbles.
- **Machines:** Plane has the hum of an aircraft cabin, Fan has a low tone under moving air, and Train knocks over the rail joints.
- **Fade at login:** none, or 10 seconds to 30 minutes. The round arrow plays the fade again from silence. Play and pause use a short fade.
- **Spectrum:** 40 bars from 30 Hz to 16 kHz. It follows the fade but not the volume, so the bars stay readable when the volume is low.
- **Start at login:** on from the first start. Turn it off in the settings. If you move the program, start it once from its new place.
- **Hiding:** the X hides the window and the noise goes on. Click the icon beside the clock to show it again, or start the program again. To quit, right-click that icon.

On a Linux desktop without tray icons, such as GNOME without an extension, the X minimizes the window instead.

Space plays and pauses. Settings are in `%APPDATA%\undertone` on Windows, in the `data` folder beside the portable version, and in `~/.config/undertone` on Linux.

## Updates

It looks for a newer release on GitHub when it starts and once a day. When there is one, a button beside the settings and an entry in the tray menu update it: it downloads the package, checks it against the SHA-256 that GitHub has for it, replaces the program where it is, installed or portable, and opens again as it was. The check sends nothing but a request to GitHub, and the settings turn it off.

undertone was called Brown noise until 0.1.1. Brown noise 0.1.1 updates itself to undertone and keeps its settings. To update from 0.1.0, run the new installer or unpack the new zip.
