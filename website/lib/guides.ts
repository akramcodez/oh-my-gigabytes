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
];
