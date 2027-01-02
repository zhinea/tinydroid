# Privacy

Tinydroid has no account and no ads. Apps and their data are in the folder `storage` on your computer.

## Statistics

The packages from [Releases](https://github.com/zhinea/tinydroid/releases) report once a day how well Tinydroid ran, which apps crashed, and what kind of computer it runs on. This helps us fix problems. The home screen says so once, and nothing is sent before you have closed that notice.

### How to turn them off

- Open Settings on the home screen and turn off "Send statistics". This also deletes the random ID and everything that was waiting to be sent.
- With `--no-stats` or `--no-telemetry` nothing is written down or sent in that run.
- Version 0.11.4 asked first. If you said no there, statistics stay off.
- If you build Tinydroid yourself, it has no key for PostHog, so it never sends any.

### What is sent

After you have used an app, one event `day`. It has the random ID. That is made when you close the notice, or was made when you agreed in 0.11.4, and it stays the same until you turn statistics off.

| Field | Example | What it is |
|---|---|---|
| `version` | `0.11.5` | the version of Tinydroid |
| `system` | `windows` | `windows` or `linux` |
| `ram_mb` | `61` | the most RAM that Tinydroid used, in MB |
| `fps` | `58` | frames per second while something on the screen was moving; missing if nothing did |
| `crashes` | `3` | how many times an app or Tinydroid crashed |
| `os` | `Windows 10.0.22631` | the system with its version; on Linux the name of the distribution, such as `ubuntu 24.04` |
| `pc_ram_gb` | `16` | the RAM of the computer, in GB |
| `cpu` | `AMD Ryzen 5 5600 6-Core Processor` | the name of the processor |
| `threads` | `12` | how many threads it has |
| `arch` | `x86_64` | its kind: `x86_64` or `arm64` |
| `gpu` | `NVIDIA GeForce RTX 3060 PCIe SSE2` | the name of the graphics card; missing unless a game has used it |

And one event `crash` for each different crash, at most 20. It has the same `version`, `system`, `os`, `pc_ram_gb`, `cpu`, `threads`, `arch` and `gpu`, and:

| Field | Example | What it is |
|---|---|---|
| `app` | `org.example.reader` | the package name of the app that crashed, or `tinydroid` if it was the home screen or no app was open |
| `app_version` | `2.4.1` | the version of that app |
| `kind` | `java.lang.IllegalStateException` | the kind of error: a Java exception, a signal such as `SIGSEGV`, `exit` with the code that the app or Tinydroid ended with, `panic` for an error in Tinydroid's own code, `stuck` if the app no longer responded, `unknown` if Tinydroid cannot tell |
| `at` | `org.example.reader.Page.open:120` | up to three places in the code of the app, of Android or of Tinydroid; empty if they are not known |
| `times` | `2` | how many times this happened |

A crash report does not carry the random ID. It has a number of its own, and of the time only the day.

This is a whole message:

    {"created_at": "2026-12-29T07:00:00.123Z", "batch": [
      {"event": "day", "uuid": "(number of this event)", "distinct_id": "(the random ID)", "timestamp": "2026-12-29T07:00:00.123Z",
       "options": {"process_person_profile": false},
       "properties": {"version": "0.11.5", "system": "windows", "ram_mb": 61, "fps": 58, "crashes": 2,
         "os": "Windows 10.0.22631", "pc_ram_gb": 16, "cpu": "AMD Ryzen 5 5600 6-Core Processor", "threads": 12, "arch": "x86_64",
         "$ip": "0.0.0.0", "$geoip_disable": true}},
      {"event": "crash", "uuid": "(number of this event)", "distinct_id": "(a random number, only for this event)", "timestamp": "2026-12-28T12:00:00Z",
       "options": {"process_person_profile": false},
       "properties": {"app": "org.example.reader", "app_version": "2.4.1", "kind": "java.lang.IllegalStateException",
         "at": "org.example.reader.Page.open:120 org.example.reader.Main.onCreate:41 android.app.Activity.performCreate:8000", "times": 2,
         "version": "0.11.5", "system": "windows",
         "os": "Windows 10.0.22631", "pc_ram_gb": 16, "cpu": "AMD Ryzen 5 5600 6-Core Processor", "threads": 12, "arch": "x86_64",
         "$ip": "0.0.0.0", "$geoip_disable": true}}]}

### What is not sent

- the message of an error, because it can contain a name or a link
- which apps you have or use: only one that crashed is named, and then only as above
- anything about an app that you are developing (`android:debuggable`), except that it counts in `crashes`
- your accounts and files, what you type and what you see
- the name of your computer or of its user, serial numbers, addresses, folders or your language

Until it is sent, all of this waits in the file `storage/data/system/tally`, which you can read. Apps cannot.

### Where it goes

The messages go to [PostHog](https://posthog.com), a service for statistics, on servers in the USA. Like every server that you connect to, theirs sees the IP address of your computer. Our messages name 0.0.0.0 instead, ask PostHog not to look up a place for it, and our project there is set to discard addresses.

The code for this is in [Stats.java](../java/tinydroid/Stats.java), [tally.rs](../host/src/tally.rs) and [fall.rs](../core/src/fall.rs).

## Apps

When you choose Update Tinydroid in the settings, and only then, GitHub is asked for the newest release, which is downloaded from there. GitHub sees the IP address of your computer.

Apps that you install use the network as they would on a phone. What they send is up to them.
