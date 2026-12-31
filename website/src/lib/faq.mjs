// The questions on the landing page. The same texts go into its structured data, so both always say the same.
export const faq = [
  {
    q: 'Is Tinydroid an emulator?',
    a: 'No. There is no emulated computer and no Android kernel. It is a compatibility layer, like Wine, but for Android apps: the framework of Android 11 and the app run in one process, and system calls are answered by Tinydroid.',
    more: ['/docs/architecture', 'How it works'],
  },
  {
    q: 'Does it run every Android app?',
    a: 'No. It is experimental. Of 368 free apps from F-Droid, 169 do what they are for, 179 start but mostly want an account, a server or a second device before they show more, and 20 do not work.',
    more: ['/docs/apps', 'The list'],
  },
  {
    q: 'Does the Play Store work?',
    a: 'No. Google Play Services and the Play Store belong to Google and are not included, and nothing pretends to be them. Apps that need Google to sign in, to receive push messages, for maps or for purchases do not work, or only partly.',
    more: ['/docs/usage#what-tinydroid-does-not-do-and-why', 'What it does not do, and why'],
  },
  {
    q: 'Why does Windows warn about the download?',
    a: 'The program is not signed, so Windows may say that the publisher is unknown. Windows Defender may also report the ZIP, with a heuristic that often does so for new programs without a signature. You can read the source, build the program yourself, or have the file checked by a scanner of your choice.',
    more: ['/docs/usage#a-virus-warning', 'More about the warning'],
  },
  {
    q: 'Can I run more than one, or automate apps?',
    a: 'A computer runs one Tinydroid, and programs can tap, type and read the views only in apps that you are developing. Both are part of the source code, and no setting changes them.',
    more: ['/docs/usage#one-device-per-computer', 'One device per computer'],
  },
  {
    q: 'Does it send anything?',
    a: 'Once a day the packages report how well Tinydroid ran, which apps crashed, and what kind of computer it runs on. The home screen says so before anything is sent, and you can turn it off. If you build Tinydroid yourself, it sends nothing.',
    more: ['/docs/privacy', 'Every field that is sent'],
  },
  {
    q: 'Is there a Tinydroid token?',
    a: 'No. Tinydroid is not affiliated with any token, coin or crypto community. If anyone uses the name Tinydroid for one, it is not us. That includes the token on Solana.',
  },
];
