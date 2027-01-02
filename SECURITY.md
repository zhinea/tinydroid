# Security

Tinydroid runs apps you may not trust, so a hole in it matters. Please report one privately: on the page of this repository, **Security**, then **Report a vulnerability**. Do not open an issue for it.

Worth a report:

- An app reads or changes files of the computer that were not shared with it.
- An app gets at the data of another app, or gets a permission without a question.
- Somebody on the network reaches `adb` or the page of `--serve`. Both are for the local computer only.
- A file (APK, picture, video, font, web page) makes Tinydroid write where it should not.

Say which version it is, what you did and what happened. A small APK or file that shows it helps most.

Only the newest release gets repairs.

## What Tinydroid does and does not protect

Every file and every connection of an app goes through Tinydroid, so an ordinary app finds only its own data and what you share with it. With the network it also reaches what listens on this computer, as `10.0.2.2`, just as in the official emulator. Only `adb` and the page of `--serve` are closed to it. But the native code of an app lies in the same memory as Tinydroid itself, and there is no second wall behind that, such as a virtual machine or another user of the computer.

Treat an APK from an unknown source like a program from an unknown source: do not open it.
