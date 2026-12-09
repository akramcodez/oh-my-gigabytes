export type Block = { h?: string; p?: string[]; code?: string; list?: string[] };
export type Guide = { slug: string; title: string; description: string; summary: string; updated: string; blocks: Block[] };

export const GUIDES: Guide[] = [
  {
    slug: "find-what-is-using-disk-space",
    updated: "2026-11-28",
    title: "Find what is using your disk space from the terminal",
    description:
      "How to see which folders take the most disk space on macOS and Linux with df and du, and how to get the same answer faster with an explained, keyboard-driven view.",
    summary: "df, du and sort, and why a developer's disk fills up with caches.",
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
    updated: "2026-11-28",
    title: "How to clear Xcode DerivedData and free space on a Mac",
    description:
      "Where Xcode DerivedData, iOS DeviceSupport, Archives and simulators live, how much space they take, which are safe to delete and how to clear them.",
    summary: "DerivedData, DeviceSupport, Archives and simulators: what is safe to remove.",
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
      },
      {
        h: "With omg",
        p: [
          "omg lists DerivedData as build output and the DeviceSupport and simulator caches as caches, with their sizes, and adds them to OMG Trash for you to review. Archives and simulator devices are listed but never suggested, because only you know whether you still need them.",
        ],
        code: "omg",
      },
    ],
  },
  {
    slug: "delete-node-modules",
    updated: "2026-11-28",
    title: "How to find and delete old node_modules folders",
    description:
      "Find every node_modules folder in your projects, see how much space each takes, delete the ones in projects you no longer work on, and reinstall when you need them.",
    summary: "Find them all, see their size, and remove the ones from old projects.",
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
          "omg finds node_modules, .next, .turbo, dist and other build folders next to the project file that made them, and shows when each project was last worked on. A project you touched in the last 7 days is never suggested, and you confirm the exact list before anything is deleted.",
        ],
        code: "omg clean --category build_artifacts --older-than 30d",
      },
    ],
  },
  {
    slug: "docker-disk-space",
    updated: "2026-11-28",
    title: "How to free disk space used by Docker",
    description:
      "See how much space Docker images, containers, volumes and build cache use, and remove the unused parts without losing volumes or running containers.",
    summary: "docker system df, build cache, dangling images, and what not to prune.",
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
    updated: "2026-11-28",
    title: "Clear npm, pip, Cargo, Go, Gradle and Homebrew caches",
    description:
      "Where package manager caches live on macOS, Linux and Windows, how big they get, and the command each tool provides to clean its own cache.",
    summary: "The cleanup command for each package manager, and where the caches live.",
    blocks: [
      {
        p: [
          "Package managers keep a copy of everything they download so the next install is faster. The caches are safe to clear: the only cost is downloading again. Each tool has its own command, which is the cleanest way to do it.",
        ],
      },
      {
        h: "JavaScript",
        code: "npm cache clean --force      # ~/.npm/_cacache\npnpm store prune             # removes packages no project uses\nyarn cache clean",
      },
      {
        h: "Python",
        code: "pip cache purge              # macOS ~/Library/Caches/pip, Linux ~/.cache/pip\nuv cache clean",
      },
      {
        h: "Go and Rust",
        code: "go clean -cache              # build cache\ngo clean -modcache           # downloaded modules\ndu -sh ~/.cargo/registry     # Cargo has no clean command; this folder is re-downloaded when needed",
      },
      {
        h: "Java and Homebrew",
        code: "du -sh ~/.gradle/caches ~/.m2/repository\nbrew cleanup                 # old versions and downloads",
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
    updated: "2026-12-06",
    title: "How to clear Rust target folders and the Cargo cache",
    description:
      "Why Rust target folders and ~/.cargo grow so large, how to find them, which are safe to delete, and how to clean them with cargo clean and a few commands.",
    summary: "cargo clean, old target folders, and the registry under ~/.cargo.",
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
          "omg finds target folders of 50 MB or more next to their Cargo.toml, shows when each project was last worked on and never suggests one you touched in the last 7 days. It lists the Cargo registry as a package cache, and you confirm the exact list before anything is deleted.",
        ],
        code: "omg clean --category build_artifacts --older-than 30d",
      },
    ],
  },
  {
    slug: "delete-hugging-face-ollama-lm-studio-models",
    updated: "2026-12-06",
    title: "Delete old Hugging Face, Ollama and LM Studio models",
    description:
      "Where downloaded AI models are stored on macOS, Linux and Windows, how to see how much space each takes, and how to remove the ones you no longer use.",
    summary: "Where local models live, how big they are, and the right way to remove one.",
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
          "omg lists the Hugging Face, Ollama and LM Studio model folders with their sizes so you can see what they cost. Models are never added to OMG Trash for you, because a download of many gigabytes is expensive to repeat.",
        ],
        code: "omg",
      },
    ],
  },
  {
    slug: "mac-system-data-storage",
    updated: "2026-12-06",
    title: "Why is System Data so large on my Mac?",
    description:
      "What the System Data category in macOS storage settings includes, how to see what is really in it from the terminal, and which parts are safe to clean up.",
    summary: "Caches, developer tools, VMs and snapshots: what macOS counts as System Data.",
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
          "omg scans your home folder, including Library, and shows which folders hold the space. It recognises app caches, Xcode folders, logs and container VMs, explains each one, refuses to delete Docker Desktop and Colima disks, and adds only caches it knows are recreated to OMG Trash.",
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
    updated: "2026-12-06",
    title: "Delete old Android emulators and system images",
    description:
      "Where Android Studio keeps emulators (AVDs) and system images, how much space they take, and how to remove old ones with Device Manager, avdmanager and sdkmanager.",
    summary: "AVDs in ~/.android/avd, system images in the SDK, and how to remove them.",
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
          "omg lists your emulators and system images with their sizes, and old Android build caches under ~/.android. Emulators and images are listed but never suggested, because only you know which devices you still test on.",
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
];
