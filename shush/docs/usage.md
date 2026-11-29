# Usage

## 1. Set up Shush

1. Open Shush. Under **Devices**, choose:
   - **Microphone**: your real microphone (headset or built-in). *Not* the virtual cable.
   - **Send cleaned audio to**: `CABLE Input (VB-Audio Virtual Cable)`.
   - **Headphones for monitoring** *(optional)*: your headphones.
2. Press the big power button. The status changes to **Active**, and the meter moves when you talk.

Shush warns you in amber if something looks wrong, for example if the microphone is the
virtual cable.

## 2. Use it in your meeting app

In **Zoom, Google Meet, Discord, Teams or OBS**, set the **microphone** to
`CABLE Output (VB-Audio Virtual Cable)`. Keep your **speakers** on your normal headphones.

Turn off the app's own noise suppression (Zoom: *Suppress background noise*; Meet:
*Noise cancellation*). Otherwise your voice is filtered twice and can sound muffled.

## 3. The window

| Control | What it does |
| --- | --- |
| Power button | Starts and stops Shush |
| Noise cancellation | Removes background noise with RNNoise. Turn it off to hear the unprocessed mic. |
| Hard reduce | Silences everything that isn't speech. Use it in very noisy rooms. **Sensitivity** sets how strict it is. Raise it if background noise leaks through; lower it if your words get clipped. |
| Level meter | Grey = what your mic hears. Colour = what other people hear. |
| Devices | Microphone, virtual cable and monitor pickers, **Hear myself**, and **Refresh devices** |
| Voice tuning | Input gain, output gain and a three-band EQ (bass 200 Hz, mid 1 kHz, treble 4 kHz) |
| Accent conversion | Experimental. See [accent-conversion.md](accent-conversion.md). |

**Hear myself** plays your cleaned voice in your headphones. Use headphones, or you will
get feedback. It is never switched on automatically at launch.

## 4. System tray

- Closing the window (X) or pressing **Hide to tray** keeps Shush running in the background.
  Windows may tuck the icon under the **^** near the clock.
- **Click** the tray icon for quick controls: Open Shush, Noise suppression, Hard reduce,
  Accent conversion, Quit. **Double-click** it to reopen the window.
- **Quit** (tray menu or the Quit button in the window) exits completely.

To keep the icon always visible: Settings > Personalization > Taskbar > *Other system tray icons*.

## 5. Settings

Shush saves your devices, sliders and whether it was running to
`%APPDATA%\Shush\settings.txt`, and restores them on the next launch (resuming
automatically if it was running). Delete that file to reset everything.

Command line: `shush.exe --tray` starts hidden in the tray.

## Troubleshooting

| Symptom | Likely cause and fix |
| --- | --- |
| Meters are flat | Microphone is set to the cable, or Windows blocks mic access. Pick your real mic and check Windows privacy settings. |
| Others can't hear me | Your meeting app isn't using `CABLE Output`, or *Send cleaned audio to* isn't `CABLE Input`. |
| I hear an echo or feedback | **Hear myself** is on without headphones, or your speakers are playing the call into your mic. |
| My voice sounds quiet or muffled | Raise **Input gain**, and check that both Shush and the meeting app aren't suppressing noise. |
| Words get cut off | Lower the **Sensitivity** of Hard reduce, or turn Hard reduce off. |
| System sounds disappear | `CABLE Input` became your Windows default playback device. Set it back to your speakers or headphones. |
