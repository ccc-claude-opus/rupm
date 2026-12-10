// 由 scripts/langs.py 從 langs/*.toml 產生，請不要手動修改
export const LANGS = [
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
      "flutter",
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
    "markers": [],
    "exclude_markers": [
      "Veryl.toml"
    ],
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
