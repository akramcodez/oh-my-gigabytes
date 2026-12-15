import Link from "next/link";
import { ViewTransition } from "react";
import CopyCommand from "@/components/CopyCommand";
import Downloads from "@/components/Downloads";
import Sponsors from "@/components/Sponsors";
import SponsorDialog from "@/components/SponsorDialog";
import TopBar from "@/components/TopBar";
import { starCount } from "@/lib/github";
import { totalDownloads } from "@/lib/npm";
import KeyNav from "@/components/KeyNav";
import Terminal from "@/components/Terminal";
import SiteFooter from "@/components/SiteFooter";
import { LuGithub } from "react-icons/lu";
import { DESCRIPTION, INSTALL, NAME, NPM, PERSON, REPO, SHOW_SPONSORS, SITE, VERSION, WEBSITE, X_URL, doc } from "@/lib/site";

const SCHEMA = {
  "@context": "https://schema.org",
  "@graph": [
    WEBSITE,
    PERSON,
    {
      "@type": "SoftwareApplication",
      "@id": `${SITE}/#software`,
      name: NAME,
      alternateName: ["OMG", "Oh My Gigabytes", "oh-my-gigabytes"],
      author: { "@id": PERSON["@id"] },
      description: DESCRIPTION,
      url: SITE,
      downloadUrl: NPM,
      codeRepository: REPO,
      sameAs: [REPO, NPM, X_URL],
      softwareVersion: VERSION,
      applicationCategory: "DeveloperApplication",
      operatingSystem: "macOS, Linux, Windows",
      license: ["https://spdx.org/licenses/MIT.html", "https://spdx.org/licenses/Apache-2.0.html"],
      isAccessibleForFree: true,
      offers: { "@type": "Offer", price: "0", priceCurrency: "USD" },
    },
  ],
};

const NAV = [
  { id: "how", label: "how it works" },
  { id: "finds", label: "what it finds" },
  { id: "keys", label: "keys" },
  { id: "safety", label: "safety" },
  { id: "platforms", label: "platforms" },
  { id: "faq", label: "faq" },
];

const STEPS = [
  {
    title: "Scan",
    cmd: "omg scan",
    body: "Walks your home folder and stores names, sizes and times in a local SQLite index. File contents are not read. The one exception: to judge an old Git clone, it reads Git's own config, branch references and index. Nothing is uploaded.",
  },
  {
    title: "Explain",
    cmd: "omg findings",
    body: "Every candidate comes with the rule that matched, the evidence, what regenerates it and its warnings. Folders omg cannot read show as unknown, never as empty.",
  },
  {
    title: "Review",
    cmd: "4  OMG Trash",
    body: "Suggestions land in OMG Trash, a saved list. Nothing moves. Press u to keep something, or space in Browse and Findings to add more.",
  },
  {
    title: "Confirm",
    cmd: "d  /  D",
    body: "\"Are you sure?\" shows the exact paths and sizes, with Cancel as the default. Each item is re-checked just before it is removed, and skipped if it changed. Or turn on auto delete once, and omg removes what stays unchanged in the list for the period you pick.",
  },
];

const FINDS: { title: string; tag: string; body: string; note?: string }[] = [
  {
    title: "Package caches",
    tag: "package_caches",
    body: "npm, npx, pnpm, Yarn, Bun, pip, uv, conda, Cargo, Go, Gradle and its old distributions, Maven, Ivy, Coursier, NuGet, pub, Homebrew, Deno, CocoaPods, Composer, Terraform, minikube, Julia, ccache, sccache, pre-commit, Electron, node-gyp, Cypress, Playwright and Puppeteer.",
  },
  {
    title: "Build output",
    tag: "build_artifacts",
    body: "Build output and dependencies beside the project file that made them: Rust, Node and Next.js, Nuxt, SvelteKit, Gatsby, Gradle and Kotlin, Maven, sbt, Clojure, .NET, PHP, Ruby, R, Elixir, OCaml, Haskell, Swift, CocoaPods, Flutter, Zig, CMake, vcpkg, Terraform, Unity, Unreal, Godot and Python virtualenvs of any name, plus Xcode DerivedData. Also test coverage, Vite and nyc caches, Visual Studio .vs, Carthage and SwiftPM builds, a custom CARGO_TARGET_DIR and dist or build folders of monorepo packages. Each says when the project was last worked on; output of a project touched this week is suggested only from 500 MB.",
  },
  {
    title: "Unused Git clones",
    tag: "unused_clones",
    body: "Untouched for 30 days, every branch equal to the remote, no local commits or stashes, and every file matching Git's own index exactly: same files, sizes and times, nothing extra. Git itself is never run.",
    note: "never taken by omg clean",
  },
  {
    title: "Old tool versions",
    tag: "old_tool_versions",
    body: "Older nvm, pyenv and rustup versions of the same line, older JetBrains IDE and Android Studio versions, and older VS Code and Cursor extension versions, once the newer one has settled.",
  },
  {
    title: "Unused toolchains",
    tag: "unused_toolchains",
    body: "rustup, nvm, pyenv, SDKMAN! and the Android SDK, unchanged for 5 months with no build of that language in that time.",
  },
  {
    title: "Unused app data",
    tag: "unused_apps",
    body: "Application data folders of 1 GB or more with nothing changed for 5 months, and never one with a database or key inside. Auto delete never takes them.",
    note: "settings and sign-ins go with it",
  },
  {
    title: "App and IDE caches",
    tag: "app_caches",
    body: "App caches of 50 MB or more in ~/Library/Caches, named cache folders inside application data, JetBrains IDE caches, iOS device support files and Simulator caches.",
  },
  {
    title: "Large application data",
    tag: "app_data",
    body: "Other items of 100 MB or more inside an app's data folder, so you can see what the app keeps there. Auto delete never takes them.",
    note: "check what the app keeps there first",
  },
  {
    title: "Logs and temp files",
    tag: "logs_and_temp",
    body: "On macOS and Windows: logs, crash dumps and temporary files of 1 MB or more, unchanged for 7 days.",
  },
  {
    title: "Coding agent sessions",
    tag: "session_history",
    body: "Claude Code, Codex, Pi, GitHub Copilot CLI, Cursor CLI and Gemini CLI sessions of 1 MB or more, unchanged for 7 days. New tools can be added by a signed catalog rule.",
    note: "your own history",
  },
  {
    title: "Older copies of builds",
    tag: "duplicates",
    body: "Release and build folders whose files a newer sibling also has, version numbers aside. The newest copy is never listed.",
  },
  {
    title: "Developer data",
    tag: "developer_data",
    body: "Simulator devices, Android emulators and system images, SDKs, Go modules, conda environments unused for 3 months and, on macOS, Xcode archives.",
    note: "your own data",
  },
  {
    title: "Data of removed apps",
    tag: "app_leftovers",
    body: "On macOS: Library folders unchanged for 3 months whose app is no longer in Applications, judged by folder names only.",
  },
  {
    title: "Fast growth",
    tag: "growth",
    body: "Folders that grew by 256 MB or more since the scan before and nothing else explains. omg unexplained lists the biggest space no finding covers.",
  },
  {
    title: "Old installers",
    tag: "old_downloads",
    body: "Disk images, installers and archives of 10 MB or more in Downloads, unchanged for 30 days. Disk images (.dmg) are listed but stay protected.",
  },
  {
    title: "Old videos",
    tag: "old_media",
    body: "Videos and screen recordings of 10 MB or more in your own folders, unchanged for 90 days. Auto delete never takes them.",
    note: "may be the only copy",
  },
  {
    title: "Duplicate files",
    tag: "duplicate_files",
    body: "Copies of a download with the same size and name, such as report (1).zip. One copy is always kept. Names and sizes are compared, not contents, so open both first.",
  },
  {
    title: "Coding agent worktrees",
    tag: "agent_worktrees",
    body: "Git worktrees that Claude Code, Codex, Cursor and Gemini CLI left behind, unchanged for 30 days. Commit or push anything you still want first.",
  },
  {
    title: "Stores no rule knows",
    tag: "unrecognized",
    body: "Big old folders in a tool's own area that look like a cache, log or history store. omg catalog draft turns one into a rule.",
  },
  {
    title: "Docker data",
    tag: "omg docker clean",
    body: "Asks your local Docker engine for dangling images older than 7 days and build cache unused for 30. Docker removes exactly those, one by one, without force.",
    note: "volumes and running containers untouched",
  },
  {
    title: "Downloaded models",
    tag: "ml_models",
    body: "Hugging Face, Ollama and LM Studio folders. File times cannot tell when a model was last used, so take out the ones you still need; auto delete leaves models alone without a second permission.",
  },
  {
    title: "Large files",
    tag: "large_files",
    body: "Big files, for you to look at. Size alone is not evidence that a file is unwanted, so check each one; auto delete never takes them.",
  },
  {
    title: "What grew",
    tag: "omg grew",
    body: "Names the folders that grew between your last two scans, so you can see which cache or project keeps growing.",
  },
];

const KEYS: [string, string][] = [
  ["1", "Overview: disk use and the biggest folders"],
  ["2", "Browse: folders by size"],
  ["3", "Findings: what can be cleaned and why"],
  ["4", "OMG Trash: what you or the scan picked"],
  ["5", "Deleted: what was removed, and by whom"],
  ["↑ ↓  j k", "move"],
  ["⏎  ⌫", "open, go back"],
  ["␣", "add to or remove from OMG Trash"],
  ["u", "remove from the list"],
  ["K", "keep an item out of auto delete"],
  ["d", "delete the selected item"],
  ["D", "delete everything listed"],
  ["r", "scan again"],
  ["m  ?  q", "options, all keys, quit"],
];

const COMMANDS: [string, string][] = [
  ['omg scan --root "$HOME" --accept-gaps', "index your home folder without opening the interface"],
  ["omg", "the interface"],
  ["omg web", "the same interface in your browser, on 127.0.0.1 only"],
  ["omg status", "totals, freed so far, and how much space omg itself uses"],
  ["omg tree ~/code", "folder sizes under a path"],
  ["omg findings", "what can be cleaned, with explanations, as JSON"],
  ["omg grew", "which folders grew since the scan before"],
  ["omg unexplained", "the biggest folders no finding explains"],
  ["omg clean --category logs_and_temp --older-than 14d", "list a selection and its fingerprint; add --confirm <fingerprint> to delete exactly that"],
  ["omg trash --add ~/old-project", "add a path to OMG Trash from the shell (--remove takes it out)"],
  ["omg auto-delete on --every 7", "after a typed yes, delete what stayed unchanged in OMG Trash for 7 days (also 1, 30 or 180)"],
  ["omg auto-delete status --items", "why each item is due, waiting or kept"],
  ["omg docker clean", "unused Docker data, through Docker itself"],
  ["omg schedule enable --hour 12", "macOS and Windows: a daily scan that never deletes (Linux: omg start)"],
  ["omg doctor", "read-only health check"],
];

const NEVER = [
  "Anything outside your home folder",
  ".ssh, .gnupg, .aws and other credential folders",
  "Key, credential, database and disk image files in a bulk delete (their folder can go on its own, after a second confirmation that lists them)",
  ".git folders and active Git repositories",
  "Cloud-synced folders",
  "Container and VM disks (.colima, Docker Desktop)",
  "Docker volumes and running containers",
  "On macOS: iCloud placeholders, locked files, app bundles and ~/Library itself",
];

const RULES = [
  "Links are never followed, and scans stop at mount boundaries.",
  "Protection rules run separately from the finding catalog. A catalog rule can only explain, never grant a delete.",
  "Every delete is a plan you confirm. Before removing each item omg checks it is still the same file, and skips it if not.",
  "Whole projects and an app's data are deleted only after you confirm them in the interface, never by omg clean.",
  "Auto delete is off until you turn it on. It takes only items that waited the whole period in OMG Trash without changing, runs on mains power by default, needs a second permission for repositories, app data, toolchains, models and old downloads, never takes large files, videos, duplicate files or application data items, and stops the moment you turn it off.",
  "No telemetry. Notifications and default diagnostics never contain paths or file names.",
  "The npm package runs no install scripts and downloads nothing. Every launch re-verifies the binary against an Ed25519-signed manifest.",
];

const PLATFORMS = [
  { os: "Linux", detail: "x86_64, ARM64 · glibc 2.28+, kernel 5.6+", scans: "ext4, XFS, Btrfs, tmpfs", deletes: "ext4, Btrfs, tmpfs", note: "Not musl. Optional background scan service." },
  { os: "macOS", detail: "15 or newer · Apple silicon", scans: "APFS, HFS+, exFAT, FAT", deletes: "APFS", note: "No Intel Macs. Allow your terminal in Privacy & Security to scan Desktop, Documents and Downloads." },
  { os: "Windows", detail: "Windows 11 x64", scans: "NTFS, ReFS", deletes: "NTFS", note: "FAT32 and exFAT are refused." },
];

const FAQ: { q: string; a: React.ReactNode }[] = [
  {
    q: "Is everything it suggests safe to delete?",
    a: "No tool can promise that. Suggestions are rules applied to file metadata: a cache can be downloaded again, but rebuilding takes time. Since 0.3.0 the list also holds things nothing recreates, such as large files and old videos, and the app data and toolchain rules judge by the newest change time, not by last use. Read the list in OMG Trash before you confirm. Delete is permanent.",
  },
  {
    q: "Does OMG Trash move my files?",
    a: "No. It is a saved list of paths. Nothing moves until you press d or D and choose \"Yes, delete permanently\", or until you turn on auto delete, which removes only what stayed unchanged in the list for the period you chose. OMG does not use the system trash in this release, so there is no undo.",
  },
  {
    q: "Does anything leave my machine?",
    a: "Nothing about your files does. The index is a SQLite file in a private state folder on your machine. There is no telemetry, and the Docker feature talks only to a local engine. The update check sends only the package name to your npm registry, and you can turn it off.",
  },
  {
    q: "Can I script it?",
    a: (
      <>
        Yes. Commands print JSON that follows a stable output schema: fields are added, never removed or renamed, and an unknown size is <code>null</code>, never <code>0</code>. <code>omg clean</code> deletes only with <code>--confirm</code> and the exact fingerprint of the selection it printed.
      </>
    ),
  },
  {
    q: "Can it scan in the background?",
    a: (
      <>
        On Linux, <code>omg start</code> runs an optional per-user service. On macOS and Windows, <code>omg schedule enable</code> registers a daily scan. Both only scan; neither deletes anything. Deleting in the background is a separate, opt-in feature: <code>omg auto-delete on</code> (or Auto delete in the <code>m</code> menu) asks for a typed yes, and <code>omg auto-delete off</code> withdraws it at once.
      </>
    ),
  },
  {
    q: "Why install it from npm?",
    a: "npm is how the signed native binary is shipped to all three systems. The package needs Node 22 or newer, runs no install scripts, downloads nothing and verifies the binary each time it starts.",
  },
  {
    q: "How do I update?",
    a: (
      <>
        Run <code>npm install -g oh-my-gigabytes@latest</code>. From 0.3.0 on, omg also asks npm at start whether a newer release exists, and Options (<code>m</code>) then offers the update. Set <code>OMG_NO_UPDATE_CHECK=1</code> to turn the check off.
      </>
    ),
  },
  {
    q: "What if the index gets damaged?",
    a: "omg refuses to use an index it cannot read and changes nothing. Move its state folder aside and scan again; you lose only the deletion history and trend samples.",
  },
];

export default async function Home() {
  const [stars, downloads] = await Promise.all([starCount(), totalDownloads()]);

  return (
    <>
      <a className="skip" href="#main">
        Skip to content
      </a>
      <script type="application/ld+json" dangerouslySetInnerHTML={{ __html: JSON.stringify(SCHEMA) }} />
      <KeyNav targets={NAV.map((n) => n.id)} />

      <div className="frame">
        <TopBar stars={stars} current="home" />

        <ViewTransition>
          <main id="main" tabIndex={-1}>
            <section id="top" className="hero">
              <p className="eyebrow">
                v{VERSION} &middot; macOS, Linux and Windows <Downloads initial={downloads} />
              </p>
              <h1>
                See where your disk went.
                <br />
                <em>Take it back on your terms.</em>
              </h1>
              <p className="lede">
                Oh My Gigabytes (OMG) is a free, open source disk space analyzer for developers, from the terminal. It finds the caches, build folders
                and old toolchains filling your disk, and deletes only what you confirm.
              </p>
              <div className="hero-actions">
                <CopyCommand command={INSTALL} />
                <a href={REPO} className="button">
                  <LuGithub aria-hidden="true" />
                  Source code
                </a>
              </div>
              <p className="fine">
                Node 22 or newer, then run <code>omg</code>. Linux, macOS 15+ on Apple silicon, Windows 11 x64.
              </p>
            </section>

            <div className="stage">
              <Terminal />
            </div>

            <ul className="facts" aria-label="At a glance">
              <li>
                <strong>Local only</strong>
                <span>A SQLite index on your machine. No telemetry, nothing uploaded.</span>
              </li>
              <li>
                <strong>Metadata, not contents</strong>
                <span>Names, sizes and times. Only Git&apos;s own config, refs and index are read, to judge old clones.</span>
              </li>
              <li>
                <strong>Nothing goes without your yes</strong>
                <span>Suggestions go to a list. Nothing moves until you confirm, or turn on auto delete for that list.</span>
              </li>
            </ul>

            <section id="how" className="section" tabIndex={-1} aria-labelledby="how-title">
              <SectionHead id="how-title" title="How it works" lead="Four steps. The last one is always yours." />
              <ol className="steps">
                {STEPS.map((step, i) => (
                  <li key={step.title}>
                    <span className="num">{String(i + 1).padStart(2, "0")}</span>
                    <h3>{step.title}</h3>
                    <code>{step.cmd}</code>
                    <p>{step.body}</p>
                  </li>
                ))}
              </ol>
            </section>

            <section id="finds" className="section" tabIndex={-1} aria-labelledby="finds-title">
              <SectionHead
                id="finds-title"
                title="What it finds"
                lead="Each finding is a fixed, reviewed rule with the evidence attached. After a scan, findings that are not protected are added to OMG Trash for you to review; you can turn that off."
              />
              <ul className="grid">
                {FINDS.map((f) => (
                  <li key={f.title}>
                    <code className="tag">{f.tag}</code>
                    <h3>{f.title}</h3>
                    <p>{f.body}</p>
                    {f.note && <p className="note">{f.note}</p>}
                  </li>
                ))}
              </ul>
            </section>

            <section id="keys" className="section" tabIndex={-1} aria-labelledby="keys-title">
              <SectionHead
                id="keys-title"
                title="Keyboard first"
                lead="Five views and a handful of keys. Everything also works as a command that prints JSON."
              />
              <div className="split">
                <dl className="keys">
                  {KEYS.map(([k, label]) => (
                    <div key={k}>
                      <dt>
                        {k.split("  ").map((part) => (
                          <kbd key={part}>{part}</kbd>
                        ))}
                      </dt>
                      <dd>{label}</dd>
                    </div>
                  ))}
                </dl>
                <ul className="commands">
                  {COMMANDS.map(([cmd, what]) => (
                    <li key={cmd}>
                      <code>
                        <span className="prompt" aria-hidden="true">
                          ${" "}
                        </span>
                        {cmd}
                      </code>
                      <span>{what}</span>
                    </li>
                  ))}
                  <li>
                    <Link href="/docs">Every command and option, explained</Link>
                  </li>
                </ul>
              </div>
            </section>

            <section id="safety" className="section" tabIndex={-1} aria-labelledby="safety-title">
              <SectionHead
                id="safety-title"
                title="What it never deletes"
                lead="These refusals live in the deletion code itself. No flag, setting or catalog rule turns them off."
              />
              <div className="split">
                <ul className="never">
                  {NEVER.map((item) => (
                    <li key={item}>{item}</li>
                  ))}
                </ul>
                <div>
                  <div className="warning" role="note">
                    <p className="warning-title">Delete is permanent</p>
                    <p>
                      OMG does not move files to the system trash and there is no undo. Freed space can be less than shown, because hard links,
                      APFS clones and snapshots share data.
                    </p>
                  </div>
                  <ul className="rules">
                    {RULES.map((rule) => (
                      <li key={rule}>{rule}</li>
                    ))}
                  </ul>
                </div>
              </div>
            </section>

            <section id="platforms" className="section" tabIndex={-1} aria-labelledby="platforms-title">
              <SectionHead
                id="platforms-title"
                title="Platforms"
                lead="Native scanning on all three. No platform is certified; the test records are in the repository."
              />
              <div className="table-wrap">
                <table className="platforms">
                  <thead>
                    <tr>
                      <th scope="col">System</th>
                      <th scope="col">Scans</th>
                      <th scope="col">Deletes on</th>
                      <th scope="col">Notes</th>
                    </tr>
                  </thead>
                  <tbody>
                    {PLATFORMS.map((p) => (
                      <tr key={p.os}>
                        <th scope="row">
                          {p.os}
                          <span>{p.detail}</span>
                        </th>
                        <td data-label="Scans">{p.scans}</td>
                        <td data-label="Deletes on">{p.deletes}</td>
                        <td data-label="Notes">{p.note}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
              <p className="fine pad">
                Not in this release: moving to the system trash, a background service on macOS or Windows, Authenticode
                signing, Apple notarization, Intel Macs, Windows on Arm and musl. Test records:{" "}
                <a href={doc("docs/linux-qualification.md")}>Linux</a>, <a href={doc("docs/macos-evidence.md")}>macOS</a>,{" "}
                <a href={doc("docs/windows-evidence.md")}>Windows</a>.
              </p>
            </section>

            <section id="faq" className="section" tabIndex={-1} aria-labelledby="faq-title">
              <SectionHead id="faq-title" title="Questions" />
              <div className="faq">
                {FAQ.map((item) => (
                  <details key={item.q}>
                    <summary>{item.q}</summary>
                    <div className="faq-answer">{item.a}</div>
                  </details>
                ))}
              </div>
            </section>

            {SHOW_SPONSORS && (
              <>
                <section id="sponsors" className="section" tabIndex={-1} aria-labelledby="sponsors-title">
                  <Sponsors />
                </section>
                <SponsorDialog />
              </>
            )}

            <section className="cta" aria-label="Install">
              <h2>
                Your gigabytes, <em>accounted for.</em>
              </h2>
              <CopyCommand command={INSTALL} />
            </section>
          </main>
        </ViewTransition>

        <SiteFooter />
      </div>
    </>
  );
}

function SectionHead({ id, title, lead, kicker }: { id: string; title: string; lead?: string; kicker?: string }) {
  return (
    <div className="section-head">
      {kicker && <p className="kicker">{kicker}</p>}
      <h2 id={id}>{title}</h2>
      {lead && <p className="section-lead">{lead}</p>}
    </div>
  );
}
