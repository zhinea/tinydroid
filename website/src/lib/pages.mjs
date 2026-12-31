// Every documentation page: where it is on the site, which file its text comes from, and what search engines read.
// A file of the repository appears here and nowhere else; its text is read when the site is built.
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

/** The website is always built from its own folder, the top of the repository is one above it. */
export const root = join(process.cwd(), '..');

const page = (path, source, nav, title, description) => ({ path, source, nav, title, description });

const releases = readdirSync(join(root, 'docs/releases'))
  .filter((f) => f.endsWith('.md'))
  .map((f) => f.slice(0, -3))
  .sort((a, b) => b.localeCompare(a, 'en', { numeric: true }))
  .map((v) => page(`/docs/releases/${v}`, `docs/releases/${v}.md`, v, `Tinydroid ${v.slice(1)} release notes`,
    `What changed in Tinydroid ${v.slice(1)}: the notes that were published with this release.`));

export const groups = [
  {
    name: 'Use it',
    pages: [
      page('/docs/getting-started', 'website/content/getting-started.md', 'Getting started', 'Getting started with Tinydroid on Windows, Linux and the web',
        'Download Tinydroid, start it on Windows or Linux, install an APK and turn the network on. What the computer needs, and what to try if something fails.'),
      page('/docs/usage', 'docs/usage.md', 'Usage', 'Tinydroid usage: options, adb, keys, graphics and limitations',
        'The full manual: installing apps, adb, all options, frame rate, keys for games, graphics, files, how the memory was measured, and what does not work.'),
      page('/docs/apps', 'docs/apps.md', 'Apps that were tried', 'Android apps that were tried with Tinydroid',
        '368 free apps from F-Droid with their versions: what was tried in each of them, which ones work, and why the others do not.'),
      page('/docs/privacy', 'docs/privacy.md', 'Privacy', 'Privacy: what Tinydroid sends, and how to turn it off',
        'Every field of the daily statistics and the crash reports, what is never sent, where it goes, and how to turn it off.'),
    ],
  },
  {
    name: 'Develop apps',
    pages: [
      page('/docs/api', 'website/content/api.md', 'API reference', 'Tinydroid API reference: options, scripts, console and adb',
        'Command line options, script commands, console commands, exit codes, what works of adb, network addresses such as 10.0.2.2, and environment variables.'),
      page('/docs/agents', 'website/content/agents.md', 'For AI agents', 'Tinydroid for AI coding agents: build, install, test, read logs',
        'How a coding agent installs, starts, drives and tests the Android app that it is developing, over adb or with a script, and reads the log.'),
    ],
  },
  {
    name: 'Work on Tinydroid',
    pages: [
      page('/docs/contributing', 'CONTRIBUTING.md', 'Contributing', 'Contributing to Tinydroid: reports, code, translations',
        'What helps most, how the code is written, how to translate Tinydroid, which tests to run before a pull request, and what is not accepted.'),
      page('/docs/building', 'docs/building.md', 'Building', 'Building Tinydroid from source',
        'From an empty Linux computer to the home screen: tools, the Android 11 system image, the Windows and WebAssembly versions, packages and releases.'),
      page('/docs/architecture', 'docs/architecture.md', 'Architecture', 'How Tinydroid works: architecture and source files',
        'One process instead of a phone: the virtual machine for DEX code, the ARM64 translator, packed memory, drawing, services, and where each part is.'),
      page('/docs/testing', 'docs/testing.md', 'Testing', 'Testing Tinydroid: suites, scripts and measurements',
        'How to run the tests, try an app with a script, add a test, and measure speed and memory before and after a change.'),
    ],
  },
  {
    name: 'The project',
    pages: [
      page('/docs/roadmap', 'docs/roadmap.md', 'Roadmap', 'Tinydroid roadmap: what is missing and where to help',
        'What is missing, what is wrong and not understood yet, what could be faster or smaller, and what will not come.'),
      page('/docs/security', 'SECURITY.md', 'Security', 'Reporting a security hole in Tinydroid',
        'How to report a hole privately, what is worth a report, and what Tinydroid does and does not protect.'),
      page('/docs/releases', null, 'Release notes', 'Tinydroid release notes',
        'The notes of all Tinydroid releases that have some, newest first, with links to the downloads on GitHub.'),
    ],
  },
];

for (const r of releases) r.parent = '/docs/releases';
export { releases };

export const home = {
  path: '/', title: 'Tinydroid: run Android apps in a few MB of RAM',
  description: 'Tinydroid runs Android 11 apps on Windows, Linux and in browsers without emulating a phone. One open app: 2,962 MB in the emulator, 6 MB here. In use: 25 MB on average.',
};
export const start = {
  path: '/docs', nav: 'Documentation', title: 'Tinydroid documentation',
  description: 'Manuals and references for Tinydroid: getting started, usage, options and adb, a page for AI agents, architecture, building, testing and release notes.',
};
export const missing = {
  path: '/404', title: 'Page not found | Tinydroid',
  description: 'There is no page at this address. The documentation and the start page of Tinydroid are still where they were.',
};

/** All pages with a text, in the order in which one would read them */
export const docs = [...groups.flatMap((g) => g.pages), ...releases];
/** All pages that search engines should know */
export const all = [home, start, ...docs];
export const bySource = new Map(docs.filter((p) => p.source).map((p) => [p.source, p]));

/** The markdown of a page. The notes of a release have no heading of their own, because GitHub shows one above them. */
export function textOf(page) {
  const text = readFileSync(join(root, page.source), 'utf8');
  return page.parent ? `# Tinydroid ${page.nav.slice(1)}\n\n${text}` : text;
}
