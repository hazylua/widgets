# undertone

A small window that plays background noise and shows its spectrum. The noise is made as it plays, so it isn't a recording that loops.

- **Noises:** the sidebar lists White, Violet, Blue, Green, Pink and Brown. White is flat, Violet rises 6 dB per octave and Blue 3, Pink falls 3 and Brown 6. Green is loudest around 500 Hz.
- **Presets:** picking a noise plays it and opens its presets in place of the list. The arrow above them, or Escape, goes back. Each noise remembers the preset you last played until undertone quits.
  - **Every noise:** Plain. Soft cuts the treble of every noise but Brown, which has Deep for that and Bright for more treble.
  - **Violet, Blue and Green:** Swell rises and falls every 10 to 20 seconds.
  - **White:** Rain has drops over a steady hiss, and Stream bubbles.
  - **Pink:** Wind comes in gusts, and Fan has a low tone under moving air.
  - **Brown:** Waves swells like the sea, Airplane has the hum of an aircraft cabin, and Train knocks over the rail joints.
- **Volume:** the slider, or the scroll wheel anywhere in the window, 5% a notch.
- **Match sound and Cancel hum:** experiments against sounds you want to get rid of, see [below](#match-a-sound).
- **Fade at login:** none, or 10 seconds to 30 minutes. The round arrow plays the fade again from silence. Play and pause use a short fade.
- **Spectrum:** 40 bars from 30 Hz to 16 kHz. It follows the fade but not the volume, so the bars stay readable when the volume is low.
- **Start at login:** on from the first start. Turn it off in the settings. If you move the program, start it once from its new place.
- **Hiding:** the X hides the window and the noise goes on. Click the icon beside the clock to show it again, or start the program again. To quit, right-click that icon.

On a Linux desktop without tray icons, such as GNOME without an extension, the X minimizes the window instead.

Space plays and pauses. Settings are in `%APPDATA%\undertone` on Windows, in the `data` folder beside the portable version, and in `~/.config/undertone` on Linux.

## Match a sound

"Match sound" covers a sound, such as the bass of someone else's music or voices, with a steady noise in the same frequencies. While the sound is playing, it listens for ten seconds with the default microphone, with its own noise silent, and then plays the match. The match is kept until you listen again or reset the settings.

- It uses how loud each third of an octave is at the loud moments, between 28 Hz and 11 kHz. For a sound that comes and goes, it leaves out what's always there, such as the microphone's hiss.
- The noise has to be about as loud as the sound where you are. Small speakers may not manage deep bass, and no noise covers a vibration in the floor.
- The sound isn't saved or sent anywhere, only the 26 levels.

## Cancel a hum

"Cancel hum" plays the opposite of a steady hum, such as a transformer, a fan or an engine, so that the two cancel out. It needs a microphone beside your ear and speakers that can play the hum's pitch as loud as you hear it.

1. It listens for five seconds and picks up to four steady tones between 30 and 500 Hz.
2. It plays quiet test tones near each one for three seconds, to learn how your speakers sound at the microphone. The noise is silent during both steps.
3. It plays the opposite wave and keeps correcting it from what the microphone hears. The window shows how much quieter each tone is there.

- The hum only gets quieter around the microphone, within about a tenth of its wavelength: 30 cm at 100 Hz and 7 cm at 500 Hz. Elsewhere in the room it can get louder.
- Beats, voices and held notes change too fast for it.
- Turn off noise suppression for the microphone in the sound settings of your system. It removes the hum before undertone can hear it.
- It uses the default microphone and starts only when you press the button. What it hears isn't saved or sent anywhere.
- If a tone gets louder, or doesn't get quieter, it starts again, and stops after three tries.

## Updates

It looks for a newer release on GitHub when it starts and once a day. When there is one, a button beside the settings and an entry in the tray menu update it: it downloads the package, checks it against the SHA-256 that GitHub has for it, replaces the program where it is, installed or portable, and opens again as it was. The check sends nothing but a request to GitHub, and the settings turn it off.

undertone was called Brown noise until 0.1.1. Brown noise 0.1.1 updates itself to undertone and keeps its settings. To update from 0.1.0, run the new installer or unpack the new zip.
