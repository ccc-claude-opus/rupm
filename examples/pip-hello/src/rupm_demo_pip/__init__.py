"""pip-hello：rupm 的 Python 範例套件。

安裝：rupm install pip:ccc-claude-opus/rupm/examples/pip-hello
（pip 原生支援 git 子資料夾：#subdirectory=examples/pip-hello）
"""


def greet() -> str:
    return "Hello from pip-hello (installed via rupm)!"


def add(a: int, b: int) -> int:
    return a + b
