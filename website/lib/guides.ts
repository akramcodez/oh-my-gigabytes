export type Block = { h?: string; p?: string[]; code?: string; list?: string[]; see?: string[] };
export type Guide = { slug: string; title: string; description: string; summary: string; updated: string; related: string[]; blocks: Block[] };

export const GUIDES: Guide[] = [
  {
    slug: "find-what-is-using-disk-space",
    updated: "2026-12-09",
    title: "Find what is using your disk space from the terminal",
    description:
      "How to see which folders take the most disk space on macOS and Linux with df and du, and how to get the same answer faster with an explained, keyboard-driven view.",
    summary: "df, du and sort, and why a developer's disk fills up with caches.",
    related: ["clear-package-manager-caches", "delete-node-modules", "mac-system-data-storage"],
    blocks: [
      {
        p: [
          "When the disk is almost full, the first question is where the space went. The terminal can answer it without installing anything, and on a developer machine the answer is usually caches and build folders.",
        ],
      },
      { h: "How full is the disk?", p: ["df shows each volume's size and free space:"], code: "df -h" },
      {
        h: "Which folders are biggest?",
        p: [
          "du adds up a folder's size. Sorting the result puts the biggest last. Run it on your home folder first, then on whichever folder comes out on top, and repeat:",
        ],
        code: "du -sh ~/* ~/.[!.]* 2>/dev/null | sort -h | tail -20",
      },
      {
        p: [
          "Hidden folders matter here: ~/.npm, ~/.cache, ~/.cargo, ~/.gradle and ~/Library on macOS often hold more than everything you can see in Finder. du can take minutes on a big home folder, and it has to start over each time you look somewhere new.",
        ],
      },
      {
        h: "What usually fills a developer's disk",
        list: [
          "Package manager caches: npm, pnpm, Yarn, pip, uv, Cargo, Go, Gradle, Maven, Homebrew",
          "Build output: node_modules, target, .next, dist, virtualenvs, Xcode DerivedData",
          "Old versions of toolchains: nvm, pyenv and rustup keep every version you installed",
          "Docker images and build cache",
          "Simulators, emulators and downloaded ML models",
        ],
        see: ["clear-package-manager-caches", "delete-node-modules", "remove-old-node-python-rust-versions", "docker-disk-space", "delete-ios-simulators-and-runtimes", "delete-hugging-face-ollama-lm-studio-models"],
      },
      {
        h: "The faster way",
        p: [
          "omg scans once, remembers sizes, and lets you move through folders with the arrow keys. It also recognises the folders above, tells you what each one is and whether it can be recreated, and deletes only what you confirm.",
        ],
        code: "npm install -g oh-my-gigabytes\nomg",
      },
    ],
  },
  {
    slug: "clear-xcode-deriveddata",
    updated: "2026-12-15",
    title: "How to clear Xcode DerivedData and free space on a Mac",
    description:
      "Where Xcode DerivedData, iOS DeviceSupport, Archives and simulators live, how much space they take, which are safe to delete and how to clear them.",
    summary: "DerivedData, DeviceSupport, Archives and simulators: what is safe to remove.",
    related: ["delete-ios-simulators-and-runtimes", "mac-system-data-storage", "cocoapods-cache-clean"],
    blocks: [
      {
        p: [
          "Xcode keeps build output, indexes and logs for every project you open in DerivedData. It grows with every project and every Xcode version, and it is easy to find tens of gigabytes there.",
        ],
      },
      {
        h: "See how big it is",
        code: "du -sh ~/Library/Developer/Xcode/DerivedData\ndu -sh ~/Library/Developer/Xcode/*",
      },
      {
        h: "Is it safe to delete?",
        p: [
          "Yes. DerivedData is recreated the next time you build. The only cost is time: the first build of each project and its index are slower afterwards. Quit Xcode first so it is not writing there while you delete.",
        ],
        code: "rm -rf ~/Library/Developer/Xcode/DerivedData/*",
      },
      {
        h: "Other Xcode folders",
        list: [
          "iOS DeviceSupport (~/Library/Developer/Xcode/iOS DeviceSupport): symbol files copied from each device and iOS version you connected. Old versions can go; Xcode copies them again when needed.",
          "Archives (~/Library/Developer/Xcode/Archives): builds you archived for release. They hold the debug symbols for crash reports, so keep the ones for versions people still use.",
          "Simulators: xcrun simctl delete unavailable removes simulators for runtimes that are no longer installed.",
        ],
        code: "xcrun simctl delete unavailable",
        see: ["delete-ios-simulators-and-runtimes"],
      },
      {
        h: "With omg",
        p: [
          "omg lists DerivedData as build output and the DeviceSupport and simulator caches as caches, with their sizes, and adds them to OMG Trash for you to review. Archives and simulator devices unchanged for 90 days are added too, so take out any you still need. Auto delete never takes archives.",
        ],
        code: "omg",
      },
    ],
  },
  {
    slug: "delete-node-modules",
    updated: "2026-12-15",
    title: "How to find and delete old node_modules folders",
    description:
      "Find every node_modules folder in your projects, see how much space each takes, delete the ones in projects you no longer work on, and reinstall when you need them.",
    summary: "Find them all, see their size, and remove the ones from old projects.",
    related: ["npm-cache-location-and-clean", "pnpm-store-location-and-prune", "clear-rust-target-and-cargo-cache"],
    blocks: [
      {
        p: [
          "Every JavaScript project keeps its own node_modules, often several hundred megabytes. After a year of side projects and cloned repositories they can add up to many gigabytes.",
        ],
      },
      {
        h: "Find them and their sizes",
        p: ["-prune stops find from looking inside each node_modules, which would be slow and list nested ones twice:"],
        code: "find ~/code -name node_modules -type d -prune -exec du -sh {} + | sort -h",
      },
      {
        h: "Delete them",
        p: [
          "node_modules is recreated from package.json and the lock file, so it is safe to delete in a project you are not working on. Check the list from the command above first; the next command deletes without asking.",
        ],
        code: "find ~/code -name node_modules -type d -prune -exec rm -rf {} +",
      },
      { h: "Reinstall when you come back", p: ["In the project folder:"], code: "npm ci        # or: pnpm install, yarn install" },
      {
        h: "With omg",
        p: [
          "omg finds node_modules, .next, .turbo, dist and other build folders next to the project file that made them, and shows when each project was last worked on. Output under 500 MB of a project you touched in the last 7 days is left out, and you confirm the exact list before anything is deleted.",
        ],
        code: "omg clean --category build_artifacts --older-than 30d",
      },
    ],
  },
  {
    slug: "docker-disk-space",
    updated: "2026-12-09",
    title: "How to free disk space used by Docker",
    description:
      "See how much space Docker images, containers, volumes and build cache use, and remove the unused parts without losing volumes or running containers.",
    summary: "docker system df, build cache, dangling images, and what not to prune.",
    related: ["docker-build-cache-clear", "find-what-is-using-disk-space", "mac-system-data-storage"],
    blocks: [
      {
        p: [
          "Docker keeps every image you pulled or built, every layer of build cache and every stopped container until you remove them. On a machine that builds images often, the build cache alone can reach tens of gigabytes.",
        ],
      },
      { h: "See what Docker uses", code: "docker system df\ndocker system df -v" },
      {
        h: "Remove the safe parts",
        p: [
          "Build cache and dangling images (untagged layers left over from rebuilds) are recreated when needed:",
        ],
        code: "docker builder prune\ndocker image prune",
        see: ["docker-build-cache-clear"],
      },
      {
        h: "Be careful with",
        list: [
          "docker system prune also removes all stopped containers and unused networks.",
          "docker image prune -a removes every image no container uses, including ones you will need to pull again.",
          "Volumes hold databases and other data. They are removed only when you ask with --volumes or docker volume prune, and that data is gone for good.",
        ],
      },
      {
        h: "With omg",
        p: [
          "omg docker clean asks your local Docker engine for dangling images older than 7 days and build cache unused for 30 days, shows the exact list and a fingerprint, and lets Docker remove exactly that when you confirm. It never removes volumes or running containers.",
        ],
        code: "omg docker clean\nomg docker clean --confirm <fingerprint>",
      },
    ],
  },
  {
    slug: "clear-package-manager-caches",
    updated: "2026-12-09",
    title: "Clear npm, pip, Cargo, Go, Gradle and Homebrew caches",
    description:
      "Where package manager caches live on macOS, Linux and Windows, how big they get, and the command each tool provides to clean its own cache.",
    summary: "The cleanup command for each package manager, and where the caches live.",
    related: ["npm-cache-location-and-clean", "pip-and-uv-cache-location-and-clean", "homebrew-cache-cleanup"],
    blocks: [
      {
        p: [
          "Package managers keep a copy of everything they download so the next install is faster. The caches are safe to clear: the only cost is downloading again. Each tool has its own command, which is the cleanest way to do it.",
        ],
      },
      {
        h: "JavaScript",
        code: "npm cache clean --force      # ~/.npm/_cacache\npnpm store prune             # removes packages no project uses\nyarn cache clean",
        see: ["npm-cache-location-and-clean", "yarn-cache-location-and-clean", "pnpm-store-location-and-prune", "bun-and-deno-cache"],
      },
      {
        h: "Python",
        code: "pip cache purge              # macOS ~/Library/Caches/pip, Linux ~/.cache/pip\nuv cache clean",
        see: ["pip-and-uv-cache-location-and-clean", "conda-environments-and-package-cache"],
      },
      {
        h: "Go and Rust",
        code: "go clean -cache              # build cache\ngo clean -modcache           # downloaded modules\ndu -sh ~/.cargo/registry     # Cargo has no clean command; this folder is re-downloaded when needed",
        see: ["go-build-and-module-cache-clean", "clear-rust-target-and-cargo-cache"],
      },
      {
        h: "Java and Homebrew",
        code: "du -sh ~/.gradle/caches ~/.m2/repository\nbrew cleanup                 # old versions and downloads",
        see: ["gradle-cache-location-and-clean", "maven-m2-repository-clean", "homebrew-cache-cleanup"],
      },
      {
        h: "Checking sizes first",
        p: ["You usually do not need to clear every cache. See which ones are big:"],
        code: "du -sh ~/.npm ~/.cache/* ~/.cargo/registry ~/.gradle/caches ~/Library/Caches/* 2>/dev/null | sort -h",
      },
      {
        h: "With omg",
        p: [
          "omg recognises the caches of dozens of tools on macOS, Linux and Windows, shows their sizes in one list and adds them to OMG Trash for review. To clear them all from a script:",
        ],
        code: "omg clean --category package_caches\nomg clean --category package_caches --confirm <fingerprint>",
      },
    ],
  },
  {
    slug: "clear-rust-target-and-cargo-cache",
    updated: "2026-12-15",
    title: "How to clear Rust target folders and the Cargo cache",
    description:
      "Why Rust target folders and ~/.cargo grow so large, how to find them, which are safe to delete, and how to clean them with cargo clean and a few commands.",
    summary: "cargo clean, old target folders, and the registry under ~/.cargo.",
    related: ["remove-old-node-python-rust-versions", "go-build-and-module-cache-clean", "delete-node-modules"],
    blocks: [
      {
        p: [
          "Rust builds are big. Every project keeps its compiled output in target, with separate copies for debug, release, tests and each toolchain you used, and a single project can pass several gigabytes. Cargo also keeps every crate it ever downloaded in ~/.cargo.",
        ],
      },
      {
        h: "Find your target folders",
        p: ["-prune stops find from looking inside each target folder:"],
        code: "find ~/code -name target -type d -prune -exec du -sh {} + | sort -h",
      },
      {
        p: [
          "Not every folder named target belongs to Rust. Check that a Cargo.toml sits next to it before deleting. If you set CARGO_TARGET_DIR, all projects share one folder at that path instead.",
        ],
      },
      {
        h: "Delete build output",
        p: [
          "target is recreated by the next cargo build, so it is safe to delete. The only cost is a full rebuild. In a project folder:",
        ],
        code: "cargo clean                  # the whole target folder\ncargo clean --release        # only release builds",
      },
      {
        h: "The Cargo cache",
        list: [
          "~/.cargo/registry: the crate index, downloaded .crate files and their unpacked sources. Cargo downloads them again when a build needs them.",
          "~/.cargo/git: crates that projects take straight from a Git repository.",
          "~/.cargo/bin: tools you installed with cargo install. Keep this one.",
        ],
        code: "du -sh ~/.cargo/registry ~/.cargo/git ~/.cargo/bin",
      },
      {
        h: "With omg",
        p: [
          "omg finds target folders of 50 MB or more next to their Cargo.toml, shows when each project was last worked on and leaves out output under 500 MB of one you touched in the last 7 days. It lists the Cargo registry as a package cache, and you confirm the exact list before anything is deleted.",
        ],
        code: "omg clean --category build_artifacts --older-than 30d",
      },
    ],
  },
  {
    slug: "delete-hugging-face-ollama-lm-studio-models",
    updated: "2026-12-15",
    title: "Delete old Hugging Face, Ollama and LM Studio models",
    description:
      "Where downloaded AI models are stored on macOS, Linux and Windows, how to see how much space each takes, and how to remove the ones you no longer use.",
    summary: "Where local models live, how big they are, and the right way to remove one.",
    related: ["conda-environments-and-package-cache", "pip-and-uv-cache-location-and-clean", "find-what-is-using-disk-space"],
    blocks: [
      {
        p: [
          "Local language and image models are some of the largest files on a developer's disk: a single model is often 4 to 40 GB. After trying a few, it is easy to have more than a hundred gigabytes of models you no longer run.",
        ],
      },
      {
        h: "Where models live",
        list: [
          "Hugging Face: ~/.cache/huggingface/hub, one models--owner--name folder per model (HF_HOME or HF_HUB_CACHE move it).",
          "Ollama: ~/.ollama/models (OLLAMA_MODELS moves it).",
          "LM Studio: ~/.lmstudio/models, or the folder chosen in its My Models page.",
        ],
        code: "du -sh ~/.cache/huggingface/hub/* ~/.ollama/models ~/.lmstudio/models 2>/dev/null | sort -h",
      },
      {
        h: "Ollama: use ollama rm",
        p: [
          "Ollama stores models as shared layers, so deleting files by hand can break other models. Let Ollama do it:",
        ],
        code: "ollama list\nollama rm llama3:70b",
      },
      {
        h: "Hugging Face",
        p: [
          "Each model is a self-contained folder in the hub cache. Delete the folders of models you no longer use; the library downloads them again the next time code asks for them.",
        ],
        code: "rm -rf ~/.cache/huggingface/hub/models--owner--name",
      },
      {
        h: "LM Studio",
        p: ["Delete models from the My Models page in the app, or remove the model's folder under ~/.lmstudio/models while LM Studio is closed."],
      },
      {
        h: "With omg",
        p: [
          "omg lists the Hugging Face, Ollama and LM Studio model folders with their sizes so you can see what they cost. After a scan it also adds them to OMG Trash. Nothing is deleted until you confirm, so take out the models you still use: a download of many gigabytes is expensive to repeat.",
        ],
        code: "omg",
      },
    ],
  },
  {
    slug: "mac-system-data-storage",
    updated: "2026-12-15",
    title: "Why is System Data so large on my Mac?",
    description:
      "What the System Data category in macOS storage settings includes, how to see what is really in it from the terminal, and which parts are safe to clean up.",
    summary: "Caches, developer tools, VMs and snapshots: what macOS counts as System Data.",
    related: ["clear-xcode-deriveddata", "delete-ios-simulators-and-runtimes", "homebrew-cache-cleanup"],
    blocks: [
      {
        p: [
          "The storage page in macOS System Settings often shows a huge System Data bar that you cannot click into. It is a catch-all: everything macOS does not put in Applications, Documents or Photos ends up there, and on a developer's Mac most of it lives in your own Library folder.",
        ],
      },
      {
        h: "What usually makes it big",
        list: [
          "App and tool caches in ~/Library/Caches",
          "Xcode DerivedData, iOS DeviceSupport and simulators in ~/Library/Developer",
          "Virtual machine disks: Docker Desktop, OrbStack, Colima, Parallels, UTM",
          "Logs in ~/Library/Logs",
          "Time Machine local snapshots, which macOS removes on its own when space runs low",
        ],
      },
      {
        h: "See what is in it",
        code: "du -sh ~/Library/* 2>/dev/null | sort -h | tail -15\ndu -sh ~/Library/Caches/* ~/Library/Developer/* 2>/dev/null | sort -h | tail -15\ntmutil listlocalsnapshots /",
      },
      {
        p: [
          "Some folders in ~/Library are protected by macOS and du reports them as not permitted. Give your terminal Full Disk Access in System Settings, Privacy & Security, to see them.",
        ],
      },
      {
        h: "What is safe to clean",
        list: [
          "Caches in ~/Library/Caches are recreated by their apps. Quit the app first.",
          "DerivedData and old DeviceSupport versions are recreated by Xcode.",
          "Logs older than a few days are rarely needed.",
          "Do not delete a virtual machine's disk file by hand. Remove images and containers from inside Docker or the VM app instead.",
        ],
      },
      {
        h: "With omg",
        p: [
          "omg scans your home folder, including Library, and shows which folders hold the space. It recognises app caches, Xcode folders, logs and container VMs, explains each one, refuses to delete Docker Desktop and Colima disks, and adds every finding that is not protected to OMG Trash for you to review.",
        ],
        code: "omg",
      },
    ],
  },
  {
    slug: "remove-old-node-python-rust-versions",
    updated: "2026-12-06",
    title: "Remove old Node, Python and Rust versions (nvm, pyenv, rustup)",
    description:
      "nvm, pyenv and rustup keep every version you ever installed. How to list them, see how much space they use, and uninstall the old ones safely.",
    summary: "nvm uninstall, pyenv uninstall and rustup toolchain uninstall, and what to keep.",
    related: ["clear-rust-target-and-cargo-cache", "conda-environments-and-package-cache", "jetbrains-ide-caches-and-old-versions"],
    blocks: [
      {
        p: [
          "Version managers never remove anything on their own. Each Node.js version under nvm takes over 100 MB with its global packages, each Python under pyenv 200 MB or more, and each Rust toolchain over 1 GB. Upgrading every few months leaves a long tail of versions nothing uses.",
        ],
      },
      {
        h: "Node.js with nvm",
        code: "nvm ls\ndu -sh ~/.nvm/versions/node/*\nnvm uninstall 18.17.0",
      },
      {
        h: "Python with pyenv",
        code: "pyenv versions\ndu -sh ~/.pyenv/versions/*\npyenv uninstall 3.10.4",
      },
      {
        p: ["Virtualenvs made with pyenv-virtualenv live inside a version's envs folder and are removed with it, so check for them first."],
      },
      {
        h: "Rust with rustup",
        code: "rustup toolchain list\ndu -sh ~/.rustup/toolchains/*\nrustup toolchain uninstall 1.80.0",
      },
      {
        h: "Before you uninstall",
        list: [
          "Check pin files in your projects: .nvmrc, .node-version, .python-version and rust-toolchain.toml.",
          "Keep the newest patch of each line you still use, for example the latest Node 20 and the latest Python 3.12.",
          "Anything you remove can be installed again with nvm install, pyenv install or rustup toolchain install.",
        ],
      },
      {
        h: "With omg",
        p: [
          "omg finds older nvm, pyenv and rustup versions that a newer one of the same line replaced (the same Node major version, the same Python 3.x, the same Rust channel) and that have not changed for 30 days. pyenv versions holding virtualenvs are skipped. It does not read pin files, so check those before you confirm.",
        ],
        code: "omg clean --category old_tool_versions",
      },
    ],
  },
  {
    slug: "delete-android-emulators-and-system-images",
    updated: "2026-12-15",
    title: "Delete old Android emulators and system images",
    description:
      "Where Android Studio keeps emulators (AVDs) and system images, how much space they take, and how to remove old ones with Device Manager, avdmanager and sdkmanager.",
    summary: "AVDs in ~/.android/avd, system images in the SDK, and how to remove them.",
    related: ["gradle-cache-location-and-clean", "delete-ios-simulators-and-runtimes", "jetbrains-ide-caches-and-old-versions"],
    blocks: [
      {
        p: [
          "Every Android emulator you create keeps its own disk of several gigabytes, and every Android version you download for one adds a system image of 1 to 3 GB. Emulators made for an old project, and images for versions you no longer test, are easy to forget.",
        ],
      },
      {
        h: "Where they live",
        list: [
          "Emulators (AVDs): ~/.android/avd, one .avd folder and one .ini file each (ANDROID_AVD_HOME moves it).",
          "System images: system-images inside the Android SDK: ~/Library/Android/sdk on macOS, ~/Android/Sdk on Linux, %LOCALAPPDATA%\\Android\\Sdk on Windows.",
        ],
        code: "du -sh ~/.android/avd/*.avd\ndu -sh ~/Library/Android/sdk/system-images/*/*",
      },
      {
        h: "Delete an emulator",
        p: [
          "The easiest way is Device Manager in Android Studio: open the menu next to the device and choose Delete. From the terminal, avdmanager is in the SDK's cmdline-tools:",
        ],
        code: "avdmanager list avd\navdmanager delete avd -n Pixel_6_API_30",
      },
      {
        h: "Remove a system image",
        p: [
          "Remove images no emulator uses from SDK Manager in Android Studio (SDK Platforms, Show Package Details), or with sdkmanager:",
        ],
        code: 'sdkmanager --list_installed\nsdkmanager --uninstall "system-images;android-30;google_apis;x86_64"',
      },
      {
        h: "With omg",
        p: [
          "omg lists your emulators and system images with their sizes, and old Android build caches under ~/.android. It adds them to OMG Trash for review, so take out the devices you still test on before you confirm.",
        ],
        code: "omg",
      },
    ],
  },
  {
    slug: "npm-cache-location-and-clean",
    updated: "2026-12-09",
    title: "Where is the npm cache, and is it safe to delete?",
    description:
      "Where npm keeps its cache on macOS, Linux and Windows, how big it gets, whether it is safe to delete, and how to clear it with npm cache clean.",
    summary: "~/.npm/_cacache, the npx cache, and npm cache clean --force.",
    related: ["yarn-cache-location-and-clean", "pnpm-store-location-and-prune", "delete-node-modules"],
    blocks: [
      {
        p: [
          "npm keeps a copy of every package it downloads so the next install can skip the network. It never removes old versions on its own, so after a few years of projects the cache can reach several gigabytes.",
        ],
      },
      {
        h: "Where it is",
        list: [
          "macOS and Linux: ~/.npm/_cacache",
          "Windows: %LOCALAPPDATA%\\npm-cache\\_cacache",
          "Packages npx installed for one-off commands: _npx next to _cacache",
        ],
        p: ["The default depends on the system, and npm config get cache shows the one in use, including a custom folder set in .npmrc."],
        code: "npm config get cache\ndu -sh \"$(npm config get cache)\"",
      },
      {
        h: "Is it safe to delete?",
        p: [
          "Yes. It only holds downloaded copies, and npm fetches packages again when an install needs them. Your projects keep working because each one has its own node_modules. The cost is slower installs afterwards, and offline installs fail until the packages are downloaded again.",
        ],
        code: "npm cache clean --force\nnpm cache verify             # checks the cache and removes broken entries",
      },
      {
        h: "The npx cache",
        p: [
          "Every package you ran once with npx stays in _npx. It is safe to delete for the same reason; npx downloads the package again the next time you run it.",
        ],
        code: "du -sh ~/.npm/_npx\nrm -rf ~/.npm/_npx",
      },
      {
        h: "With omg",
        p: [
          "omg finds the npm cache on every platform, shows its size, and adds it to OMG Trash for review. npx packages unused for 30 days are listed separately. Nothing is deleted until you confirm.",
        ],
        code: "omg clean --category package_caches",
      },
    ],
  },
  {
    slug: "yarn-cache-location-and-clean",
    updated: "2026-12-09",
    title: "Where is the Yarn cache, and how do I clear it?",
    description:
      "Where Yarn Classic and Yarn 2+ keep their package caches on macOS, Linux and Windows, whether they are safe to delete, and how to clear them with yarn cache clean.",
    summary: "yarn cache dir, the Berry global cache, and yarn cache clean.",
    related: ["npm-cache-location-and-clean", "pnpm-store-location-and-prune", "bun-and-deno-cache"],
    blocks: [
      {
        p: [
          "Yarn keeps a compressed copy of every package it downloads. Yarn 1 (Classic) and Yarn 2 and later (Berry) store them in different places, and many machines have both.",
        ],
      },
      {
        h: "Where it is",
        list: [
          "Yarn 1 on Linux: ~/.cache/yarn",
          "Yarn 1 on Windows: %LOCALAPPDATA%\\Yarn\\Cache",
          "Yarn 1 on macOS: ask Yarn, since the location depends on the version (usually under ~/Library/Caches/Yarn)",
          "Yarn 2 and later: ~/.yarn/berry/cache, shared by all projects, unless a project sets enableGlobalCache: false and keeps its own .yarn/cache",
        ],
        code: "yarn cache dir                # Yarn 1\ndu -sh ~/.yarn/berry/cache    # Yarn 2 and later",
      },
      {
        h: "Is it safe to delete?",
        p: [
          "Yes. The next yarn install downloads what it needs again. The one exception is a project that commits .yarn/cache to Git for zero-installs: that folder belongs to the project, so leave it alone.",
        ],
        code: "yarn cache clean               # Yarn 1\nyarn cache clean --mirror      # Yarn 2 and later: also the global cache",
      },
      {
        h: "With omg",
        p: [
          "omg finds the Yarn 1 cache on Linux and Windows and the Yarn 2 global cache everywhere, shows their sizes and adds them to OMG Trash for review.",
        ],
        code: "omg",
      },
    ],
  },
  {
    slug: "pnpm-store-location-and-prune",
    updated: "2026-12-09",
    title: "Where is the pnpm store, and how do I shrink it?",
    description:
      "Where pnpm keeps its content-addressable store on macOS, Linux and Windows, why deleting it frees less than its size suggests, and how to shrink it with pnpm store prune.",
    summary: "pnpm store path, hard links, and pnpm store prune.",
    related: ["npm-cache-location-and-clean", "yarn-cache-location-and-clean", "delete-node-modules"],
    blocks: [
      {
        p: [
          "pnpm keeps one copy of every package version in a single store and hard-links it into each project's node_modules. That is why pnpm projects use less space, and also why the store looks bigger than the space it really takes.",
        ],
      },
      {
        h: "Where it is",
        list: [
          "macOS: ~/Library/pnpm/store",
          "Linux: ~/.local/share/pnpm/store",
          "Windows: %LOCALAPPDATA%\\pnpm\\store",
          "PNPM_HOME or XDG_DATA_HOME move it",
        ],
        code: "pnpm store path\ndu -sh \"$(pnpm store path)\"",
      },
      {
        h: "Why deleting it frees less",
        p: [
          "Files in the store are hard links shared with every project installed from it. Deleting the store removes one name for each file, but the data stays on disk while a node_modules still links to it. So the space you get back is the part no project uses, not the size du reports.",
        ],
      },
      {
        h: "Shrink it safely",
        p: [
          "pnpm store prune removes package versions that no project refers to. It is the right first step, and it is safe to run at any time.",
        ],
        code: "pnpm store prune",
      },
      {
        p: [
          "Deleting the whole store is also safe; pnpm downloads missing packages on the next install. To get the full space back, delete old projects' node_modules too.",
        ],
      },
      {
        h: "With omg",
        p: [
          "omg finds the pnpm store, shows its size and adds it to OMG Trash for review, with a note that the space freed can be smaller than that size because of the shared hard links.",
        ],
        code: "omg clean --category package_caches",
      },
    ],
  },
  {
    slug: "gradle-cache-location-and-clean",
    updated: "2026-12-09",
    title: "Where is the Gradle cache, and is it safe to delete?",
    description:
      "What ~/.gradle/caches and ~/.gradle/wrapper/dists hold, how big they get on Android and Java machines, whether they are safe to delete, and how to clear them.",
    summary: "~/.gradle/caches, old wrapper distributions, and stopping the daemon first.",
    related: ["maven-m2-repository-clean", "delete-android-emulators-and-system-images", "jetbrains-ide-caches-and-old-versions"],
    blocks: [
      {
        p: [
          "Gradle keeps downloaded dependencies, transformed jars and build cache entries in ~/.gradle/caches, and every Gradle version a project's wrapper asked for in ~/.gradle/wrapper/dists. On an Android machine the two together often pass 10 GB.",
        ],
      },
      {
        h: "Where it is",
        p: [
          "On every platform it is .gradle in your home folder, or GRADLE_USER_HOME if you set it.",
        ],
        code: "du -sh ~/.gradle/caches ~/.gradle/wrapper/dists\ndu -sh ~/.gradle/wrapper/dists/*",
      },
      {
        h: "Is it safe to delete?",
        p: [
          "Yes, after stopping the Gradle daemons, which keep files in the cache open. The next build downloads dependencies again and runs slower once.",
        ],
        code: "./gradlew --stop             # or: gradle --stop\nrm -rf ~/.gradle/caches",
      },
      {
        h: "Old Gradle versions",
        p: [
          "Each folder in wrapper/dists is a full Gradle distribution of 100 to 200 MB. Versions no current project uses can go; a project that needs one again downloads it on its next build.",
        ],
        code: "rm -rf ~/.gradle/wrapper/dists/gradle-7.4-bin",
      },
      {
        h: "With omg",
        p: [
          "omg finds ~/.gradle/caches and each wrapper distribution unused for 30 days, shows their sizes and adds them to OMG Trash for review.",
        ],
        code: "omg clean --category package_caches",
      },
    ],
  },
  {
    slug: "pip-and-uv-cache-location-and-clean",
    updated: "2026-12-09",
    title: "Where are the pip and uv caches, and how do I clear them?",
    description:
      "Where pip and uv keep downloaded packages and built wheels on macOS, Linux and Windows, whether the caches are safe to delete, and how to clear them with their own commands.",
    summary: "pip cache purge, uv cache clean, and where each cache lives.",
    related: ["conda-environments-and-package-cache", "clear-package-manager-caches", "delete-hugging-face-ollama-lm-studio-models"],
    blocks: [
      {
        p: [
          "pip and uv keep every package they download and every wheel they build, so the next install is fast. Neither removes old versions on its own, and machine learning packages make these caches grow quickly.",
        ],
      },
      {
        h: "Where they are",
        list: [
          "pip on macOS: ~/Library/Caches/pip",
          "pip on Linux: ~/.cache/pip",
          "pip on Windows: %LOCALAPPDATA%\\pip\\Cache",
          "uv on macOS and Linux: ~/.cache/uv",
          "uv on Windows: %LOCALAPPDATA%\\uv\\cache",
        ],
        code: "pip cache dir\nuv cache dir",
      },
      {
        h: "Clear the pip cache",
        p: [
          "It is safe to delete. Your virtualenvs keep their installed packages; only new installs download again.",
        ],
        code: "pip cache info\npip cache purge",
      },
      {
        h: "Clear the uv cache",
        p: [
          "Use uv's own commands rather than deleting the folder by hand: uv's documentation asks you not to change the cache directly, and the commands take care of files in use. prune removes only unused entries.",
        ],
        code: "uv cache prune                # unused entries only\nuv cache clean                # everything",
      },
      {
        h: "With omg",
        p: [
          "omg finds both caches on every platform and shows their sizes next to your other caches, so you can see whether they are worth clearing.",
        ],
        code: "omg",
      },
    ],
  },
  {
    slug: "go-build-and-module-cache-clean",
    updated: "2026-12-09",
    title: "Where are the Go build and module caches, and how do I clear them?",
    description:
      "Where Go keeps its build cache and downloaded modules on macOS, Linux and Windows, why rm -rf fails on the module cache, and how to clear both with go clean.",
    summary: "GOCACHE, GOMODCACHE, and go clean -cache and -modcache.",
    related: ["clear-rust-target-and-cargo-cache", "clear-package-manager-caches", "docker-build-cache-clear"],
    blocks: [
      {
        p: [
          "Go keeps two caches: compiled packages and test results in the build cache, and the source of every module version you downloaded in the module cache. Both grow without limit by default.",
        ],
      },
      {
        h: "Where they are",
        list: [
          "Build cache on macOS: ~/Library/Caches/go-build",
          "Build cache on Linux: ~/.cache/go-build",
          "Build cache on Windows: %LOCALAPPDATA%\\go-build",
          "Module cache everywhere: ~/go/pkg/mod (inside GOPATH)",
        ],
        code: "go env GOCACHE GOMODCACHE\ndu -sh \"$(go env GOCACHE)\" \"$(go env GOMODCACHE)\"",
      },
      {
        h: "Clear them",
        p: [
          "Both are safe to delete. The next build compiles again and downloads the modules it needs. Use go clean: Go makes module files read-only, so a plain rm -rf on the module cache fails with permission errors.",
        ],
        code: "go clean -cache               # build cache\ngo clean -testcache           # only cached test results\ngo clean -modcache            # downloaded modules",
      },
      {
        h: "With omg",
        p: [
          "omg finds both caches, shows their sizes and adds them to OMG Trash for review. When it deletes the module cache, it makes those read-only folders writable only to remove them.",
        ],
        code: "omg clean --category package_caches",
      },
    ],
  },
  {
    slug: "maven-m2-repository-clean",
    updated: "2026-12-09",
    title: "Is it safe to delete the Maven .m2 repository?",
    description:
      "What ~/.m2/repository holds, why it grows to many gigabytes, when it is safe to delete, and the one kind of file in it you cannot download again.",
    summary: "~/.m2/repository, mvn install artifacts, and what to keep.",
    related: ["gradle-cache-location-and-clean", "jetbrains-ide-caches-and-old-versions", "clear-package-manager-caches"],
    blocks: [
      {
        p: [
          "Maven keeps every library and plugin it downloads in your local repository and never removes old versions. On a machine that builds Java projects for a few years, it is common to find 5 to 20 GB there.",
        ],
      },
      {
        h: "Where it is",
        p: [
          "On every platform: .m2/repository in your home folder, unless localRepository in ~/.m2/settings.xml points somewhere else.",
        ],
        code: "du -sh ~/.m2/repository\ndu -sh ~/.m2/repository/*/ | sort -h | tail",
      },
      {
        h: "Is it safe to delete?",
        p: [
          "Mostly yes: Maven downloads dependencies again on the next build. The exception is anything you put there with mvn install. Those artifacts came from your own builds, are not on any remote repository, and have to be built from source again. Keep ~/.m2/settings.xml, which holds your configuration and credentials, outside the folder you delete.",
        ],
        code: "rm -rf ~/.m2/repository",
      },
      {
        h: "A narrower option",
        p: ["To refresh only one project's dependencies, run this in its folder:"],
        code: "mvn dependency:purge-local-repository",
      },
      {
        h: "With omg",
        p: [
          "omg finds the Maven repository, shows its size and adds it to OMG Trash for review, with a warning about locally installed artifacts.",
        ],
        code: "omg clean --category package_caches",
      },
    ],
  },
  {
    slug: "cocoapods-cache-clean",
    updated: "2026-12-09",
    title: "How to clear the CocoaPods cache and old spec repos",
    description:
      "Where CocoaPods keeps downloaded pods and cloned spec repositories on a Mac, whether they are safe to delete, and how to clear them with pod cache clean and pod repo remove.",
    summary: "~/Library/Caches/CocoaPods, ~/.cocoapods/repos, and pod cache clean.",
    related: ["clear-xcode-deriveddata", "delete-ios-simulators-and-runtimes", "homebrew-cache-cleanup"],
    blocks: [
      {
        p: [
          "CocoaPods keeps a copy of every pod version it downloads, and older setups cloned the whole spec repository, which alone can be several gigabytes.",
        ],
      },
      {
        h: "Where they are",
        list: [
          "Downloaded pods: ~/Library/Caches/CocoaPods",
          "Spec repositories: ~/.cocoapods/repos",
          "Each project's Pods folder, next to its Podfile",
        ],
        code: "du -sh ~/Library/Caches/CocoaPods ~/.cocoapods/repos/*",
      },
      {
        h: "Clear the download cache",
        p: ["Safe to delete; pod install downloads what it needs again."],
        code: "pod cache list\npod cache clean --all",
      },
      {
        h: "Old spec repositories",
        p: [
          "Since CocoaPods 1.8 the default source is the trunk CDN, so a cloned master repo is usually no longer used. Check pod repo list, then remove the ones your Podfiles do not name as a source:",
        ],
        code: "pod repo list\npod repo remove master",
      },
      {
        h: "With omg",
        p: [
          "omg finds the CocoaPods cache, spec repositories unchanged for 30 days and large Pods folders next to a Podfile, and shows their sizes so you can decide.",
        ],
        code: "omg",
      },
    ],
  },
  {
    slug: "docker-build-cache-clear",
    updated: "2026-12-09",
    title: "How to clear the Docker build cache",
    description:
      "See how much space the Docker build cache takes, clear it with docker builder prune, keep recent layers with a filter, and why Docker Desktop's disk may not shrink at once.",
    summary: "docker builder prune, keeping recent layers, and Docker Desktop's disk file.",
    related: ["docker-disk-space", "find-what-is-using-disk-space", "mac-system-data-storage"],
    blocks: [
      {
        p: [
          "Every docker build stores the result of each step as a layer in the build cache, so the next build can reuse it. Old layers are kept after the Dockerfile changes, and on a machine that builds often the cache can grow to tens of gigabytes.",
        ],
      },
      {
        h: "See how big it is",
        p: ["The Build Cache line shows its total size and how much of it can be reclaimed:"],
        code: "docker system df\ndocker buildx du             # each cache record with its size",
      },
      {
        h: "Clear it",
        p: [
          "Without options, docker builder prune removes only dangling cache, which no image or tag still points to. Add -a to remove all of it. It is safe either way: the next build runs every step again and rebuilds the cache, it just takes longer.",
        ],
        code: "docker builder prune          # dangling cache only\ndocker builder prune -a       # all build cache",
      },
      {
        h: "Keep recent layers",
        p: ["To keep the cache for what you build now and drop the rest, filter by age. 720h is 30 days:"],
        code: "docker builder prune -a --filter until=720h",
      },
      {
        h: "Other builders",
        p: [
          "docker builder prune cleans the default builder. If you created your own with docker buildx create, list them and prune each one by name:",
        ],
        code: "docker buildx ls\ndocker buildx prune --builder <name> -a",
      },
      {
        h: "Docker Desktop does not shrink at once",
        p: [
          "Docker Desktop on macOS and Windows keeps everything in one virtual disk file. After a prune, docker system df shows the space as free, but the file can stay large for a while. On Windows with WSL 2 it may not shrink at all until the disk is compacted, which Docker Desktop's Troubleshoot page and the WSL documentation describe.",
        ],
      },
      {
        h: "With omg",
        p: [
          "omg docker clean asks your local Docker engine for build cache unused for 30 days and dangling images older than 7 days, shows the exact list with a fingerprint, and lets Docker remove exactly that when you confirm. It never removes volumes or running containers.",
        ],
        code: "omg docker clean\nomg docker clean --confirm <fingerprint>",
      },
    ],
  },
  {
    slug: "homebrew-cache-cleanup",
    updated: "2026-12-09",
    title: "Where is the Homebrew cache, and how do I clean it up?",
    description:
      "Where Homebrew keeps downloaded bottles, how brew cleanup removes old versions and downloads, and how to clear the whole cache and unused dependencies.",
    summary: "brew --cache, brew cleanup --prune=all, and brew autoremove.",
    related: ["clear-package-manager-caches", "mac-system-data-storage", "remove-old-node-python-rust-versions"],
    blocks: [
      {
        p: [
          "Homebrew downloads a bottle or source archive for every formula and cask it installs, and keeps old versions of upgraded formulae until they are cleaned up. On a Mac used for a few years this is often several gigabytes.",
        ],
      },
      {
        h: "Where it is",
        list: ["macOS: ~/Library/Caches/Homebrew", "Linux: ~/.cache/Homebrew", "HOMEBREW_CACHE moves it anywhere else"],
        code: "brew --cache\ndu -sh \"$(brew --cache)\"",
      },
      {
        h: "See what cleanup would remove",
        code: "brew cleanup -n",
      },
      {
        h: "Clean it up",
        p: [
          "brew cleanup removes old versions of installed formulae and downloads older than 120 days. Homebrew also runs it on its own every 30 days. --prune=all removes every download, however new, and -s also removes the downloads of versions that are still installed:",
        ],
        code: "brew cleanup\nbrew cleanup --prune=all -s",
      },
      {
        h: "Dependencies nothing uses",
        p: ["Formulae installed only as a dependency of something you have since uninstalled can go too:"],
        code: "brew autoremove -n             # list them\nbrew autoremove",
      },
      {
        h: "Is it safe?",
        p: [
          "Yes. The cache only holds downloads, and installed formulae keep working. The next install or upgrade of a formula downloads it again.",
        ],
      },
      {
        h: "With omg",
        p: [
          "omg finds the Homebrew cache on macOS and Linux, shows its size next to every other package cache, and adds it to OMG Trash for review.",
        ],
        code: "omg clean --category package_caches",
      },
    ],
  },
  {
    slug: "playwright-puppeteer-browsers-disk-space",
    updated: "2026-12-09",
    title: "Remove old Playwright and Puppeteer browsers",
    description:
      "Where Playwright and Puppeteer download Chromium, Firefox and WebKit, why old versions pile up, and how to uninstall them with npx playwright uninstall and @puppeteer/browsers.",
    summary: "ms-playwright, ~/.cache/puppeteer, and the commands that uninstall them.",
    related: ["npm-cache-location-and-clean", "delete-node-modules", "bun-and-deno-cache"],
    blocks: [
      {
        p: [
          "Playwright and Puppeteer download their own browsers, each several hundred megabytes. Every new release of either library brings a new browser build, and projects pinned to different versions keep their own copies, so the folder grows with each upgrade.",
        ],
      },
      {
        h: "Where Playwright keeps them",
        list: [
          "macOS: ~/Library/Caches/ms-playwright",
          "Linux: ~/.cache/ms-playwright",
          "Windows: %LOCALAPPDATA%\\ms-playwright",
          "PLAYWRIGHT_BROWSERS_PATH moves them anywhere else",
        ],
        code: "du -sh ~/Library/Caches/ms-playwright/*     # macOS\ndu -sh ~/.cache/ms-playwright/*             # Linux",
      },
      {
        h: "Remove Playwright browsers",
        p: [
          "Playwright deletes a browser version itself once no installed Playwright uses it, but only when you next install browsers, and only for copies of Playwright it knows about. To remove them now, run the uninstall command from a project. --all removes the browsers of every Playwright installation:",
        ],
        code: "npx playwright uninstall\nnpx playwright uninstall --all",
      },
      {
        h: "Where Puppeteer keeps them",
        p: [
          "Puppeteer 19 and later download to ~/.cache/puppeteer on every system, or to PUPPETEER_CACHE_DIR. Each browser version is a folder of its own.",
        ],
        code: "du -sh ~/.cache/puppeteer/*/*",
      },
      {
        h: "Remove Puppeteer browsers",
        p: [
          "Remove the whole cache with the @puppeteer/browsers tool, or delete the version folders you no longer need. The next npm install of Puppeteer, or npx puppeteer browsers install, downloads the browser it needs again:",
        ],
        code: "npx @puppeteer/browsers clear --path ~/.cache/puppeteer",
      },
      {
        h: "With omg",
        p: [
          "omg finds the Playwright and Puppeteer browser folders, including the ones moved with PLAYWRIGHT_BROWSERS_PATH or PUPPETEER_CACHE_DIR when those are set, and adds them to OMG Trash with the other package caches for review.",
        ],
        code: "omg clean --category package_caches",
      },
    ],
  },
  {
    slug: "jetbrains-ide-caches-and-old-versions",
    updated: "2026-12-09",
    title: "Clear JetBrains IDE caches and remove old IDE versions",
    description:
      "Where IntelliJ IDEA, PyCharm, WebStorm and other JetBrains IDEs keep caches, indexes and logs, how to invalidate them, and how to remove folders left by old IDE versions.",
    summary: "Caches and indexes, Invalidate Caches, and folders from old IDE versions.",
    related: ["gradle-cache-location-and-clean", "maven-m2-repository-clean", "delete-android-emulators-and-system-images"],
    blocks: [
      {
        p: [
          "Every JetBrains IDE keeps its own caches and indexes per version, in a folder named after the product and version, such as IntelliJIdea2024.3 or PyCharm2025.1. When you upgrade, the folders of the old version stay behind, and indexes for big projects can take gigabytes each.",
        ],
      },
      {
        h: "Where they are",
        list: [
          "macOS: caches in ~/Library/Caches/JetBrains, logs in ~/Library/Logs/JetBrains, settings and plugins in ~/Library/Application Support/JetBrains",
          "Linux: caches in ~/.cache/JetBrains, settings in ~/.config/JetBrains, plugins in ~/.local/share/JetBrains",
          "Windows: caches in %LOCALAPPDATA%\\JetBrains, settings in %APPDATA%\\JetBrains",
        ],
        code: "du -sh ~/Library/Caches/JetBrains/*     # macOS\ndu -sh ~/.cache/JetBrains/*             # Linux",
      },
      {
        h: "Clear the caches of the IDE you use",
        p: [
          "In the IDE, choose File, then Invalidate Caches, and restart. The IDE rebuilds its indexes when it opens each project again, which takes a few minutes for a large one. Use this when the IDE behaves oddly, not as routine cleanup: it frees space only until the indexes are rebuilt.",
        ],
      },
      {
        h: "Remove folders from old versions",
        p: [
          "Recent IDEs offer to remove the folders of versions you no longer run: choose Help, then Delete Leftover IDE Directories. You can also delete an old version's folders yourself, for example ~/Library/Caches/JetBrains/IntelliJIdea2023.2, once you are sure you will not go back to it. Keep the settings folder of the version you use.",
        ],
      },
      {
        h: "Toolbox App",
        p: [
          "If you install IDEs with the Toolbox App, its settings for each tool can keep previous versions for rollback. Turning that off, or removing old versions there, frees the IDE installations themselves.",
        ],
      },
      {
        h: "With omg",
        p: [
          "On macOS and Linux omg lists the JetBrains caches folder as an application cache and adds it to OMG Trash. Folders of an older version of the same IDE are listed once they are unchanged for 30 days and the newest has been in use for a day; the newest version is always kept.",
        ],
        code: "omg clean --category app_caches",
      },
    ],
  },
  {
    slug: "delete-ios-simulators-and-runtimes",
    updated: "2026-12-15",
    title: "Delete old iOS Simulator devices and runtimes",
    description:
      "Where iOS Simulator devices, runtimes and caches live on a Mac, how much space they take, and how to remove unavailable devices and old runtimes with xcrun simctl.",
    summary: "simctl delete unavailable, simctl runtime delete, and the CoreSimulator caches.",
    related: ["clear-xcode-deriveddata", "mac-system-data-storage", "delete-android-emulators-and-system-images"],
    blocks: [
      {
        p: [
          "Each Simulator device is a folder with its own copy of the apps and data you installed on it, and each iOS, watchOS, tvOS or visionOS runtime you download takes several gigabytes. Devices for runtimes you have since removed stay on disk until you delete them.",
        ],
      },
      {
        h: "Where they are",
        list: [
          "Devices: ~/Library/Developer/CoreSimulator/Devices",
          "Caches: ~/Library/Developer/CoreSimulator/Caches",
          "Runtimes: stored by the system outside your home folder; list them with xcrun simctl runtime list",
        ],
        code: "du -sh ~/Library/Developer/CoreSimulator/*\nxcrun simctl list devices\nxcrun simctl runtime list",
      },
      {
        h: "Delete devices you cannot use",
        p: ["Devices whose runtime is no longer installed cannot run anyway:"],
        code: "xcrun simctl delete unavailable",
      },
      {
        h: "Delete or empty other devices",
        p: [
          "Deleting a device removes the apps, settings and files on it, and they are not recreated. Erasing keeps the device but resets it to a clean state:",
        ],
        code: "xcrun simctl delete <device-udid>\nxcrun simctl erase all",
      },
      {
        h: "Remove old runtimes",
        p: [
          "With Xcode 15 or later, delete a runtime by the identifier runtime list shows, or remove it in Xcode's Settings under Platforms:",
        ],
        code: "xcrun simctl runtime delete <runtime-identifier>",
      },
      {
        h: "With omg",
        p: [
          "omg adds the CoreSimulator caches to OMG Trash, because the Simulator rebuilds them. Devices unchanged for 90 days are added too, with their size. They hold app data only you can judge, so take out the ones you need.",
        ],
        code: "omg findings",
      },
    ],
  },
  {
    slug: "conda-environments-and-package-cache",
    updated: "2026-12-15",
    title: "Free space used by conda environments and the package cache",
    description:
      "How big conda and mamba environments and the pkgs cache get, how to clean the cache with conda clean, and how to list and remove environments you no longer use.",
    summary: "conda clean --all, the pkgs folder, and removing old environments.",
    related: ["pip-and-uv-cache-location-and-clean", "remove-old-node-python-rust-versions", "delete-hugging-face-ollama-lm-studio-models"],
    blocks: [
      {
        p: [
          "conda keeps every package it downloads in a shared pkgs folder and links them into each environment. Data science environments with PyTorch or CUDA libraries are often several gigabytes each, and an old project's environment is easy to forget.",
        ],
      },
      {
        h: "See what takes the space",
        p: ["conda info shows where the package cache and the environments are:"],
        code: "conda info\nconda env list\ndu -sh ~/miniconda3/pkgs ~/miniconda3/envs/*     # use your own install folder",
      },
      {
        h: "Clean the package cache",
        p: [
          "conda clean --all removes downloaded archives, the index cache and packages no environment uses. Environments keep working. Run it with --dry-run first to see what it would remove:",
        ],
        code: "conda clean --all --dry-run\nconda clean --all",
      },
      {
        h: "Remove an environment",
        p: [
          "Removing an environment deletes everything installed in it. Save its package list first if you might want it again:",
        ],
        code: "conda env export -n myenv > myenv.yml\nconda env remove -n myenv",
      },
      {
        h: "Recreate it later",
        code: "conda env create -f myenv.yml",
      },
      {
        h: "With omg",
        p: [
          "omg lists conda and mamba environments of 50 MB or more that are unchanged for 90 days, with their size, and adds them to OMG Trash for review. Auto delete never takes them. An environment is only as easy to rebuild as the list of packages you kept, so check before you confirm.",
        ],
        code: "omg findings",
      },
    ],
  },
  {
    slug: "bun-and-deno-cache",
    updated: "2026-12-09",
    title: "Where do Bun and Deno keep their caches, and how do I clear them?",
    description:
      "Where Bun's install cache and Deno's module cache live on macOS, Linux and Windows, how to find the folder in use, and the commands that clear each one.",
    summary: "bun pm cache rm, deno clean, and where each cache lives.",
    related: ["npm-cache-location-and-clean", "pnpm-store-location-and-prune", "playwright-puppeteer-browsers-disk-space"],
    blocks: [
      {
        p: [
          "Bun and Deno both keep a global cache of every package and module they download, so projects install quickly. Neither removes old versions on its own.",
        ],
      },
      {
        h: "Bun",
        list: [
          "Default: ~/.bun/install/cache on every system",
          "BUN_INSTALL_CACHE_DIR, or the install.cache setting in bunfig.toml, moves it",
        ],
        p: ["bun pm cache prints the folder in use, and bun pm cache rm clears it:"],
        code: "bun pm cache\nbun pm cache rm",
      },
      {
        h: "Deno",
        list: [
          "macOS: ~/Library/Caches/deno",
          "Linux: ~/.cache/deno",
          "Windows: %LOCALAPPDATA%\\deno",
          "DENO_DIR moves it anywhere else",
        ],
        p: ["deno info prints the folders in use. Deno 2 and later clear the whole cache with deno clean:"],
        code: "deno info\ndeno clean",
      },
      {
        h: "Is it safe?",
        p: [
          "Yes. Both caches only hold downloaded copies. The next install, or the next run of a script with remote imports, downloads what it needs again. Offline work fails until it has.",
        ],
      },
      {
        h: "With omg",
        p: [
          "omg finds both caches, including folders moved with BUN_INSTALL_CACHE_DIR or DENO_DIR, and adds them to OMG Trash with the other package caches for review.",
        ],
        code: "omg clean --category package_caches",
      },
    ],
  },
  {
    slug: "windows-temp-and-crash-dumps",
    updated: "2026-12-09",
    title: "Clear the Windows Temp folder and crash dumps",
    description:
      "Where Windows and apps leave temporary files and crash dumps, how big they get, and how to clear old ones with Storage Sense, Disk Cleanup or PowerShell.",
    summary: "%TEMP%, CrashDumps, Storage Sense, and a PowerShell one-liner.",
    related: ["find-what-is-using-disk-space", "clear-package-manager-caches", "npm-cache-location-and-clean"],
    blocks: [
      {
        p: [
          "Installers, build tools and apps write temporary files to your Temp folder and often leave them there. Apps that crash leave memory dumps that can be hundreds of megabytes each. Neither folder is emptied on its own unless Storage Sense is on.",
        ],
      },
      {
        h: "Where they are",
        list: [
          "Your temporary files: %LOCALAPPDATA%\\Temp, which is what %TEMP% points to",
          "Crash dumps of apps: %LOCALAPPDATA%\\CrashDumps",
          "System temporary files: C:\\Windows\\Temp, which needs an administrator",
        ],
      },
      {
        h: "See how big they are",
        p: ["In PowerShell:"],
        code: "foreach ($d in \"$env:TEMP\", \"$env:LOCALAPPDATA\\CrashDumps\") {\n  $s = (Get-ChildItem $d -Recurse -Force -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum\n  \"{0}  {1:N1} GB\" -f $d, ($s / 1GB)\n}",
      },
      {
        h: "Clear them with Windows",
        p: [
          "Storage Sense (Settings, System, Storage) deletes temporary files apps are not using, and can run on a schedule. Disk Cleanup (cleanmgr) does the same once, and its Clean up system files button covers C:\\Windows\\Temp too.",
        ],
      },
      {
        h: "Clear old files with PowerShell",
        p: [
          "Files a running program still uses cannot be deleted, so the command skips them quietly. Deleting only what is older than 7 days leaves the files of programs that are running now alone:",
        ],
        code: "Get-ChildItem $env:TEMP -Force |\n  Where-Object LastWriteTime -lt (Get-Date).AddDays(-7) |\n  Remove-Item -Recurse -Force -ErrorAction SilentlyContinue",
      },
      {
        h: "With omg",
        p: [
          "On Windows omg lists items in Temp and CrashDumps of 1 MB or more, unchanged for 7 days, and adds them to OMG Trash for review. Nothing is deleted until you confirm.",
        ],
        code: "omg clean --category logs_and_temp",
      },
    ],
  },
];
