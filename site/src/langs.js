// 由 scripts/langs.py 從 langs/*.toml 產生，請不要手動修改
export const LANGS = [
  {
    "id": "android",
    "label": "Android",
    "kind": "indexed",
    "aliases": [
      "apk",
      "gradle-app"
    ],
    "manifest": "",
    "tool": "Android Studio / Gradle",
    "category": "mobile",
    "area": "app",
    "source": "rupm 索引（GitHub）",
    "languages": [],
    "markers": [
      "app/build.gradle.kts",
      "app/build.gradle"
    ],
    "exclude_markers": [],
    "marker_match": [
      "android[.-]application|androidApplication|applicationId"
    ],
    "marker_reject": [],
    "name": "",
    "install": {
      "style": "app",
      "dir": "{name}",
      "hints": [
        "建置：cd {dir} && ./gradlew assembleDebug（需要 Android SDK）",
        "或用 Android Studio 開啟 {dir}"
      ]
    },
    "search": null,
    "watch": {
      "stars": 50,
      "queries": [
        "topic:android-app pushed:>={since}",
        "topic:jetpack-compose topic:android-app pushed:>={since}",
        "language:Kotlin topic:android topic:app pushed:>={since}"
      ]
    }
  },
  {
    "id": "arduino",
    "label": "Arduino",
    "kind": "adapter",
    "aliases": [
      "arduino-cli",
      "ino"
    ],
    "manifest": "*.ino",
    "tool": "arduino-cli",
    "category": "embedded",
    "area": "hw",
    "source": "Arduino Library Manager（用 PlatformIO Registry 搜尋）",
    "languages": [],
    "markers": [
      "*.ino"
    ],
    "exclude_markers": [],
    "marker_match": [],
    "marker_reject": [],
    "name": "",
    "install": {
      "style": "command",
      "command": [
        "arduino-cli",
        "lib",
        "install",
        "{name}@{version}"
      ],
      "command_latest": [
        "arduino-cli",
        "lib",
        "install",
        "{name}"
      ]
    },
    "search": {
      "url": "https://api.registry.platformio.org/v3/search?query={q}%20type:library%20framework:arduino&sort=popularity&limit={limit}",
      "items": "items",
      "name": "{name}",
      "fields": {
        "description": "description",
        "version": "version.name",
        "stars": "stars_count",
        "license": "license",
        "updated": "updated_at",
        "url": "https://registry.platformio.org/libraries/{owner.username}/{name}"
      }
    },
    "watch": null
  },
  {
    "id": "csharp",
    "label": "C# / .NET",
    "kind": "adapter",
    "aliases": [
      "dotnet",
      "nuget",
      "cs"
    ],
    "manifest": "*.csproj",
    "tool": "dotnet",
    "category": "general",
    "area": "lib",
    "source": "NuGet",
    "languages": [],
    "markers": [
      "*.csproj"
    ],
    "exclude_markers": [],
    "marker_match": [],
    "marker_reject": [],
    "name": "",
    "install": {
      "style": "command",
      "command": [
        "dotnet",
        "add",
        "package",
        "{name}",
        "--version",
        "{version}"
      ],
      "command_latest": [
        "dotnet",
        "add",
        "package",
        "{name}"
      ]
    },
    "search": {
      "url": "https://azuresearch-usnc.nuget.org/query?q={q}&take={limit}",
      "items": "data",
      "name": "{id}",
      "fields": {
        "description": "description",
        "version": "version",
        "downloads": "totalDownloads",
        "homepage": "projectUrl",
        "url": "https://www.nuget.org/packages/{id}"
      }
    },
    "watch": null
  },
  {
    "id": "dart",
    "label": "Dart / Flutter",
    "kind": "adapter",
    "aliases": [
      "pub"
    ],
    "manifest": "pubspec.yaml",
    "tool": "dart",
    "category": "general",
    "area": "lib",
    "source": "pub.dev",
    "languages": [],
    "markers": [
      "pubspec.yaml"
    ],
    "exclude_markers": [],
    "marker_match": [],
    "marker_reject": [],
    "name": "",
    "install": {
      "style": "command",
      "command": [
        "dart",
        "pub",
        "add",
        "{name}:{version}"
      ],
      "command_latest": [
        "dart",
        "pub",
        "add",
        "{name}"
      ]
    },
    "search": {
      "url": "https://pub.dev/api/search?q={q}",
      "items": "packages",
      "name": "{package}",
      "fields": {
        "url": "https://pub.dev/packages/{package}"
      }
    },
    "watch": null
  },
  {
    "id": "data",
    "label": "資料集",
    "kind": "indexed",
    "aliases": [
      "dataset-file",
      "csv"
    ],
    "manifest": "",
    "tool": "",
    "category": "general",
    "area": "data",
    "source": "rupm 索引（GitHub）",
    "languages": [],
    "markers": [
      "DATASET.md"
    ],
    "exclude_markers": [],
    "marker_match": [],
    "marker_reject": [],
    "name": "",
    "install": {
      "style": "vendor",
      "dir": "data/{name}"
    },
    "search": null,
    "watch": null
  },
  {
    "id": "deno",
    "label": "Deno (JSR)",
    "kind": "adapter",
    "aliases": [
      "jsr"
    ],
    "manifest": "deno.json",
    "tool": "deno",
    "category": "web",
    "area": "lib",
    "source": "JSR",
    "languages": [],
    "markers": [
      "deno.json"
    ],
    "exclude_markers": [],
    "marker_match": [],
    "marker_reject": [],
    "name": "",
    "install": {
      "style": "command",
      "command": [
        "deno",
        "add",
        "jsr:{name}@{version}"
      ],
      "command_latest": [
        "deno",
        "add",
        "jsr:{name}"
      ]
    },
    "search": {
      "url": "https://api.jsr.io/packages?query={q}&limit={limit}",
      "items": "items",
      "name": "@{scope}/{name}",
      "fields": {
        "description": "description",
        "version": "latestVersion",
        "url": "https://jsr.io/@{scope}/{name}",
        "updated": "updatedAt"
      }
    },
    "watch": null
  },
  {
    "id": "docker",
    "label": "Docker Compose",
    "kind": "indexed",
    "aliases": [
      "compose"
    ],
    "manifest": "",
    "tool": "docker",
    "category": "web",
    "area": "app",
    "source": "rupm 索引（GitHub）",
    "languages": [],
    "markers": [
      "compose.yaml",
      "compose.yml",
      "docker-compose.yaml",
      "docker-compose.yml",
      "Dockerfile"
    ],
    "exclude_markers": [],
    "marker_match": [],
    "marker_reject": [],
    "name": "",
    "install": {
      "style": "app",
      "dir": "{name}",
      "hints": [
        "啟動：rupm docker up {name}",
        "狀態：rupm docker ps {name}"
      ]
    },
    "search": null,
    "watch": {
      "stars": 100,
      "queries": [
        "topic:docker-compose pushed:>={since}",
        "topic:docker pushed:>={since}"
      ]
    }
  },
  {
    "id": "electron",
    "label": "Electron",
    "kind": "indexed",
    "aliases": [],
    "manifest": "",
    "tool": "npm",
    "category": "desktop",
    "area": "app",
    "source": "rupm 索引（GitHub）",
    "languages": [],
    "markers": [
      "package.json"
    ],
    "exclude_markers": [],
    "marker_match": [
      "\"electron\"\\s*:",
      "\"(main|electron-builder|@electron-forge/cli|electron-vite|electron-packager)\"\\s*:"
    ],
    "marker_reject": [
      "\"(peerDependencies|types|typings)\"\\s*:"
    ],
    "name": "^\\s*\"name\"\\s*:\\s*\"([A-Za-z0-9][\\w.-]*)\"",
    "install": {
      "style": "app",
      "dir": "{name}",
      "setup": [
        "npm",
        "install"
      ],
      "hints": [
        "啟動：cd {dir} && npm start（有的專案是 npm run dev）"
      ]
    },
    "search": null,
    "watch": {
      "stars": 50,
      "queries": [
        "topic:electron-app pushed:>={since}",
        "topic:electron topic:desktop-app pushed:>={since}",
        "topic:electron topic:app pushed:>={since}"
      ]
    }
  },
  {
    "id": "flutter",
    "label": "Flutter",
    "kind": "indexed",
    "aliases": [
      "dart-app"
    ],
    "manifest": "",
    "tool": "flutter",
    "category": "mobile",
    "area": "app",
    "source": "rupm 索引（GitHub）",
    "languages": [],
    "markers": [
      "lib/main.dart"
    ],
    "exclude_markers": [],
    "marker_match": [
      "runApp\\s*\\("
    ],
    "marker_reject": [],
    "name": "",
    "install": {
      "style": "app",
      "dir": "{name}",
      "setup": [
        "flutter",
        "pub",
        "get"
      ],
      "hints": [
        "執行：cd {dir} && flutter run（-d chrome 用瀏覽器、-d macos 桌面版；先用 flutter devices 看有哪些裝置）"
      ]
    },
    "search": null,
    "watch": {
      "stars": 50,
      "queries": [
        "topic:flutter-app pushed:>={since}",
        "topic:flutter topic:app language:Dart pushed:>={since}",
        "topic:flutter-apps pushed:>={since}"
      ]
    }
  },
  {
    "id": "gleam",
    "label": "Gleam",
    "kind": "adapter",
    "aliases": [
      "hex"
    ],
    "manifest": "gleam.toml",
    "tool": "gleam",
    "category": "functional",
    "area": "lib",
    "source": "Hex",
    "languages": [],
    "markers": [
      "gleam.toml"
    ],
    "exclude_markers": [],
    "marker_match": [],
    "marker_reject": [],
    "name": "",
    "install": {
      "style": "command",
      "command": [
        "gleam",
        "add",
        "{name}@{version}"
      ],
      "command_latest": [
        "gleam",
        "add",
        "{name}"
      ]
    },
    "search": {
      "url": "https://hex.pm/api/packages?search={q}&sort=downloads",
      "items": "",
      "name": "{name}",
      "fields": {
        "description": "meta.description",
        "version": "latest_stable_version",
        "downloads": "downloads.all",
        "url": "html_url",
        "homepage": "meta.links.GitHub",
        "updated": "updated_at"
      }
    },
    "watch": null
  },
  {
    "id": "go",
    "label": "Go",
    "kind": "adapter",
    "aliases": [
      "golang"
    ],
    "manifest": "go.mod",
    "tool": "go",
    "category": "systems",
    "area": "lib",
    "source": "GitHub（language:Go）",
    "languages": [],
    "markers": [
      "go.mod"
    ],
    "exclude_markers": [],
    "marker_match": [],
    "marker_reject": [],
    "name": "",
    "install": {
      "style": "command",
      "command": [
        "go",
        "get",
        "{name}@{version}"
      ],
      "latest": "latest"
    },
    "search": {
      "url": "https://api.github.com/search/repositories?q={q}+language:Go&sort=stars&order=desc&per_page={limit}",
      "items": "items",
      "name": "github.com/{full_name}"
    },
    "watch": null
  },
  {
    "id": "html",
    "label": "HTML / CSS / JS",
    "kind": "indexed",
    "aliases": [
      "static",
      "vanilla",
      "webpage"
    ],
    "manifest": "",
    "tool": "瀏覽器",
    "category": "web",
    "area": "app",
    "source": "rupm 索引（GitHub）",
    "languages": [],
    "markers": [
      "index.html"
    ],
    "exclude_markers": [
      "package.json",
      "wrangler.jsonc",
      "wrangler.json",
      "wrangler.toml"
    ],
    "marker_match": [
      "<script",
      "<html|<!DOCTYPE html|<!doctype html"
    ],
    "marker_reject": [],
    "name": "",
    "install": {
      "style": "app",
      "dir": "{name}",
      "hints": [
        "直接用瀏覽器開啟 {dir}/index.html",
        "用到 ES 模組或 fetch 的話開本機伺服器：cd {dir} && python3 -m http.server 8000，再開 http://localhost:8000"
      ]
    },
    "search": null,
    "watch": {
      "stars": 20,
      "queries": [
        "topic:html5-game pushed:>={since}",
        "topic:browser-game language:JavaScript pushed:>={since}",
        "topic:pwa language:JavaScript pushed:>={since}",
        "topic:html-css-javascript pushed:>={since}",
        "topic:vanilla-javascript topic:app pushed:>={since}"
      ]
    }
  },
  {
    "id": "ios",
    "label": "iOS",
    "kind": "indexed",
    "aliases": [
      "iphone",
      "ipad",
      "xcode",
      "swiftui"
    ],
    "manifest": "",
    "tool": "Xcode",
    "category": "mobile",
    "area": "app",
    "source": "rupm 索引（GitHub）",
    "languages": [],
    "markers": [
      "{folder}.xcodeproj/project.pbxproj",
      "Podfile",
      "project.yml"
    ],
    "exclude_markers": [],
    "marker_match": [
      "SDKROOT = iphoneos|platform\\s*:ios|platform:\\s*iOS"
    ],
    "marker_reject": [],
    "name": "",
    "install": {
      "style": "app",
      "dir": "{name}",
      "hints": [
        "用 Xcode 開啟：open {open}"
      ],
      "hints_if": {
        "Podfile": "先安裝 CocoaPods 依賴：cd {dir} && pod install",
        "project.yml": "先用 XcodeGen 產生專案：cd {dir} && xcodegen"
      },
      "open": [
        "*.xcworkspace",
        "*.xcodeproj"
      ]
    },
    "search": null,
    "watch": {
      "stars": 50,
      "queries": [
        "topic:ios-app pushed:>={since}",
        "topic:swiftui-app pushed:>={since}",
        "language:Swift topic:ios topic:app pushed:>={since}"
      ]
    }
  },
  {
    "id": "julia",
    "label": "Julia",
    "kind": "adapter",
    "aliases": [
      "jl"
    ],
    "manifest": "Project.toml",
    "tool": "julia",
    "category": "science",
    "area": "lib",
    "source": "GitHub（language:Julia）",
    "languages": [],
    "markers": [
      "Project.toml"
    ],
    "exclude_markers": [],
    "marker_match": [],
    "marker_reject": [],
    "name": "",
    "install": {
      "style": "command",
      "command": [
        "julia",
        "--project=.",
        "-e",
        "using Pkg; Pkg.add(name=\"{name}\", version=\"{version}\")"
      ],
      "command_latest": [
        "julia",
        "--project=.",
        "-e",
        "using Pkg; Pkg.add(\"{name}\")"
      ]
    },
    "search": {
      "url": "https://api.github.com/search/repositories?q={q}+language:Julia&sort=stars&order=desc&per_page={limit}",
      "items": "items",
      "name": "{name}",
      "strip_suffix": ".jl"
    },
    "watch": null
  },
  {
    "id": "model",
    "label": "AI 模型（模型庫）",
    "kind": "indexed",
    "aliases": [
      "weights"
    ],
    "manifest": "",
    "tool": "",
    "category": "science",
    "area": "ai",
    "source": "rupm 索引（GitHub）",
    "languages": [],
    "markers": [
      "MODEL_CARD.md"
    ],
    "exclude_markers": [],
    "marker_match": [],
    "marker_reject": [],
    "name": "",
    "install": {
      "style": "vendor",
      "dir": "models/{name}"
    },
    "search": null,
    "watch": null
  },
  {
    "id": "php",
    "label": "PHP",
    "kind": "adapter",
    "aliases": [
      "composer",
      "packagist"
    ],
    "manifest": "composer.json",
    "tool": "composer",
    "category": "web",
    "area": "lib",
    "source": "Packagist",
    "languages": [],
    "markers": [
      "composer.json"
    ],
    "exclude_markers": [],
    "marker_match": [],
    "marker_reject": [],
    "name": "",
    "install": {
      "style": "command",
      "command": [
        "composer",
        "require",
        "{name}:{version}"
      ],
      "command_latest": [
        "composer",
        "require",
        "{name}"
      ]
    },
    "search": {
      "url": "https://packagist.org/search.json?q={q}&per_page={limit}",
      "items": "results",
      "name": "{name}",
      "fields": {
        "description": "description",
        "downloads": "downloads",
        "stars": "favers",
        "url": "url",
        "homepage": "repository"
      }
    },
    "watch": null
  },
  {
    "id": "platformio",
    "label": "PlatformIO",
    "kind": "adapter",
    "aliases": [
      "pio"
    ],
    "manifest": "platformio.ini",
    "tool": "pio",
    "category": "embedded",
    "area": "hw",
    "source": "PlatformIO Registry",
    "languages": [],
    "markers": [
      "platformio.ini"
    ],
    "exclude_markers": [],
    "marker_match": [],
    "marker_reject": [],
    "name": "",
    "install": {
      "style": "command",
      "command": [
        "pio",
        "pkg",
        "install",
        "--library",
        "{name}@{version}"
      ],
      "command_latest": [
        "pio",
        "pkg",
        "install",
        "--library",
        "{name}"
      ]
    },
    "search": {
      "url": "https://api.registry.platformio.org/v3/search?query={q}%20type:library&sort=popularity&limit={limit}",
      "items": "items",
      "name": "{owner.username}/{name}",
      "fields": {
        "description": "description",
        "version": "version.name",
        "stars": "stars_count",
        "license": "license",
        "updated": "updated_at",
        "url": "https://registry.platformio.org/libraries/{owner.username}/{name}"
      }
    },
    "watch": null
  },
  {
    "id": "r",
    "label": "R",
    "kind": "adapter",
    "aliases": [
      "cran"
    ],
    "manifest": "DESCRIPTION",
    "tool": "Rscript",
    "category": "science",
    "area": "lib",
    "source": "CRAN / R-universe",
    "languages": [],
    "markers": [
      "DESCRIPTION"
    ],
    "exclude_markers": [],
    "marker_match": [],
    "marker_reject": [],
    "name": "",
    "install": {
      "style": "command",
      "command": [
        "Rscript",
        "-e",
        "remotes::install_version(\"{name}\", version = \"{version}\")"
      ],
      "command_latest": [
        "Rscript",
        "-e",
        "install.packages(\"{name}\", repos = \"https://cloud.r-project.org\")"
      ]
    },
    "search": {
      "url": "https://r-universe.dev/api/search?q={q}&limit={limit}",
      "items": "results",
      "name": "{Package}",
      "fields": {
        "description": "Title",
        "url": "https://{_user}.r-universe.dev/{Package}"
      }
    },
    "watch": null
  },
  {
    "id": "react",
    "label": "React",
    "kind": "indexed",
    "aliases": [
      "reactjs",
      "nextjs",
      "vite"
    ],
    "manifest": "",
    "tool": "npm",
    "category": "web",
    "area": "app",
    "source": "rupm 索引（GitHub）",
    "languages": [],
    "markers": [
      "package.json"
    ],
    "exclude_markers": [
      "src-tauri/tauri.conf.json",
      "src-tauri/tauri.conf.json5",
      "src-tauri/Tauri.toml"
    ],
    "marker_match": [
      "\"react-dom\"\\s*:",
      "\"(vite|next|react-scripts|@remix-run/dev|@react-router/dev|parcel|webpack|@rsbuild/core|gatsby)\"\\s*:"
    ],
    "marker_reject": [
      "\"(main|module|exports|peerDependencies)\"\\s*:"
    ],
    "name": "^\\s*\"name\"\\s*:\\s*\"([A-Za-z0-9][\\w.-]*)\"",
    "install": {
      "style": "app",
      "dir": "{name}",
      "setup": [
        "npm",
        "install"
      ],
      "hints": [
        "啟動：cd {dir} && npm run dev（Create React App 是 npm start）"
      ]
    },
    "search": null,
    "watch": {
      "stars": 50,
      "queries": [
        "topic:react-app pushed:>={since}",
        "topic:react topic:webapp pushed:>={since}",
        "topic:react topic:vite topic:app pushed:>={since}"
      ]
    }
  },
  {
    "id": "reactnative",
    "label": "React Native",
    "kind": "indexed",
    "aliases": [
      "rn",
      "expo",
      "react-native"
    ],
    "manifest": "",
    "tool": "npm",
    "category": "mobile",
    "area": "app",
    "source": "rupm 索引（GitHub）",
    "languages": [],
    "markers": [
      "app.json",
      "app.config.ts",
      "app.config.js"
    ],
    "exclude_markers": [],
    "marker_match": [
      "\"?(expo|displayName)\"?\\s*:"
    ],
    "marker_reject": [],
    "name": "\"(?:name|slug)\"\\s*:\\s*\"([A-Za-z0-9][\\w.-]*)\"",
    "install": {
      "style": "app",
      "dir": "{name}",
      "setup": [
        "npm",
        "install"
      ],
      "hints": [
        "啟動：cd {dir} && npx expo start（Expo）或 npx react-native run-android / run-ios（原生專案）"
      ],
      "hints_if": {
        "ios/Podfile": "iOS 先安裝 CocoaPods 依賴：cd {dir}/ios && pod install"
      }
    },
    "search": null,
    "watch": {
      "stars": 50,
      "queries": [
        "topic:react-native-app pushed:>={since}",
        "topic:expo topic:app pushed:>={since}",
        "topic:react-native topic:app language:TypeScript pushed:>={since}"
      ]
    }
  },
  {
    "id": "ruby",
    "label": "Ruby",
    "kind": "adapter",
    "aliases": [
      "gem",
      "rubygems"
    ],
    "manifest": "Gemfile",
    "tool": "bundle",
    "category": "web",
    "area": "lib",
    "source": "RubyGems",
    "languages": [],
    "markers": [
      "Gemfile"
    ],
    "exclude_markers": [],
    "marker_match": [],
    "marker_reject": [],
    "name": "",
    "install": {
      "style": "command",
      "command": [
        "bundle",
        "add",
        "{name}",
        "--version",
        "{version}"
      ],
      "command_latest": [
        "bundle",
        "add",
        "{name}"
      ]
    },
    "search": {
      "url": "https://rubygems.org/api/v1/search.json?query={q}",
      "items": "",
      "name": "{name}",
      "fields": {
        "description": "info",
        "version": "version",
        "downloads": "downloads",
        "homepage": "homepage_uri",
        "url": "project_uri"
      }
    },
    "watch": null
  },
  {
    "id": "tauri",
    "label": "Tauri",
    "kind": "indexed",
    "aliases": [],
    "manifest": "",
    "tool": "npm",
    "category": "desktop",
    "area": "app",
    "source": "rupm 索引（GitHub）",
    "languages": [],
    "markers": [
      "src-tauri/tauri.conf.json",
      "src-tauri/tauri.conf.json5",
      "src-tauri/Tauri.toml"
    ],
    "exclude_markers": [],
    "marker_match": [],
    "marker_reject": [],
    "name": "",
    "install": {
      "style": "app",
      "dir": "{name}",
      "setup": [
        "npm",
        "install"
      ],
      "hints": [
        "啟動：cd {dir} && npm run tauri dev（需要 Rust：https://rustup.rs；用 pnpm、yarn 的專案改用對應的指令）"
      ]
    },
    "search": null,
    "watch": {
      "stars": 50,
      "queries": [
        "topic:tauri-app pushed:>={since}",
        "topic:tauri topic:desktop-app pushed:>={since}",
        "topic:tauri topic:app pushed:>={since}"
      ]
    }
  },
  {
    "id": "verilog",
    "label": "Verilog / SystemVerilog",
    "kind": "indexed",
    "aliases": [
      "sv",
      "systemverilog",
      "v",
      "hdl"
    ],
    "manifest": "ip/rupm.f",
    "tool": "",
    "category": "hardware",
    "area": "hw",
    "source": "rupm 索引（GitHub）",
    "languages": [
      "Verilog",
      "SystemVerilog"
    ],
    "markers": [
      "{folder}.core"
    ],
    "exclude_markers": [
      "Veryl.toml"
    ],
    "marker_match": [],
    "marker_reject": [],
    "name": "",
    "install": {
      "style": "vendor",
      "dir": "ip/{name}",
      "filelist": "ip/rupm.f"
    },
    "search": null,
    "watch": {
      "stars": 20,
      "queries": [
        "topic:fusesoc pushed:>={since}",
        "topic:ip-core language:SystemVerilog pushed:>={since}",
        "topic:ip-core language:Verilog pushed:>={since}",
        "topic:riscv language:SystemVerilog pushed:>={since}"
      ]
    }
  },
  {
    "id": "veryl",
    "label": "Veryl",
    "kind": "indexed",
    "aliases": [
      "vl"
    ],
    "manifest": "Veryl.toml",
    "tool": "veryl",
    "category": "hardware",
    "area": "hw",
    "source": "rupm 索引（GitHub）",
    "languages": [
      "Veryl"
    ],
    "markers": [
      "Veryl.toml"
    ],
    "exclude_markers": [],
    "marker_match": [],
    "marker_reject": [],
    "name": "^\\s*name\\s*=\\s*\"([A-Za-z_][\\w-]*)\"",
    "install": {
      "style": "toml",
      "table": "dependencies",
      "entry": "{ github = \"{repo}\", version = \"{version}\" }",
      "entry_git": "{ git = \"{git}\", version = \"{version}\" }"
    },
    "search": null,
    "watch": {
      "stars": 1,
      "queries": [
        "language:Veryl pushed:>={since}",
        "topic:veryl pushed:>={since}"
      ]
    }
  },
  {
    "id": "vue",
    "label": "Vue",
    "kind": "indexed",
    "aliases": [
      "vuejs",
      "nuxt"
    ],
    "manifest": "",
    "tool": "npm",
    "category": "web",
    "area": "app",
    "source": "rupm 索引（GitHub）",
    "languages": [],
    "markers": [
      "package.json"
    ],
    "exclude_markers": [
      "src-tauri/tauri.conf.json",
      "src-tauri/tauri.conf.json5",
      "src-tauri/Tauri.toml"
    ],
    "marker_match": [
      "\"vue\"\\s*:",
      "\"(vite|@vue/cli-service|nuxt|@quasar/app-vite|@quasar/app-webpack|@rsbuild/core|webpack)\"\\s*:"
    ],
    "marker_reject": [
      "\"(main|module|exports|peerDependencies)\"\\s*:"
    ],
    "name": "^\\s*\"name\"\\s*:\\s*\"([A-Za-z0-9][\\w.-]*)\"",
    "install": {
      "style": "app",
      "dir": "{name}",
      "setup": [
        "npm",
        "install"
      ],
      "hints": [
        "啟動：cd {dir} && npm run dev（Vue CLI 的專案是 npm run serve）"
      ]
    },
    "search": null,
    "watch": {
      "stars": 50,
      "queries": [
        "topic:vue-app pushed:>={since}",
        "topic:vue3 topic:vite pushed:>={since}",
        "topic:vue topic:webapp pushed:>={since}",
        "topic:nuxt topic:app pushed:>={since}"
      ]
    }
  },
  {
    "id": "zig",
    "label": "Zig",
    "kind": "indexed",
    "aliases": [],
    "manifest": "build.zig.zon",
    "tool": "zig",
    "category": "systems",
    "area": "lib",
    "source": "rupm 索引（GitHub）",
    "languages": [
      "Zig"
    ],
    "markers": [
      "build.zig.zon"
    ],
    "exclude_markers": [],
    "marker_match": [],
    "marker_reject": [],
    "name": "^\\s*\\.name\\s*=\\s*\\.?\"?@?\"?([A-Za-z_][\\w-]*)",
    "install": {
      "style": "command",
      "command": [
        "zig",
        "fetch",
        "--save={name}",
        "git+{git}#{commit}"
      ]
    },
    "search": null,
    "watch": {
      "stars": 5,
      "queries": [
        "topic:zig-package pushed:>={since}",
        "topic:zig-library pushed:>={since}",
        "language:Zig topic:library pushed:>={since}"
      ]
    }
  }
];
export const LANG = Object.fromEntries(LANGS.map((l) => [l.id, l]));
