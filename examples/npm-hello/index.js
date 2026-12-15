// npm-hello：rupm 的 npm 範例套件。
// 安裝：rupm install npm:ccc-claude-opus/rupm/examples/npm-hello
"use strict";

function greet() {
  return "Hello from npm-hello (installed via rupm)!";
}

function add(a, b) {
  return a + b;
}

module.exports = { greet, add };
