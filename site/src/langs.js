// 由 scripts/langs.py 從 langs/*.toml 產生，請不要手動修改
export const LANGS = [
  {
    "id": "go",
    "label": "Go",
    "kind": "adapter",
    "aliases": [
      "golang"
    ],
    "manifest": "go.mod",
    "tool": "go",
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
