<script>
  import { link, releases, repo, sponsors } from '../../site.config.mjs';
  import homeScreen from '../assets/home-screen.webp';
  import helloApp from '../assets/hello-app.webp';
  import { facts } from '../lib/facts.mjs';
  import { faq } from '../lib/faq.mjs';
  import Eyes from './Eyes.svelte';
  import Page from './Page.svelte';

  let { page, data, assets } = $props();
  const { works, limits, starts, fails } = facts.apps;
  const kinds = [
    ['works', works, 'work'],
    ['limits', limits, 'work, with limits'],
    ['starts', starts, 'start, but mostly want an account, a server or a second device'],
    ['fails', fails, 'do not work'],
  ];
  const before = (i) => kinds.slice(0, i).reduce((n, k) => n + k[1], 0);
</script>

<Page {page} {data} {assets}>
  <main id="content">
    <section class="wrap hero" aria-labelledby="hero">
      <div class="field">
        <div class="hero-text">
          <h1 id="hero">Run Android apps without running a phone</h1>
          <p>This blue area is the memory that Android Studio's emulator takes for one open app. The small square is Tinydroid with the same app.</p>
          <p class="actions">
            <a class="button" href={releases}>Download</a>
            <a class="button quiet" href={link('/docs/getting-started')}>Getting started</a>
          </p>
        </div>
        <p class="mass"><strong>2,962 MB</strong> Android Studio's emulator</p>
        <ul class="tiny">
          <li class="used"><span class="square" aria-hidden="true"></span><span><strong>25 MB</strong> Tinydroid in use, on average</span></li>
          <li class="same"><Eyes /><span><strong>6 MB</strong> Tinydroid</span></li>
        </ul>
      </div>
      <p class="scale">The areas are true to scale. <a href="#measured">What was measured</a></p>
    </section>

    <section class="wrap measured" id="measured" aria-labelledby="measured-head">
      <div class="measured-text">
        <h2 id="measured-head">One app, two ways to run it</h2>
        <p><a href="https://f-droid.org/packages/net.gsantner.markor/">Markor</a> from F-Droid, freshly installed, its first page open, and nobody touches it for 45 seconds. Both devices have Android 11.</p>
        <p>An app that somebody uses takes more: 25 MB on average over 84 open-source apps, Android included. Their highest moments are 42 MB on average, and 16 of them go above 50 MB for a moment, mostly games and Flutter apps.</p>
        <p><a href={link('/docs/usage#measurements')}>How this was measured, and how to repeat it</a></p>
      </div>
      <div class="table" role="region" tabindex="0" aria-label="Table: memory and disk">
        <table class="numbers">
          <thead><tr><td></td><th scope="col">Memory</th><th scope="col">System on the disk</th></tr></thead>
          <tbody>
            <tr><th scope="row">Emulator, with Google's apps</th><td>2,962 MB</td><td>3,284 MB</td></tr>
            <tr><th scope="row">Emulator, without them</th><td>2,506 MB</td><td>3,195 MB</td></tr>
            <tr class="ours"><th scope="row">Tinydroid</th><td>6 MB</td><td>120 MB</td></tr>
          </tbody>
        </table>
      </div>
    </section>

    <section class="wrap inside" aria-labelledby="inside-head">
      <figure>
        <img class="screen" src={homeScreen} width="540" height="645" loading="lazy" decoding="async"
          alt="The home screen of Tinydroid: a clock over drawn clouds, a bar that says 3 MB of RAM with a limit of 50 MB, and icons for Files, Settings and Open APK" />
        <figcaption>The upper part of the screen, version 0.11.5 on Linux. Its bar leaves out pages of files. With them the home screen takes 5 to 6 MB.</figcaption>
      </figure>
      <div class="inside-text">
        <h2 id="inside-head">It keeps what apps see, and leaves the phone away</h2>
        <p>An emulator runs a whole phone: a kernel, its drivers, some hundred processes. Tinydroid is not an emulator. It is a compatibility layer, like <a href="https://www.winehq.org">Wine</a>, but for Android apps.</p>
        <dl class="parts">
          <div><dt>One process</dt><dd>The framework of Android 11 runs on a virtual machine of our own, next to the app.</dd></div>
          <div><dt>No guest kernel</dt><dd>ARM64 libraries are translated to x86-64 while they run, and Tinydroid answers their system calls. Nothing has to be switched on in the BIOS.</dd></div>
          <div><dt>Services on demand</dt><dd>Windows, text, OpenGL ES and video decoders are written anew in Rust and Java. They take memory only when an app uses them.</dd></div>
          <div><dt>Packed memory</dt><dd>What nobody touches is packed after a moment, and unpacked when it is needed again.</dd></div>
        </dl>
        <p><a href={link('/docs/architecture')}>How Tinydroid works, with the source files</a></p>
      </div>
    </section>

    <section class="get" id="get" aria-labelledby="get-head">
      <div class="wrap get-grid">
        <div class="get-head">
          <h2 id="get-head">Get it</h2>
          <p>It is experimental, and free for personal use and for developers who work alone. Companies need a <a href="#license">paid license</a>.</p>
          <p class="actions"><a class="button" href={releases}>Releases on GitHub</a></p>
        </div>
        <div>
          <h3>Windows</h3>
          <p>64-bit, Windows 10 1803 or newer. Unpack the ZIP, start <code>tinydroid-v&lt;version&gt;.exe</code> and drag an APK into the window.</p>
          <p>The program is not signed, so Windows may warn about it. <a href={link('/docs/usage#a-virus-warning')}>Why, and how to check</a></p>
        </div>
        <div>
          <h3>Linux</h3>
          <p>x86-64, glibc 2.35 or newer. Unpack the archive, start it, and open <code>http://localhost:8080</code>.</p>
          <div class="code"><pre tabindex="0"><code>./tinydroid --serve 8080 --net</code></pre></div>
          <p>In the <a href={link('/docs/building#webassembly')}>browser</a> the same runtime works as WebAssembly, slower and without a network.</p>
        </div>
      </div>
    </section>

    <section class="wrap develop" aria-labelledby="develop-head">
      <div class="develop-text">
        <h2 id="develop-head">Your tools find it like any other device</h2>
        <div class="code"><pre tabindex="0"><code>adb connect localhost:5555
adb install app-debug.apk
adb logcat</code></pre></div>
        <p>Android Studio, Gradle, Flutter and React Native find the device once adb is connected. On Linux, start Tinydroid with <code>--adb</code> for that.</p>
        <p><code>logcat</code>, <code>am instrument</code>, <code>run-as</code>, <code>forward</code> and <code>reverse</code> work. Your app reaches the computer as <code>10.0.2.2</code>, as in the official emulator. A debugger (JDWP) is missing so far, and native code has to be built for arm64-v8a.</p>
        <ul class="ways">
          <li><a href={link('/docs/api')}>API reference</a><span>Options, scripts, console and adb</span></li>
          <li><a href={link('/docs/agents')}>For AI agents</a><span>Install, test and read logs from a coding agent</span></li>
        </ul>
      </div>
      <figure>
        <img class="screen" src={helloApp} width="540" height="750" loading="lazy" decoding="async"
          alt="A small test app in Tinydroid with a title bar, a text, a button, a checkbox, a switch, a slider and a text field" />
        <figcaption>The project's test app, with Android's own views</figcaption>
      </figure>
    </section>

    <section class="wrap tried" aria-labelledby="tried-head">
      <h2 id="tried-head">368 free apps were tried</h2>
      <svg class="share" viewBox="0 0 368 30" preserveAspectRatio="none" aria-hidden="true">
        {#each kinds as [kind, n], i}<rect class={kind} x={before(i)} width={n} height="30" />{/each}
      </svg>
      <ul class="legend">
        {#each kinds as [kind, n, text]}<li class={kind}><strong>{n}</strong> {text}</li>{/each}
      </ul>
      <div class="lists">
        <div>
          <h3>What is there</h3>
          <p>Apps made with Android's own views, Jetpack Compose, Flutter, React Native, web pages inside, or C and C++. OpenGL ES 3, video in H.264 and H.265, sound, files, the clipboard, split APKs and the network.</p>
          <p><a href={link('/docs/apps')}>All apps, with what was tried</a></p>
        </div>
        <div>
          <h3>What is not</h3>
          <p>Camera, Bluetooth, Google Play and everything that needs it, 32-bit libraries. Heavy 3D games stutter without a graphics card. Web pages inside apps need Chrome or Chromium on the computer.</p>
          <p><a href={link('/docs/usage#limitations')}>All limitations</a></p>
        </div>
      </div>
    </section>

    <section class="wrap one" aria-labelledby="one-head">
      <h2 id="one-head">One computer, one device</h2>
      <div class="one-text">
        <p class="lead">Tinydroid must not be used for botting, mass account creation, cheating or any other kind of abuse. It is for trying and developing apps, and these limits are part of the source code, not a setting:</p>
        <ul>
          <li>A computer runs one Tinydroid. Starting it again shows the window that is already open, or says on Linux that it is running.</li>
          <li><code>adb</code> and scripts can tap, type and read the views only in apps that you are developing.</li>
          <li>It has no replacement for Google's services and no root, and it says honestly that it is Tinydroid. Apps that insist on a certified phone will not run.</li>
        </ul>
        <p><a href={link('/docs/usage#what-tinydroid-does-not-do-and-why')}>The reasons</a></p>
      </div>
    </section>

    <section class="wrap license" id="license" aria-labelledby="license-head">
      <h2 id="license-head">Who pays, and who does not</h2>
      <div class="license-grid">
        <div>
          <h3>Free</h3>
          <ul>
            <li>Personal and other noncommercial use</li>
            <li>Developers who work alone, to develop and test their own apps, also if those cost money or earn some</li>
            <li>Charities, schools, universities, public research and the other organizations that the license names</li>
          </ul>
        </div>
        <div>
          <h3>Paid license</h3>
          <ul>
            <li>A company uses Tinydroid, whether the app that it works on is free or paid</li>
            <li>Tinydroid becomes a part or a feature of another product</li>
          </ul>
          <p>Write to <a href="mailto:fadla@biome.id">fadla@biome.id</a>, also if you are not sure.</p>
        </div>
        <div>
          <h3>Support</h3>
          <p>You can support the development through <a href={sponsors}>GitHub Sponsors</a>. A <a href="{repo}/issues">report about an app that fails</a>, or a repair, helps just as much.</p>
        </div>
      </div>
      <p class="caption">This is a summary. The <a href="{repo}/blob/main/LICENSE">license</a> and the <a href="{repo}/blob/main/NOTICE">notice</a> with the permission for developers are what counts.</p>
    </section>

    <section class="wrap faq" aria-labelledby="faq-head">
      <h2 id="faq-head">Questions</h2>
      <div class="faq-list">
        {#each faq as f}
          <div class="qa">
            <h3>{f.q}</h3>
            <p>{f.a}</p>
            {#if f.more}<p><a href={link(f.more[0])}>{f.more[1]}</a></p>{/if}
          </div>
        {/each}
      </div>
    </section>
  </main>
</Page>
