/-- C 函式（c/native.c，用 rupm 裝的 cJSON 解析 JSON） -/
@[extern "native_json_get"]
opaque jsonGet (json : @& String) (key : @& String) : String

def main : IO Unit := do
  let json := "{\"name\": \"{{name}}\", \"langs\": \"Lean + C\"}"
  IO.println s!"name = {jsonGet json "name"}"
  IO.println s!"langs = {jsonGet json "langs"}"
