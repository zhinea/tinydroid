// The numbers of the landing page, and where they come from. `npm run check` looks for each of these texts in its file:
// if a document changes, the page has to change with it.
export const facts = {
  emulator: { mb: 2962, source: 'docs/usage.md', text: '| Emulator, image `google_apis` | 2,962 MB | 2,897 MB | 3,284 MB |' },
  plain: { mb: 2506, source: 'docs/usage.md', text: '| Emulator, image `aosp_atd` (without Google) | 2,506 MB | 2,489 MB | 3,195 MB |' },
  tinydroid: { mb: 6, source: 'docs/usage.md', text: '| Tinydroid | 6 MB | 5 to 6 MB | 120 MB, with the program |' },
  used: { mb: 25, source: 'docs/usage.md', text: '| 84 open-source apps from F-Droid in use, without a network, third start | 25 MB on average |' },
  peak: { mb: 42, source: 'docs/usage.md', text: '42 MB on average; 16 of them go above 50 MB for a moment, mostly games and Flutter apps' },
  how: { source: 'docs/usage.md', text: 'freshly installed, its first page open, nobody touches it for 45 seconds. Both devices have Android 11.' },
  host: { source: 'docs/usage.md', text: 'The emulator ran on Linux with KVM and without a window, as a Pixel with 1.5 GB.' },
  apps: { works: 152, limits: 17, starts: 179, fails: 20, source: 'docs/apps.md', text: '**152 work, 17 work with limits, 179 start' },
  tried: { source: 'docs/apps.md', text: '368 free apps from' },
};
